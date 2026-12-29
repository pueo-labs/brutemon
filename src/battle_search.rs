//! Bounded two-turn expectiminimax for singles. Choose a move before the
//! opposing reply, then average over order, immobilization, misses and damage.
//! Replan after each possible first turn. No emulator calls, RNG or I/O.
//!
//! This is a model of the active pair. It scores ordinary noncritical hits,
//! a subset of primary effects and one policy-approved intervention at the
//! root. It does not predict a trainer's AI, next party member, held items,
//! weather, screens, abilities, criticals or secondary effects.
//! GB forecasts decline when the active movesets expose a screen or a
//! usable Rage whose battle state is missing from the observation.

use crate::{
    game::{
        self, Game,
        crystal_care::{CRYSTAL_HEAL_ITEMS, ITEM_FULL_RESTORE},
        gen3_battle::{Gen3Type, decode_gen3_status, gen3_move, type_effectiveness},
        leafgreen_live::{BattleControl, BattleMon, LeafGreenBattle},
    },
    observation::{BattleKind, BattleModifiers, Observation, Pokemon, Scene, Stats},
    routine::BattleAction,
    story::{StatusCondition as Status, decode_gen2_status},
};

const US: usize = 0;
const FOE: usize = 1;
// Reject the entire search if a wide tree exceeds the work budget. Truncating
// an expectation or returning the best action visited so far biases slot order.
const MAX_OUTCOMES: u32 = 32_768;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Effect {
    Hit,
    Reversal,
    Fixed(u16),
    Priority,
    Swift,
    Rollout,
    FuryCutter,
    DreamEater,
    Sleep,
    Curse,
    LowerAccuracy,
    LowerAttack,
    LowerDefense,
    RaiseAttack,
    DefenseCurl,
    Recover,
}

#[derive(Clone, Copy, Debug)]
struct Move {
    effect: Effect,
    accuracy: u8,
    power: u8,
    special: bool,
    stab: bool,
    badge: bool,
    types: [u8; 2],
    pp: u8,
}

impl Move {
    fn rolls(self, game: Game) -> (u32, u32) {
        if matches!(self.effect, Effect::Fixed(_) | Effect::Reversal) {
            (1, 1)
        } else if game.gen3() {
            (85, 100)
        } else {
            (217, 255)
        }
    }

    fn effect(name: &str, power: u8, level: u8) -> Option<Effect> {
        use Effect::*;
        Some(match name {
            "QUICK_ATTACK" | "MACH_PUNCH" | "EXTREMESPEED" => Priority,
            "SWIFT" | "FAINT_ATTACK" => Swift,
            "ROLLOUT" => Rollout,
            "FURY_CUTTER" => FuryCutter,
            "SEISMIC_TOSS" | "NIGHT_SHADE" => Fixed(level.into()),
            "SONICBOOM" => Fixed(20),
            "DRAGON_RAGE" => Fixed(40),
            "HYPNOSIS" | "SLEEP_POWDER" | "LOVELY_KISS" | "SING" | "SPORE" => Sleep,
            "DREAM_EATER" => DreamEater,
            "CURSE" => Curse,
            "SMOKESCREEN" | "SAND_ATTACK" | "FLASH" | "KINESIS" => LowerAccuracy,
            "GROWL" => LowerAttack,
            "TAIL_WHIP" | "LEER" => LowerDefense,
            "SWORDS_DANCE" => RaiseAttack,
            "DEFENSE_CURL" => DefenseCurl,
            "RECOVER" | "SOFTBOILED" | "MILK_DRINK" => Recover,
            // Never turn a conditional or multi-turn attack into a free hit.
            "FLY" | "DIG" | "SKULL_BASH" | "SOLARBEAM" | "SKY_ATTACK" | "RAZOR_WIND"
            | "HYPER_BEAM" | "EXPLOSION" | "SELFDESTRUCT" | "SNORE" | "BIDE" | "COUNTER"
            | "MIRROR_COAT" | "FALSE_SWIPE" | "FUTURE_SIGHT" => return None,
            _ if power > 1 => Hit,
            _ => return None,
        })
    }

    fn damaging(self) -> bool {
        self.power > 0 || matches!(self.effect, Effect::Fixed(_))
    }
}

#[derive(Clone, Copy)]
struct Fighter {
    level: u8,
    max_hp: u16,
    stats: Stats,
    mods: BattleModifiers,
    moves: [Option<Move>; 4],
}

/// Only the small, changing part is copied per outcome.
#[derive(Clone, Copy)]
struct Side {
    hp: u16,
    status: Status,
    pp: [u8; 4],
    mods: BattleModifiers,
    drops_left: u8,
}

type Position = [Side; 2];

impl Fighter {
    fn valid(&self, side: Side) -> bool {
        let m = self.mods;
        (1..=100).contains(&self.level)
            && (1..=self.max_hp).contains(&side.hp)
            && self.max_hp <= 999
            && [
                self.stats.attack,
                self.stats.defense,
                self.stats.speed,
                self.stats.special,
                self.stats.special_defense.unwrap_or(self.stats.special),
            ]
            .into_iter()
            .all(|v| (1..=999).contains(&v))
            && [m.attack, m.defense, m.accuracy, m.evasion]
                .into_iter()
                .all(|n| (-6..=6).contains(&n))
            && m.rollout <= 4
            && m.fury_cutter <= 4
            && !matches!(side.status, Status::Other(_))
    }

    fn gb(
        game: Game,
        mon: &Pokemon,
        mods: BattleModifiers,
        target: [u8; 2],
        badges: u16,
    ) -> Option<(Self, Side)> {
        if mon.egg
            || (!game.gen1() && mon.stats.special_defense.is_none())
            || !mods
                .types
                .into_iter()
                .all(|t| matches!(t, 0..=5 | 7..=9 | 20..=27))
        {
            return None;
        }
        game::species_types(game, mon.species_index)?;
        let mut moves = [None; 4];
        for (slot, &id) in mon.moves.ids.iter().enumerate() {
            if id == 0 {
                continue;
            }
            let data = game::move_data(game, id)?;
            // The screen duration is unknown even after the last PP was
            // spent. Rage can grow in response to the *other* side's hits.
            // Its lock (Gen 1) or damage counter (Crystal) isn't observed.
            // Dropping just that move from minimax still changes the ranking
            // of the opposing actions, so defer the whole decision.
            if matches!(data.name, "REFLECT" | "LIGHT_SCREEN")
                || (data.name == "RAGE" && mon.moves.pp[slot] != 0)
            {
                return None;
            }
            let effect = match (game, data.effect) {
                (Game::Crystal, "EFFECT_REVERSAL") => Effect::Reversal,
                _ => {
                    let Some(effect) = Move::effect(data.name, data.power, mon.level) else {
                        continue;
                    };
                    effect
                }
            };
            let (a, b) = game::type_multipliers(game, data.kind, target);
            // Johto followed by Kanto, in badge bit order.
            let badge = [2, 7, 0, 8, 9, 1, 25, 26, 5, 21, 23, 22, 3, 24, 20, 4]
                .iter()
                .enumerate()
                .any(|(bit, &t)| t == data.kind && badges & (1 << bit) != 0);
            moves[slot] = Some(Move {
                effect,
                power: data.power,
                accuracy: data.accuracy,
                special: game::is_special_type(data.kind),
                stab: mods.types.contains(&data.kind),
                badge,
                types: [a as u8, b.unwrap_or(10) as u8],
                pp: data.pp,
            });
        }
        let fighter = Self {
            level: mon.level,
            max_hp: mon.max_hp,
            stats: mon.stats,
            mods,
            moves,
        };
        let side = Side {
            hp: mon.hp,
            status: decode_gen2_status(mon.status),
            pp: mon.moves.pp,
            mods,
            drops_left: 6,
        };
        fighter.valid(side).then_some((fighter, side))
    }

    fn gba(mon: &BattleMon, target: &BattleMon) -> Option<(Self, Side)> {
        let a = Gen3Type::from_id(target.type1)?;
        let b = Gen3Type::from_id(target.type2)?;
        if mon.stat_stages[1..].iter().any(|&n| n > 12)
            || mon.status2 != 0
            || mon.species == 0
            || [
                mon.attack,
                mon.defense,
                mon.speed,
                mon.sp_attack,
                mon.sp_defense,
            ]
            .contains(&0)
        {
            return None;
        }
        let stage = |i: usize| mon.stat_stages[i] as i8 - 6;
        let mods = BattleModifiers {
            types: [mon.type1, mon.type2],
            attack: stage(1),
            defense: stage(2),
            accuracy: stage(6),
            evasion: stage(7),
            ..Default::default()
        };
        let stat = |value: u16, index| scaled(value, stage(index), true);
        let stats = Stats {
            attack: stat(mon.attack, 1),
            defense: stat(mon.defense, 2),
            speed: stat(mon.speed, 3),
            special: stat(mon.sp_attack, 4),
            special_defense: Some(stat(mon.sp_defense, 5)),
        };
        let mut moves = [None; 4];
        for (slot, &id) in mon.moves.iter().enumerate() {
            if id == 0 {
                continue;
            }
            let data = gen3_move(id)?;
            let Some(effect) = Move::effect(data.name, data.power, mon.level) else {
                continue;
            };
            let kind = data.move_type;
            moves[slot] = Some(Move {
                effect,
                power: data.power,
                accuracy: data.accuracy,
                special: kind as u8 >= 10,
                stab: mods.types.contains(&(kind as u8)),
                badge: false,
                types: [
                    type_effectiveness(kind, a),
                    if a == b {
                        10
                    } else {
                        type_effectiveness(kind, b)
                    },
                ],
                pp: data.pp,
            });
        }
        let fighter = Self {
            level: mon.level,
            max_hp: mon.max_hp,
            stats,
            mods,
            moves,
        };
        let side = Side {
            hp: mon.hp,
            status: decode_gen3_status(mon.status1),
            pp: mon.pp,
            mods,
            drops_left: 6,
        };
        fighter.valid(side).then_some((fighter, side))
    }
}

fn scaled(value: u16, stage: i8, gba: bool) -> u16 {
    let value = u32::from(value);
    let result = if stage >= 0 {
        value * (2 + stage as u32) / 2
    } else if gba {
        value * 2 / (2 + u32::from(stage.unsigned_abs()))
    } else {
        value * [25, 28, 33, 40, 50, 66][(stage + 6) as usize] / 100
    };
    result.clamp(1, 999) as u16
}

struct Duel {
    game: Game,
    fighters: [Fighter; 2],
}

impl Duel {
    fn accuracy(&self, mv: Move, user: Side, target: Side) -> f64 {
        if matches!(
            mv.effect,
            Effect::Swift
                | Effect::Curse
                | Effect::RaiseAttack
                | Effect::DefenseCurl
                | Effect::Recover
        ) {
            return 1.0;
        }
        let acc = user.mods.accuracy;
        let eva = target.mods.evasion;
        if self.game.gen3() {
            let stage = i32::from((acc - eva).clamp(-6, 6));
            return f64::from(
                (i32::from(mv.accuracy) * (3 + stage.max(0)) / (3 - stage.min(0))).min(100),
            ) / 100.0;
        }
        let ratio = if self.game.gen1() {
            [25, 28, 33, 40, 50, 66, 100, 150, 200, 250, 300, 350, 400]
        } else {
            [33, 36, 43, 50, 60, 75, 100, 133, 166, 200, 233, 266, 300]
        };
        let raw = i32::from(mv.accuracy) * 255 / 100;
        let chance =
            (raw * ratio[(6 + acc) as usize] / 100 * ratio[(6 - eva) as usize] / 100).clamp(1, 255);
        if chance == 255 && !self.game.gen1() {
            1.0
        } else {
            f64::from(chance) / 256.0
        }
    }

    // Active GB stats already include the observed stages. Apply only a
    // hypothetical change, relative to the stage on the observed turn.
    fn damage(&self, p: Position, i: usize, mv: Move) -> u32 {
        let (user, target) = (p[i], p[1 - i]);
        let (a, d) = (&self.fighters[i], &self.fighters[1 - i]);
        if mv.types.contains(&0) {
            return 0;
        }
        if let Effect::Fixed(n) = mv.effect {
            return n.into();
        }
        let gba = self.game.gen3();
        let adjust = |value: u16, current, initial| {
            u32::from(value) * u32::from(scaled(100, current, gba))
                / u32::from(scaled(100, initial, gba))
        };
        let (mut atk, mut def) = if mv.special {
            (
                u32::from(a.stats.special),
                u32::from(d.stats.special_defense.unwrap_or(d.stats.special)),
            )
        } else {
            (
                adjust(a.stats.attack, user.mods.attack, a.mods.attack),
                adjust(d.stats.defense, target.mods.defense, d.mods.defense),
            )
        };
        if !gba && (atk > 255 || def > 255) {
            atk = (atk / 4) & 255;
            def = (def / 4) & 255;
        }
        let power = if mv.effect == Effect::Reversal {
            game::reversal_power(user.hp, a.max_hp)
        } else {
            mv.power
        };
        let mut damage =
            (2 * u32::from(a.level) / 5 + 2) * u32::from(power) * atk.max(1) / def.max(1) / 50;
        if !gba {
            damage = damage.min(997);
        }
        if gba && !mv.special && user.status == Status::Burned {
            damage /= 2;
        }
        damage += 2;
        if mv.badge {
            damage += (damage / 8).max(1);
        }
        if mv.stab {
            damage += damage / 2;
        }
        for factor in mv.types {
            damage = (damage * u32::from(factor) / 10).max(1);
        }
        let ramp = match mv.effect {
            Effect::Rollout => user.mods.rollout + u8::from(user.mods.curled),
            Effect::FuryCutter => user.mods.fury_cutter,
            _ => 0,
        };
        (damage << ramp).min(65535)
    }
}

impl Duel {
    fn legal(&self, p: Position, i: usize, slot: usize) -> Option<Move> {
        let mv = self.fighters[i].moves[slot]?;
        let (side, target) = (p[i], p[1 - i]);
        if side.mods.rollout > 0 {
            return (mv.effect == Effect::Rollout).then_some(mv);
        }
        if side.pp[slot] == 0 || (mv.damaging() && mv.types.contains(&0)) {
            return None;
        }
        use Effect::*;
        let allowed = match mv.effect {
            LowerAccuracy => side.drops_left > 0 && target.mods.accuracy > -6,
            LowerAttack => target.mods.attack > -6,
            LowerDefense => target.mods.defense > -6,
            DefenseCurl => side.mods.defense < 6,
            RaiseAttack => side.mods.attack < 6,
            Sleep => target.status == Status::Healthy,
            DreamEater => matches!(target.status, Status::Asleep { .. }),
            Curse => side.mods.types.contains(&8) && !target.mods.cursed,
            Recover => side.hp < self.fighters[i].max_hp,
            _ => true,
        };
        allowed.then_some(mv)
    }

    fn act(
        &self,
        mut p: Position,
        i: usize,
        slot: Option<usize>,
        mut next: impl FnMut(Position) -> Option<f64>,
    ) -> Option<f64> {
        let Some(slot) = slot else { return next(p) };
        let j = 1 - i;
        if p[i].hp == 0 || p[j].hp == 0 {
            return next(p);
        }
        let mv = self.fighters[i].moves[slot]?;
        match p[i].status {
            Status::Asleep { turns } => {
                p[i].status = if turns <= 1 {
                    Status::Healthy
                } else {
                    Status::Asleep { turns: turns - 1 }
                };
                if turns > 1 || self.game.gen1() {
                    return next(p);
                }
            }
            Status::Frozen => return next(p),
            _ => {}
        }
        let mut odds = 1.0;
        let mut result = 0.0;
        if p[i].status == Status::Paralyzed {
            result += 0.25 * next(p)?;
            odds = 0.75;
        }
        if p[i].mods.rollout == 0 {
            p[i].pp[slot] -= 1;
        }
        use Effect::*;
        if mv.effect != FuryCutter {
            p[i].mods.fury_cutter = 0;
        }
        if mv.effect == DreamEater && !matches!(p[j].status, Status::Asleep { .. }) {
            return Some(result + odds * next(p)?);
        }
        let hit = self.accuracy(mv, p[i], p[j]);
        if hit < 1.0 {
            let mut miss = p;
            miss[i].mods.rollout = 0;
            miss[i].mods.fury_cutter = 0;
            result += odds * (1.0 - hit) * next(miss)?;
        }
        odds *= hit;
        let max_hp = self.fighters[i].max_hp;
        match mv.effect {
            Sleep => {
                // Remaining turns beyond the search horizon are equivalent.
                let (start, end) = if self.game.gen1() {
                    (1, 7)
                } else if self.game.gen3() {
                    (2, 5)
                } else {
                    (2, 8)
                };
                // At most two actions can decrement the counter. Four or
                // more turns always leave at least two at the horizon.
                for turns in start..=4 {
                    p[j].status = Status::Asleep { turns };
                    let count = if turns == 4 { end - 3 } else { 1 };
                    result += odds * next(p)? * f64::from(count) / f64::from(end - start + 1);
                }
                return Some(result);
            }
            Curse => {
                p[i].hp = p[i].hp.saturating_sub((max_hp / 2).max(1));
                p[j].mods.cursed = true;
            }
            Recover => p[i].hp = (p[i].hp + max_hp / 2).min(max_hp),
            LowerAccuracy => {
                p[i].drops_left -= 1;
                p[j].mods.accuracy -= 1;
            }
            LowerAttack => p[j].mods.attack -= 1,
            LowerDefense => p[j].mods.defense -= 1,
            RaiseAttack => p[i].mods.attack = (p[i].mods.attack + 2).min(6),
            DefenseCurl => {
                p[i].mods.defense += 1;
                p[i].mods.curled = true;
            }
            _ => {
                let base = self.damage(p, i, mv);
                if mv.effect == Rollout {
                    p[i].mods.rollout = (p[i].mods.rollout + 1) % 5;
                }
                if mv.effect == FuryCutter {
                    p[i].mods.fury_cutter = (p[i].mods.fury_cutter + 1).min(4);
                }
                let (low, high) = mv.rolls(self.game);
                // Combine equal integer losses, including every overkill roll.
                let mut first = low;
                while first <= high {
                    let damage = (base * first / high).max(1).min(p[j].hp.into());
                    let last = if damage == u32::from(p[j].hp) {
                        high
                    } else {
                        (((damage + 1) * high - 1) / base).min(high)
                    };
                    let mut branch = p;
                    branch[j].hp -= damage as u16;
                    if mv.effect == DreamEater {
                        branch[i].hp = (branch[i].hp + (damage as u16 / 2).max(1)).min(max_hp);
                    }
                    result += odds * f64::from(last - first + 1) / f64::from(high - low + 1)
                        * next(branch)?;
                    first = last + 1;
                }
                return Some(result);
            }
        }
        Some(result + odds * next(p)?)
    }

    fn score(&self, p: Position, early: bool) -> f64 {
        let health = |i: usize| f64::from(p[i].hp) / f64::from(self.fighters[i].max_hp);
        let terminal = if early { 11.0 } else { 10.0 };
        if p[US].hp == 0 {
            return -terminal - health(FOE);
        }
        if p[FOE].hp == 0 {
            return terminal + health(US);
        }
        let impaired = |s: Side| match s.status {
            Status::Asleep { turns: 2.. } | Status::Frozen => 0.35,
            Status::Paralyzed => 0.12,
            _ => 0.0,
        };
        health(US) - 1.3 * health(FOE) + impaired(p[FOE]) - impaired(p[US])
    }

    // In a last-turn exchange of plain attacks the score is linear in
    // surviving HP. Two marginal distributions suffice even on a speed tie.
    // Returns the chance of a KO and the target's mean remaining HP share
    // (including zero for a KO). No independence assumption across turns.
    fn marginal(&self, p: Position, i: usize, slot: Option<usize>) -> Option<(f64, f64)> {
        let target = p[1 - i];
        let mv = self.fighters[i].moves[slot?]?;
        if !mv.damaging()
            // A slower user can change power after the first hit.
            || matches!(mv.effect, Effect::DreamEater | Effect::Reversal)
            || target.status != Status::Healthy
            || target.mods.cursed
        {
            return None;
        }
        let base = self.damage(p, i, mv);
        let (low, high) = mv.rolls(self.game);
        let hp = u32::from(target.hp);
        let mut kos = 0;
        let mut loss = 0;
        for roll in low..=high {
            let damage = (base * roll / high).max(1);
            kos += u32::from(damage >= hp);
            loss += damage.min(hp);
        }
        let weight = self.accuracy(mv, p[i], target) / f64::from(high - low + 1);
        let remaining =
            (f64::from(hp) - weight * f64::from(loss)) / f64::from(self.fighters[1 - i].max_hp);
        Some((weight * f64::from(kos), remaining))
    }

    fn turn(
        &self,
        p: Position,
        slots: [Option<usize>; 2],
        first_turn: bool,
        budget: &mut u32,
    ) -> Option<f64> {
        let rank = |i: usize| {
            let priority = slots[i]
                .and_then(|s| self.fighters[i].moves[s])
                .is_some_and(|mv| mv.effect == Effect::Priority);
            let speed = self.fighters[i].stats.speed;
            let slow = self.game.gen3() && p[i].status == Status::Paralyzed;
            (priority, if slow { (speed / 4).max(1) } else { speed })
        };
        let order = rank(US).cmp(&rank(FOE));
        if !first_turn
            && let Some((win, their_hp)) = self.marginal(p, US, slots[US])
            && let Some((loss, our_hp)) = self.marginal(p, FOE, slots[FOE])
        {
            *budget = budget.checked_sub(1)?;
            let current = |i: usize| f64::from(p[i].hp) / f64::from(self.fighters[i].max_hp);
            let neither = our_hp * (1.0 - win) - 1.3 * their_hp * (1.0 - loss);
            let us_first = win * (10.0 + current(US)) - loss * (10.0 * (1.0 - win) + their_hp);
            let foe_first = win * (10.0 * (1.0 - loss) + our_hp) - loss * (10.0 + current(FOE));
            return Some(
                neither
                    + match order {
                        std::cmp::Ordering::Greater => us_first,
                        std::cmp::Ordering::Less => foe_first,
                        std::cmp::Ordering::Equal => (us_first + foe_first) * 0.5,
                    },
            );
        }
        let mut ordered = |first: usize| {
            let second = 1 - first;
            self.act(p, first, slots[first], |p| {
                self.act(p, second, slots[second], |mut p| {
                    *budget = budget.checked_sub(1)?;
                    if p[US].hp > 0 && p[FOE].hp > 0 {
                        for (s, mon) in p.iter_mut().zip(&self.fighters) {
                            if matches!(s.status, Status::Poisoned | Status::Burned) {
                                let divisor = if self.game.gen1() { 16 } else { 8 };
                                s.hp = s.hp.saturating_sub((mon.max_hp / divisor).max(1));
                            }
                            if s.mods.cursed {
                                s.hp = s.hp.saturating_sub((mon.max_hp / 4).max(1));
                            }
                        }
                    }
                    if first_turn && p[US].hp > 0 && p[FOE].hp > 0 {
                        return Some(
                            self.best(p, false, budget)?
                                .map_or_else(|| self.score(p, false), |(_, score)| score),
                        );
                    }
                    Some(self.score(p, first_turn))
                })
            })
        };
        match order {
            std::cmp::Ordering::Greater => ordered(US),
            std::cmp::Ordering::Less => ordered(FOE),
            std::cmp::Ordering::Equal => Some((ordered(US)? + ordered(FOE)?) * 0.5),
        }
    }

    // A reply is chosen before random outcomes. Stop considering a candidate
    // once even its upper bound cannot beat a completed alternative.
    fn worst(
        &self,
        p: Position,
        slot: Option<usize>,
        first_turn: bool,
        floor: f64,
        budget: &mut u32,
    ) -> Option<f64> {
        let mut worst = f64::INFINITY;
        for foe in 0..4 {
            if self.legal(p, FOE, foe).is_none() {
                continue;
            }
            worst = worst.min(self.turn(p, [slot, Some(foe)], first_turn, budget)?);
            if worst < floor - 1e-9 {
                break;
            }
        }
        if worst.is_infinite() {
            return self.turn(p, [slot, None], first_turn, budget);
        }
        Some(worst)
    }

    fn best(
        &self,
        p: Position,
        first_turn: bool,
        budget: &mut u32,
    ) -> Option<Option<(usize, f64)>> {
        let mut best = None;
        let mut score = f64::NEG_INFINITY;
        let mut tie = (false, 0, 0);
        for slot in 0..4 {
            let Some(mv) = self.legal(p, US, slot) else {
                continue;
            };
            let value = self.worst(p, Some(slot), first_turn, score, budget)?;
            let key = (mv.damaging(), mv.pp, p[US].pp[slot]);
            if value > score + 1e-9 || ((value - score).abs() <= 1e-9 && key > tie) {
                best = Some((slot, value));
                score = value;
                tie = key;
            }
        }
        Some(best)
    }
}

/// A search can compare only the bag and party actions already admitted by
/// the caller. The move submenu passes no alternatives.
pub(crate) fn choose(
    obs: &Observation,
    drops_left: u8,
    alternatives: &[BattleAction],
) -> Option<BattleAction> {
    let game = Game::from_id(&obs.game_id)?;
    let battle = obs.battle.as_ref()?;
    if obs.scene != Scene::Battle
        || obs.schema_version != crate::observation::SCHEMA_VERSION
        || battle.kind != BattleKind::Trainer
        || game.gen3()
    {
        return None;
    }
    let [ours, theirs] = battle.modifiers?;
    if ours.rollout != 0 {
        return None;
    }
    let badges = if game == Game::Crystal {
        let facts = obs.story_facts.as_ref()?;
        u16::from_le_bytes([facts.johto_badges?, facts.kanto_badges?])
    } else {
        0
    };
    let pair = |mon, mods: BattleModifiers| {
        let (player, mut me) = Fighter::gb(game, mon, mods, theirs.types, badges)?;
        me.drops_left = drops_left;
        let (foe, enemy) = Fighter::gb(game, &battle.opponent, theirs, mods.types, 0)?;
        let duel = Duel {
            game,
            fighters: [player, foe],
        };
        let pos = [me, enemy];
        (0..4)
            .any(|slot| duel.legal(pos, FOE, slot).is_some())
            .then_some((duel, pos))
    };
    let (duel, p) = pair(&battle.player, ours)?;
    let mut budget = MAX_OUTCOMES;
    let mut best = duel
        .best(p, true, &mut budget)?
        .map(|(slot, score)| (BattleAction::UseMove(slot), score));
    for &action in alternatives {
        let floor = best.map_or(f64::NEG_INFINITY, |(_, v)| v);
        let score = match action {
            BattleAction::UseItem { item, .. } => {
                let mut after = p;
                let heal = CRYSTAL_HEAL_ITEMS.iter().find(|h| h.item == item);
                if let Some(h) = heal {
                    let cap = battle.player.max_hp;
                    after[US].hp = (after[US].hp + h.amount.unwrap_or(cap)).min(cap);
                }
                if heal.is_none() || item == ITEM_FULL_RESTORE {
                    after[US].status = Status::Healthy;
                }
                duel.worst(after, None, true, floor, &mut budget)?
            }
            BattleAction::SwitchTo(slot) => {
                let mon = obs.party.as_ref()?.get(slot)?;
                let types = game::species_types(game, mon.species_index)?;
                let (switched, pos) = pair(
                    mon,
                    BattleModifiers {
                        types,
                        ..Default::default()
                    },
                )?;
                switched.worst(pos, None, true, floor, &mut budget)?
            }
            BattleAction::UseMove(_) => continue,
        };
        if score > floor + 1e-9 {
            best = Some((action, score));
        }
    }
    best.map(|(action, _)| action)
}

/// Shadow evaluation for the typed LeafGreen and Emerald readers. Keeps wide
/// move IDs intact. No implicit use in live GBA play.
pub fn gen3_move_slot(game: Game, battle: &LeafGreenBattle) -> Option<usize> {
    if !game.gen3()
        || battle.control != BattleControl::ChooseMove
        || battle.outcome != 0
        || battle.battle_type_flags & 3 != 0
    {
        return None;
    } // doubles or link
    let (player, me) = Fighter::gba(&battle.player, &battle.opponent)?;
    let (foe, enemy) = Fighter::gba(&battle.opponent, &battle.player)?;
    let duel = Duel {
        game,
        fighters: [player, foe],
    };
    let pos = [me, enemy];
    if !(0..4).any(|slot| duel.legal(pos, FOE, slot).is_some()) {
        return None;
    }
    let mut budget = MAX_OUTCOMES;
    Some(duel.best(pos, true, &mut budget)??.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::crystal_care::{ITEM_AWAKENING, ITEM_SUPER_POTION},
        observation::{ItemCount, Moves},
        routine::{BattlePlan, BattleState, choose_battle_action, choose_move},
        story::{Pockets, StoryFacts},
        testkit::{battle, mon, overworld},
    };

    fn trainer(ours: [u8; 4], theirs: [u8; 4]) -> Observation {
        let make = |ids, speed| {
            let mut m = mon(19, [0x88; 2], 60);
            m.level = 25;
            m.max_hp = 60;
            m.moves = Moves {
                ids,
                pp: ids.map(|id| if id == 0 { 0 } else { 5 }),
            };
            m.stats = Stats {
                attack: 50,
                defense: 50,
                speed,
                special: 50,
                special_defense: Some(50),
            };
            m
        };
        let mut obs = battle(&overworld(vec![make(ours, 51)], 0), make(theirs, 50), &[]);
        obs.game_id = Game::Crystal.id().into();
        let b = obs.battle.as_mut().unwrap();
        b.kind = BattleKind::Trainer;
        b.modifiers = Some([BattleModifiers::default(); 2]);
        obs.story_facts = Some(StoryFacts {
            johto_badges: Some(0),
            kanto_badges: Some(0),
            ..Default::default()
        });
        obs
    }

    fn pair(obs: &Observation) -> (Duel, Position) {
        let b = obs.battle.as_ref().unwrap();
        let [a, d] = b.modifiers.unwrap();
        let (player, me) = Fighter::gb(Game::Crystal, &b.player, a, d.types, 0).unwrap();
        let (foe, enemy) = Fighter::gb(Game::Crystal, &b.opponent, d, a.types, 0).unwrap();
        (
            Duel {
                game: Game::Crystal,
                fighters: [player, foe],
            },
            [me, enemy],
        )
    }

    #[test]
    fn flail_depends_on_health_when_the_move_executes() {
        let (duel, mut p) = pair(&trainer([175, 0, 0, 0], [1, 0, 0, 0]));
        let mv = duel.legal(p, US, 0).unwrap();
        assert_eq!(mv.rolls(Game::Crystal), (1, 1));
        assert!(duel.marginal(p, US, Some(0)).is_none());
        let full = duel.damage(p, US, mv);
        p[US].hp = 1;
        let low = duel.damage(p, US, mv);
        assert!(low > full);
        p[US].hp = 42;
        let before = duel.damage(p, US, mv);
        let after = duel
            .act(p, FOE, Some(0), |q| Some(f64::from(duel.damage(q, US, mv))))
            .unwrap();
        assert!(after > f64::from(before));
    }

    #[test]
    fn distributions_include_every_roll_and_the_gen1_miss() {
        let (mut duel, p) = pair(&trainer([1, 0, 0, 0], [1, 0, 0, 0]));
        let pound = duel.legal(p, US, 0).unwrap();
        // Level factor 12, 40 power, equal stats, STAB: (9+2)*1.5 = 16.
        assert_eq!(duel.damage(p, US, pound), 16);
        let mean = |duel: &Duel| {
            duel.act(p, US, Some(0), |q| Some(f64::from(60 - q[FOE].hp)))
                .unwrap()
        };
        let expected = f64::from((217..=255).map(|roll| 16 * roll / 255).sum::<i32>()) / 39.0;
        assert!((mean(&duel) - expected).abs() < 1e-10);
        duel.game = Game::Yellow;
        assert!((mean(&duel) - expected * 255.0 / 256.0).abs() < 1e-10);
    }

    #[test]
    fn last_turn_matches_exhaustive_outcomes_in_both_orders_and_ties() {
        let (mut duel, mut p) = pair(&trainer([33, 0, 0, 0], [33, 0, 0, 0]));
        for speed in [49, 50, 51] {
            duel.fighters[0].stats.speed = speed;
            for hp in [5, 14, 15, 60] {
                p[US].hp = hp;
                p[FOE].hp = 14;
                let exhaustive = |first| {
                    duel.act(p, first, Some(0), |q| {
                        duel.act(q, 1 - first, Some(0), |r| Some(duel.score(r, false)))
                    })
                    .unwrap()
                };
                let expected = match speed {
                    49 => exhaustive(FOE),
                    51 => exhaustive(US),
                    _ => (exhaustive(US) + exhaustive(FOE)) / 2.0,
                };
                let mut budget = 1;
                let actual = duel
                    .turn(p, [Some(0), Some(0)], false, &mut budget)
                    .unwrap();
                assert!((actual - expected).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn grouped_sleep_preserves_the_probability_of_waking_within_two_turns() {
        let (mut duel, p) = pair(&trainer([147, 0, 0, 0], [1, 0, 0, 0]));
        for (game, expected) in [
            (Game::Crystal, 1.0 / 7.0),
            (Game::Yellow, (255.0 / 256.0) * (2.0 / 7.0) + 1.0 / 256.0),
            (Game::Emerald, 1.0 / 4.0),
        ] {
            duel.game = game;
            let healthy = duel
                .act(p, US, Some(0), |q| {
                    duel.act(q, FOE, Some(0), |r| {
                        duel.act(r, FOE, Some(0), |t| {
                            Some(f64::from(t[FOE].status == Status::Healthy))
                        })
                    })
                })
                .unwrap();
            assert!((healthy - expected).abs() < 1e-10);
        }
    }

    #[test]
    fn setup_can_prevent_a_fatal_attack_and_the_foe_chooses_its_worst_reply() {
        let mut obs = trainer([1, 147, 0, 0], [45, 82, 0, 0]); // Pound / Spore against Growl / Dragon Rage
        obs.battle.as_mut().unwrap().player.hp = 30;
        assert_eq!(choose(&obs, 2, &[]), Some(BattleAction::UseMove(1)));
        assert_eq!(
            choose_move(&obs, &BattlePlan::DEFAULT, &BattleState::default()),
            Some(0)
        );
        obs.battle.as_mut().unwrap().opponent.hp = 8;
        assert_eq!(choose(&obs, 2, &[]), Some(BattleAction::UseMove(0)));
    }

    #[test]
    fn priority_beats_a_faster_ko_and_zero_pp_is_never_selected() {
        let mut obs = trainer([70, 98, 0, 0], [82, 0, 0, 0]);
        let b = obs.battle.as_mut().unwrap();
        b.player.hp = 10;
        b.player.stats.speed = 49;
        b.opponent.hp = 10;
        assert_eq!(choose(&obs, 2, &[]), Some(BattleAction::UseMove(1)));
        obs.battle.as_mut().unwrap().player.moves.pp[1] = 0;
        assert_eq!(choose(&obs, 2, &[]), Some(BattleAction::UseMove(0)));
        obs.battle.as_mut().unwrap().player.stats.speed = 50;
        let (duel, p) = pair(&obs);
        let mut budget = MAX_OUTCOMES;
        // Both can KO first, equal HP and speed give each half of the mass.
        assert!(
            duel.turn(p, [Some(0), Some(0)], true, &mut budget)
                .unwrap()
                .abs()
                < 1e-9
        );
        assert!(duel.best(p, true, &mut 0).is_none());
    }

    #[test]
    fn lock_and_ramps_track_hits_and_reset_on_miss_or_change() {
        let (duel, mut p) = pair(&trainer([205, 210, 1, 0], [1, 0, 0, 0]));
        let rollout = duel.legal(p, US, 0).unwrap();
        let cutter = duel.legal(p, US, 1).unwrap();
        let base = duel.damage(p, US, rollout);
        let start = duel.damage(p, US, cutter);
        p[US].mods.fury_cutter = 3;
        assert_eq!(duel.damage(p, US, cutter), start * 8);
        duel.act(p, US, Some(2), |q| {
            assert_eq!(q[US].mods.fury_cutter, 0);
            Some(0.0)
        })
        .unwrap();
        p[US].mods.rollout = 2;
        p[US].mods.curled = true;
        p[US].pp[0] = 0;
        assert_eq!(duel.damage(p, US, rollout), base * 8);
        assert!(duel.legal(p, US, 1).is_none());
        assert!(duel.legal(p, US, 0).is_some());
        let probability = duel
            .act(p, US, Some(0), |q| Some(f64::from(q[US].mods.rollout == 3)))
            .unwrap();
        assert_eq!(probability, 229.0 / 256.0);
        p[US].mods.rollout = 4;
        duel.act(p, US, Some(0), |q| {
            assert_eq!(q[US].mods.rollout, 0);
            Some(0.0)
        })
        .unwrap();
    }

    #[test]
    fn ghost_curse_and_dream_eater_have_conditions() {
        let mut obs = trainer([174, 138, 0, 0], [52, 0, 0, 0]);
        obs.battle.as_mut().unwrap().modifiers.as_mut().unwrap()[US].types = [8, 3];
        let (duel, mut p) = pair(&obs);
        assert!(duel.legal(p, US, 1).is_none());
        p[FOE].status = Status::Asleep { turns: 2 };
        assert!(duel.legal(p, US, 1).is_some());
        duel.act(p, US, Some(0), |q| {
            assert_eq!(q[US].hp, 30);
            assert!(q[FOE].mods.cursed);
            assert!(duel.legal(q, US, 0).is_none());
            Some(0.0)
        })
        .unwrap();
    }

    #[test]
    fn items_and_switches_require_permission_and_current_evidence() {
        let mut obs = trainer([1, 0, 0, 0], [1, 0, 0, 0]);
        let action =
            |o: &Observation| choose_battle_action(o, &BattlePlan::SEARCH, &BattleState::default());
        obs.battle.as_mut().unwrap().player.status = 4;
        assert_eq!(action(&obs), Some(BattleAction::UseMove(0)));
        obs.pockets = Some(Pockets {
            items: Some(vec![
                ItemCount {
                    item: ITEM_AWAKENING,
                    count: 1,
                },
                ItemCount {
                    item: ITEM_SUPER_POTION,
                    count: 1,
                },
            ]),
            ..Default::default()
        });
        assert!(matches!(
            action(&obs),
            Some(BattleAction::UseItem {
                item: ITEM_AWAKENING,
                ..
            })
        ));
        let b = obs.battle.as_mut().unwrap();
        b.player.status = 0;
        b.player.hp = 8;
        assert!(matches!(
            action(&obs),
            Some(BattleAction::UseItem {
                item: ITEM_SUPER_POTION,
                ..
            })
        ));
        let b = obs.battle.as_mut().unwrap();
        b.opponent.hp = 5;
        assert_eq!(action(&obs), Some(BattleAction::UseMove(0)));
        let b = obs.battle.as_mut().unwrap();
        b.player.hp = 60;
        b.opponent.species_index = 92;
        b.modifiers.as_mut().unwrap()[FOE].types = [8, 3];
        b.opponent.moves.ids[0] = 52;
        let mut backup = b.player.clone();
        backup.species_index = 155;
        backup.moves.ids[0] = 52;
        obs.party.as_mut().unwrap().push(backup);
        assert_eq!(action(&obs), Some(BattleAction::SwitchTo(1)));
        obs.party.as_mut().unwrap()[1].egg = true;
        assert!(!matches!(action(&obs), Some(BattleAction::SwitchTo(_))));
    }

    #[test]
    fn unobserved_screens_and_rage_defer_to_the_existing_policy() {
        let mut obs = trainer([33, 43, 108, 52], [10, 43, 99, 55]);
        let b = obs.battle.as_mut().unwrap();
        b.player.level = 21;
        b.player.species_index = 156;
        b.opponent.level = 16;
        b.opponent.species_index = 159;
        b.modifiers.as_mut().unwrap()[US].types = [20; 2];
        b.modifiers.as_mut().unwrap()[FOE].types = [21; 2];
        let deferred = |obs: &Observation| {
            assert_eq!(choose(obs, 2, &[]), None);
            let state = BattleState::default();
            assert_eq!(
                choose_move(obs, &BattlePlan::SEARCH, &state),
                choose_move(obs, &BattlePlan::SMOKESCREEN, &state)
            );
        };
        deferred(&obs);
        let mut screen = trainer([33, 45, 75, 115], [98, 43, 210, 0]);
        deferred(&screen);
        screen.battle.as_mut().unwrap().player.moves.pp[3] = 0;
        deferred(&screen);
        deferred(&trainer([1, 0, 0, 0], [1, 113, 0, 0]));

        // A spent Rage is no longer an available reply. Similar names
        // such as Dragon Rage still use their modeled fixed damage.
        let mut spent = trainer([99, 1, 0, 0], [82, 0, 0, 0]);
        deferred(&spent);
        spent.battle.as_mut().unwrap().player.moves.pp[0] = 0;
        assert_eq!(choose(&spent, 2, &[]), Some(BattleAction::UseMove(1)));
    }

    #[test]
    fn unsupported_unknown_and_unstable_inputs_decline_search() {
        let obs = trainer([1, 0, 0, 0], [1, 0, 0, 0]);
        for change in [
            (|o: &mut Observation| o.scene = Scene::Unknown) as fn(&mut Observation),
            |o| o.story_facts = None,
            |o| o.battle.as_mut().unwrap().kind = BattleKind::Wild,
            |o| o.battle.as_mut().unwrap().modifiers = None,
            |o| o.battle.as_mut().unwrap().opponent.moves.ids[0] = 255,
            |o| o.battle.as_mut().unwrap().player.hp = 0,
            |o| o.battle.as_mut().unwrap().player.status = 0x88,
            |o| o.battle.as_mut().unwrap().opponent.stats.defense = 0,
            |o| o.battle.as_mut().unwrap().modifiers.as_mut().unwrap()[FOE].types[0] = 255,
            |o| o.battle.as_mut().unwrap().modifiers.as_mut().unwrap()[US].accuracy = -7,
        ] {
            let mut bad = obs.clone();
            change(&mut bad);
            assert_eq!(choose(&bad, 2, &[]), None);
        }
    }

    #[test]
    fn wide_gba_moves_and_controller_gates() {
        let mon = BattleMon {
            species: 4,
            attack: 50,
            defense: 50,
            speed: 50,
            sp_attack: 50,
            sp_defense: 50,
            moves: [33, 280, 0, 0],
            pp: [5, 5, 0, 0],
            type1: 0,
            type2: 0,
            hp: 60,
            max_hp: 60,
            level: 25,
            item: 0,
            status1: 0,
            status2: 0,
            stat_stages: [6; 8],
            personality: 0,
            ot_id: 0,
        };
        let mut b = LeafGreenBattle {
            battle_type_flags: 0,
            outcome: 0,
            action_cursor: 0,
            move_cursor: 0,
            control: BattleControl::ChooseMove,
            player: mon.clone(),
            opponent: mon,
        };
        for game in [Game::LeafGreen, Game::Emerald] {
            assert_eq!(gen3_move_slot(game, &b), Some(1));
        }
        b.player.defense = 0;
        assert_eq!(gen3_move_slot(Game::Emerald, &b), None);
        b.player.defense = 50;
        b.battle_type_flags = 1;
        assert_eq!(gen3_move_slot(Game::Emerald, &b), None);
        b.battle_type_flags = 0;
        b.control = BattleControl::Waiting;
        assert_eq!(gen3_move_slot(Game::Emerald, &b), None);
    }

    #[test]
    #[ignore = "Synthetic timing sample. Run in release mode with --nocapture."]
    fn search_latency() {
        let cases = [
            trainer([33, 43, 108, 52], [33, 44, 55, 0]),
            trainer([52, 15, 29, 172], [95, 138, 247, 0]),
            trainer([52, 98, 45, 0], [205, 23, 208, 0]),
        ];
        for obs in cases {
            let mut times = Vec::new();
            for _ in 0..1000 {
                let t = std::time::Instant::now();
                let action = choose(std::hint::black_box(&obs), 2, &[]);
                times.push(t.elapsed());
                assert!(action.is_some());
            }
            times.sort_unstable();
            println!(
                "foe={:?} median={:?} p95={:?}",
                obs.battle.unwrap().opponent.moves.ids,
                times[500],
                times[949]
            );
        }
    }
}
