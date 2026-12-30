//! First-turn switch training only. Bound the immediate hit on the incoming
//! reserve, not the next turn, subsequent status effects or the entire fight.
use crate::{
    Result,
    game::{Game, MoveData, is_special_type, move_data, species_types, type_multipliers},
    observation::{BattleModifiers, Observation, Pokemon},
    training_switch::confirmed_pair,
};

const GAME: Game = Game::Crystal;

fn neutral(mon: &Pokemon) -> Result<BattleModifiers> {
    Ok(BattleModifiers {
        types: species_types(GAME, mon.species_index).ok_or("Unread training types")?,
        ..Default::default()
    })
}

// Crystal BattleCommand_DamageCalc: an ordinary critical doubles the
// quotient before adding two. Use the unboosted reserve's defenses. No
// weather, held items, stages or previous turns are assumed on this trip.
fn high_hit(foe: &Pokemon, reserve: &Pokemon, mv: MoveData) -> Result<u32> {
    let (power, hits) = match mv.effect {
        "EFFECT_CONFUSE"
        | "EFFECT_DEFENSE_UP"
        | "EFFECT_DEFENSE_DOWN"
        | "EFFECT_SPEED_DOWN_2"
        | "EFFECT_ACCURACY_DOWN" => return Ok(0),
        "EFFECT_MAGNITUDE" => (150, 1),
        "EFFECT_MULTI_HIT" => (mv.power, 5),
        "EFFECT_DOUBLE_HIT" => (mv.power, 2),
        // A new Rollout starts at base power, never with Defense Curl.
        "EFFECT_ROLLOUT"
        | "EFFECT_NORMAL_HIT"
        | "EFFECT_FLINCH_HIT"
        | "EFFECT_SELFDESTRUCT"
        | "EFFECT_ALWAYS_HIT"
        | "EFFECT_STOMP" => (mv.power, 1),
        // This includes trapping, OHKO, copied moves and residual damage.
        _ => return Err(format!("Unsupported training threat {}", mv.name).into()),
    };
    let (attack, defense) = if is_special_type(mv.kind) {
        (
            foe.stats.special,
            reserve
                .stats
                .special_defense
                .ok_or("Unread Special Defense")?,
        )
    } else {
        (foe.stats.attack, reserve.stats.defense)
    };
    // Reject the separate stat truncation path rather than estimating it.
    if !(1..=255).contains(&attack) || !(1..=255).contains(&defense) || power <= 1 {
        return Err("Unsupported training damage inputs".into());
    }
    let defense = if mv.effect == "EFFECT_SELFDESTRUCT" {
        (defense / 2).max(1)
    } else {
        defense
    };
    let level = 2 * u32::from(foe.level) / 5 + 2;
    let base = level * u32::from(power) * u32::from(attack) / u32::from(defense) / 50;
    let mut damage = (2 * base).min(997) + 2;
    if neutral(foe)?.types.contains(&mv.kind) {
        damage += damage / 2;
    }
    let (first, second) = type_multipliers(GAME, mv.kind, neutral(reserve)?.types);
    let second = second.unwrap_or(10);
    if first == 0 || second == 0 {
        return Ok(0);
    }
    // The chart can apply weaknesses before resistances even when the
    // defender lists its resistant type first. Bound both rounding orders.
    let scaled = |a: u32, b: u32| ((damage * a / 10).max(1) * b / 10).max(1);
    Ok(scaled(first, second).max(scaled(second, first)) * hits)
}

#[derive(Debug, serde::Serialize)]
struct Threat {
    name: &'static str,
    damage_bound: u32,
}

#[derive(Debug, serde::Serialize)]
pub(crate) struct SwitchRisk {
    scope: &'static str,
    incoming_hp: u16,
    pub(crate) damage_bound: u32,
    hp_floor: u32,
    limiting_moves: Vec<&'static str>,
    moves: Vec<Threat>,
}

/// Caller must establish a fresh wild greeting and check the sampled
/// trapping flags separately. Only inspect the very first FIGHT menu.
pub(crate) fn screen(o: &Observation, slot: u8) -> Result<SwitchRisk> {
    let (battle, reserve) = confirmed_pair(o, slot)?;
    let foe = &battle.opponent;
    if o.frame == 0
        || battle.modifiers != Some([neutral(&battle.player)?, neutral(foe)?])
        || [&battle.player, foe, reserve].iter().any(|mon| {
            mon.status != 0
                || mon.hp != mon.max_hp
                || mon.held_item != Some(0)
                || !(1..=100).contains(&mon.level)
        })
    {
        return Err(
            "Expected healthy, item-free participants and neutral training modifiers".into(),
        );
    }
    let mut threats = Vec::with_capacity(4);
    let moves = &foe.moves;
    for (i, id) in moves.ids.into_iter().enumerate() {
        if id == 0 && moves.pp[i] == 0 {
            continue;
        }
        let mv = move_data(GAME, id).ok_or("Unread training move")?;
        if moves.ids[..i].contains(&0) || moves.ids[..i].contains(&id) || moves.pp[i] != mv.pp {
            return Err("Expected distinct, unspent enemy moves on the opening turn".into());
        }
        threats.push(Threat {
            name: mv.name,
            damage_bound: high_hit(foe, reserve, mv)?,
        });
    }
    let high = threats
        .iter()
        .map(|t| t.damage_bound)
        .max()
        .ok_or("Missing training opponent moves")?;
    let limiting_moves: Vec<_> = threats
        .iter()
        .filter(|t| high > 0 && t.damage_bound == high)
        .map(|t| t.name)
        .collect();
    if high >= u32::from(reserve.hp) {
        return Err(format!(
            "Training switch risks {high} damage against {} HP from {}. Choose a veteran with higher max HP or better defenses before retrying.",
            reserve.hp,
            limiting_moves.join(" or ")
        )
        .into());
    }
    Ok(SwitchRisk {
        scope: "opening_direct_damage_only",
        incoming_hp: reserve.hp,
        damage_bound: high,
        hp_floor: u32::from(reserve.hp) - high,
        limiting_moves,
        moves: threats,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::{find_move_id, methods::species_name},
        observation::{EncounterKind, Player},
        testkit::{battle, mon, overworld},
    };

    fn opening(species: u8, names: &[&str]) -> Observation {
        let mut lead = mon(60, [0x88; 2], 20);
        lead.level = 10;
        lead.species = Some(species_name(60).into());
        lead.nickname = Some("Bubbles".into());
        lead.held_item = Some(0);
        let mut reserve = lead.clone();
        reserve.nickname = Some("Leaf".into());
        reserve.species_index = 154;
        reserve.species = Some(species_name(154).into());
        reserve.level = 58;
        reserve.hp = 193;
        reserve.max_hp = 193;
        reserve.stats.defense = 158;
        reserve.stats.special_defense = Some(156);
        let mut foe = mon(species, [0x77; 2], 20);
        foe.level = 34;
        foe.species = Some(species_name(species).into());
        foe.shiny = Some(false);
        foe.held_item = Some(0);
        foe.stats.attack = 75;
        foe.stats.special = 50;
        foe.moves.ids.fill(0);
        foe.moves.pp.fill(0);
        for (i, name) in names.iter().enumerate() {
            let id = find_move_id(GAME, name).unwrap();
            foe.moves.ids[i] = id;
            foe.moves.pp[i] = move_data(GAME, id).unwrap().pp;
        }
        let modifiers = [neutral(&lead).unwrap(), neutral(&foe).unwrap()];
        let mut o = battle(
            &overworld(vec![lead, reserve], 0),
            foe,
            &["\u{25b6}FIGHT PKMN", "PACK RUN"],
        );
        o.frame = 100;
        o.battle.as_mut().unwrap().modifiers = Some(modifiers);
        o.game_id = GAME.id().into();
        o.player = Some(Player {
            name: "Test".into(),
            trainer_id: 9,
            money: 1,
            badges: 255,
        });
        o.encounter_kind = Some(EncounterKind::Normal);
        let place = o.location.as_mut().unwrap();
        place.map_group = Some(3);
        place.map_id = 91;
        place.map = Some("VICTORY_ROAD".into());
        o
    }

    #[test]
    fn resistance_first_cannot_hide_an_odd_hit_point() {
        let mut o = opening(75, &["ROLLOUT"]);
        let target = &mut o.party.as_mut().unwrap()[1];
        target.species_index = 227;
        target.species = Some(species_name(227).into());
        assert_eq!(screen(&o, 2).unwrap().damage_bound, 15);
    }

    #[test]
    fn opening_threat_uses_the_largest_critical_and_halves_defense_for_explosions() {
        let bat = opening(42, &["SUPERSONIC", "BITE", "CONFUSE_RAY", "WING_ATTACK"]);
        assert_eq!(screen(&bat, 2).unwrap().damage_bound, 54);
        let rock = opening(75, &["MAGNITUDE", "SELFDESTRUCT", "HARDEN", "ROLLOUT"]);
        assert_eq!(screen(&rock, 2).unwrap().damage_bound, 114);
        assert_eq!(
            screen(&opening(75, &["MAGNITUDE"]), 2)
                .unwrap()
                .damage_bound,
            33
        );
        assert_eq!(
            screen(&opening(75, &["EXPLOSION"]), 2)
                .unwrap()
                .damage_bound,
            144
        );
        assert_eq!(screen(&opening(42, &["BITE"]), 2).unwrap().damage_bound, 12);
    }

    #[test]
    fn report_separates_tied_direct_threats_from_status_moves() {
        let o = opening(75, &["SLAM", "HARDEN", "STRENGTH"]);
        let risk = serde_json::to_value(screen(&o, 2).unwrap()).unwrap();
        assert_eq!(
            risk,
            serde_json::json!({
                "scope": "opening_direct_damage_only",
                "incoming_hp": 193,
                "damage_bound": 24,
                "hp_floor": 169,
                "limiting_moves": ["SLAM", "STRENGTH"],
                "moves": [
                    {"name":"SLAM", "damage_bound":24},
                    {"name":"HARDEN", "damage_bound":0},
                    {"name":"STRENGTH", "damage_bound":24}
                ]
            })
        );
        let status = screen(&opening(42, &["CONFUSE_RAY"]), 2).unwrap();
        assert!(status.limiting_moves.is_empty());
        assert_eq!(status.hp_floor, 193);
    }

    #[test]
    fn five_hits_at_exact_remaining_hp_are_lethal() {
        let mut o = opening(111, &["FURY_ATTACK"]);
        assert_eq!(screen(&o, 2).unwrap().damage_bound, 30);
        let reserve = &mut o.party.as_mut().unwrap()[1];
        reserve.hp = 30;
        reserve.max_hp = 30;
        let message = screen(&o, 2).unwrap_err().to_string();
        assert!(message.contains("30 damage against 30 HP from FURY_ATTACK"));
        let reserve = &mut o.party.as_mut().unwrap()[1];
        reserve.hp = 31;
        reserve.max_hp = 31;
        assert_eq!(screen(&o, 2).unwrap().hp_floor, 1);
    }

    #[test]
    fn unknown_move_effects_and_trapping_moves_stop_the_switch() {
        for name in [
            "BIND",
            "MEAN_LOOK",
            "HORN_DRILL",
            "METRONOME",
            "POISON_STING",
        ] {
            assert!(
                screen(&opening(95, &["HARDEN", name]), 2).is_err(),
                "{name}"
            );
        }
        assert!(screen(&opening(42, &[]), 2).is_err());
        assert!(screen(&opening(42, &["BITE", "BITE"]), 2).is_err());
    }

    #[test]
    fn unreadable_move_slots_cannot_disappear_from_the_bound() {
        for (slot, id, pp) in [(1, 0, 1), (1, 255, 5), (2, 33, 35), (1, 33, 0)] {
            let mut o = opening(42, &["BITE"]);
            let enemy = &mut o.battle.as_mut().unwrap().opponent;
            enemy.moves.ids[slot] = id;
            enemy.moves.pp[slot] = pp;
            assert!(screen(&o, 2).is_err(), "{slot} {id} {pp}");
        }
    }

    #[test]
    fn no_switch_on_changed_members_or_incomplete_evidence() {
        let o = opening(42, &["BITE"]);
        for slot in [0, 1, 3, 255] {
            assert!(screen(&o, slot).is_err());
        }
        let mut bad = o.clone();
        bad.battle.as_mut().unwrap().opponent.moves.pp[0] -= 1;
        assert!(screen(&bad, 2).is_err());
        let mut bad = o.clone();
        bad.battle.as_mut().unwrap().modifiers.as_mut().unwrap()[1].curled = true;
        assert!(screen(&bad, 2).is_err());
        let mut bad = o.clone();
        bad.unknown
            .insert("battle.modifiers".into(), "changing".into());
        assert!(screen(&bad, 2).is_err());
        let mut bad = o.clone();
        bad.party.as_mut().unwrap()[1].stats.special_defense = None;
        assert!(screen(&bad, 2).is_err());
        let mut bad = o.clone();
        bad.battle.as_mut().unwrap().opponent.held_item = None;
        assert!(screen(&bad, 2).is_err());
        let mut bad = o.clone();
        bad.battle.as_mut().unwrap().opponent.shiny = Some(true);
        assert!(screen(&bad, 2).is_err());
        let mut bad = o.clone();
        bad.party.as_mut().unwrap()[1].hp -= 1;
        assert!(screen(&bad, 2).is_err());
        let mut bad = o.clone();
        let team = bad.party.as_mut().unwrap();
        team.push(team[1].clone());
        assert!(screen(&bad, 2).is_err());
        let mut bad = o;
        bad.menu = None;
        assert!(screen(&bad, 2).is_err());
    }
}
