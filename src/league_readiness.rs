//! Read-only advice for the Indigo Center before Crystal's League.
//! A type advantage does not establish that a switch or a hit is safe.
use crate::{
    Result,
    crystal_habitats::Training,
    game::{
        Game,
        crystal_care::{ITEM_FULL_HEAL, ITEM_FULL_RESTORE, ITEM_HYPER_POTION},
        effectiveness, level_experience,
        methods::species_name,
        move_data, move_score, species_types,
    },
    observation::{Observation, Pokemon, SCHEMA_VERSION, Scene, Travel},
    story::{StatusCondition, decode_gen2_status},
};
use serde::Serialize;
use serde_json::{Value, json};

// Crystal data/trainers/parties.asm. Group repeated Dragonite for PP demand.
// Will opens at level 40. Use that as a transparent backup screening rule.
const BACKUP_LEVEL: u8 = 40;
pub(crate) const FOES: [(&str, u8, u8); 9] = [
    ("Karen", 197, 1),
    ("Karen", 45, 1),
    ("Karen", 94, 1),
    ("Karen", 198, 1),
    ("Karen", 229, 1),
    ("Lance", 130, 1),
    ("Lance", 149, 3),
    ("Lance", 142, 1),
    ("Lance", 6, 1),
];

#[derive(Serialize)]
struct Attack {
    slot: usize,
    name: &'static str,
    pp: u8,
    #[serde(skip)]
    id: u8,
    // A hypothetical one attempt per opponent, with no PP spent earlier.
    preferred_for: u8,
}

fn attacks(mon: &Pokemon) -> Result<Vec<Attack>> {
    let mut out = vec![];
    for (i, id) in mon.moves.ids.into_iter().enumerate() {
        let pp = mon.moves.pp[i];
        if id == 0 && pp == 0 {
            continue;
        }
        let data = move_data(Game::Crystal, id).ok_or("Unknown Crystal move")?;
        // The live reader strips PP Up bits, leaving the current count.
        let max = data.pp + 3 * (data.pp / 5).min(7);
        if id == 0 || i != out.len() || mon.moves.ids[..i].contains(&id) || pp > max {
            return Err("Inconsistent Crystal moves or PP".into());
        }
        out.push(Attack {
            slot: i + 1,
            name: data.name,
            pp,
            id,
            preferred_for: 0,
        });
    }
    if out.is_empty() {
        return Err("Missing Crystal moves".into());
    }
    Ok(out)
}

#[derive(Serialize)]
struct Supplies {
    hyper_potion: u8,
    full_heal: u8,
    full_restore: u8,
}

pub(crate) fn unread(obs: &Observation, path: &str) -> bool {
    obs.unknown.keys().any(|key| {
        key == path
            || key
                .strip_prefix(path)
                .is_some_and(|tail| tail.starts_with(['.', '[']))
    })
}

fn supplies(obs: &Observation) -> Result<Option<Supplies>> {
    if obs.unknown.contains_key("pockets")
        || unread(obs, "pockets.items")
        || obs
            .pockets
            .as_ref()
            .and_then(|p| p.items.as_ref())
            .is_none()
    {
        return Ok(None);
    }
    let items = crate::league_shop::checked_items(obs)?;
    let count = |id| items.iter().find(|s| s.item == id).map_or(0, |s| s.count);
    Ok(Some(Supplies {
        hyper_potion: count(ITEM_HYPER_POTION),
        full_heal: count(ITEM_FULL_HEAL),
        full_restore: count(ITEM_FULL_RESTORE),
    }))
}

#[derive(Default)]
struct Coverage {
    pool: Vec<PartyMove>,
    prospects: Vec<Vec<PartyMove>>,
    backups: Vec<usize>,
    advantages: [bool; FOES.len()],
}

// A target group can contribute at most three uses per foe. Even the
// largest scenario only requests 33 uses across all eleven opponents.
#[derive(Clone, Copy)]
struct Alternative {
    score_loss: u32,
    group: usize,
    preferred: usize,
    alternative: usize,
}

// Route a missing use through its preferred move, target group and a
// compatible spare move. Each group has a single preferred move. Reverse
// edges let a later target reclaim an earlier choice of scarce spare PP.
fn allocate(short: [u8; 4], spare: [u8; 4], attempts: u8, options: &[Alternative]) -> Vec<u8> {
    const GROUP: usize = 4;
    const SPARE: usize = GROUP + FOES.len();
    const SOURCE: usize = SPARE + 4;
    const SINK: usize = SOURCE + 1;
    const N: usize = SINK + 1;
    let mut capacity = [[0u8; N]; N];
    let mut cost = [[0i64; N]; N];
    capacity[SOURCE][..4].copy_from_slice(&short);
    for (slot, pp) in spare.into_iter().enumerate() {
        capacity[SPARE + slot][SINK] = pp;
    }
    for option in options {
        let group = GROUP + option.group;
        let alt = SPARE + option.alternative;
        let limit = attempts * FOES[option.group].2;
        capacity[option.preferred][group] = limit;
        capacity[group][alt] = limit;
        cost[group][alt] = i64::from(option.score_loss);
        cost[alt][group] = -cost[group][alt];
    }

    assign(&mut capacity, &cost, SOURCE, SINK, short.iter().sum());
    options
        .iter()
        .map(|o| capacity[SPARE + o.alternative][GROUP + o.group])
        .collect()
}

fn assign<const N: usize>(
    capacity: &mut [[u8; N]; N],
    cost: &[[i64; N]; N],
    source: usize,
    sink: usize,
    limit: u8,
) {
    // Successive shortest paths maximize covered uses, then minimize
    // total score loss. Bellman-Ford handles negative reverse costs.
    // At most 33 units across 35 nodes, independent of observed PP.
    for _ in 0..limit {
        let mut dist = [i64::MAX; N];
        let mut prev = [0; N];
        dist[source] = 0;
        for _ in 1..N {
            let mut changed = false;
            for (from, row) in capacity.iter().enumerate() {
                if dist[from] == i64::MAX {
                    continue;
                }
                for (to, &remaining) in row.iter().enumerate() {
                    if remaining > 0 && dist[from] + cost[from][to] < dist[to] {
                        dist[to] = dist[from] + cost[from][to];
                        prev[to] = from;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        if dist[sink] == i64::MAX {
            break;
        }
        let mut to = sink;
        while to != source {
            let from = prev[to];
            capacity[from][to] -= 1;
            capacity[to][from] += 1;
            to = from;
        }
    }
}

#[derive(Clone)]
struct PartyMove {
    member: usize,
    slot: usize,
    name: &'static str,
    pp: u8,
    scores: [u32; FOES.len()],
}

#[derive(Serialize)]
struct TeamBudget {
    attempts_per_foe: u8,
    required: u8,
    uncovered: u8,
    targets: Vec<Value>,
}

// Each slot owns its PP even if another teammate knows the same move.
// Solve the full demand again at each depth, allowing earlier choices
// to be reassigned when a later target has only one possible counter.
fn party_budget(pool: &[PartyMove], attempts: u8) -> TeamBudget {
    const GROUP: usize = 6 * 4;
    const SOURCE: usize = GROUP + FOES.len();
    const SINK: usize = SOURCE + 1;
    const N: usize = SINK + 1;
    let mut capacity = [[0u8; N]; N];
    let mut cost = [[0i64; N]; N];
    let mut required = 0;
    for (i, (_, _, count)) in FOES.iter().enumerate() {
        let demand = attempts * count;
        required += demand;
        capacity[GROUP + i][SINK] = demand;
        for (j, m) in pool.iter().enumerate() {
            if m.scores[i] > 0 {
                capacity[SOURCE][j] = m.pp;
                capacity[j][GROUP + i] = demand;
                cost[j][GROUP + i] = -i64::from(m.scores[i]);
                cost[GROUP + i][j] = i64::from(m.scores[i]);
            }
        }
    }
    assign(&mut capacity, &cost, SOURCE, SINK, required);
    let mut missing = 0;
    let mut targets = vec![];
    for (i, (trainer, dex, _)) in FOES.into_iter().enumerate() {
        let row = &capacity[GROUP + i];
        let mut uses = vec![];
        for (j, m) in pool.iter().enumerate() {
            if row[j] > 0 {
                uses.push(
                    json!({"member":m.member,"move_slot":m.slot,"move":m.name,"uses":row[j]}),
                );
            }
        }
        missing += row[SINK];
        targets.push(json!({"trainer":trainer,"species":species_name(dex),"uncovered":row[SINK],"allocation":uses}));
    }
    TeamBudget {
        attempts_per_foe: attempts,
        required,
        uncovered: missing,
        targets,
    }
}

fn pp_scenarios(moves: &[Attack], mut options: Vec<Alternative>) -> [Value; 3] {
    options.sort_by_key(|option| option.score_loss);
    let foe_count: u8 = FOES.iter().map(|(_, _, count)| count).sum();
    let scored: u8 = moves.iter().map(|m| m.preferred_for).sum();
    [1u8, 2, 3].map(|attempts| {
        let mut short = [0u8; 4];
        let mut spare = [0u8; 4];
        let demand: Vec<_> = moves
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let needed = m.preferred_for * attempts;
                short[i] = needed.saturating_sub(m.pp);
                spare[i] = m.pp.saturating_sub(needed);
                json!({"slot":m.slot,"move":m.name,"needed":needed,"shortfall":short[i]})
            })
            .collect();
        let allocation = allocate(short, spare, attempts, &options);
        let mut substitutions = vec![];
        for (option, uses) in options.iter().zip(allocation) {
            let Alternative {
                group,
                preferred,
                alternative,
                ..
            } = *option;
            if uses == 0 {
                continue;
            }
            short[preferred] -= uses;
            let (trainer, dex, _) = FOES[group];
            substitutions.push(json!({
                "trainer":trainer,"species":species_name(dex),
                "preferred":moves[preferred].name,"alternative":moves[alternative].name,"uses":uses
            }));
        }
        json!({"attempts_per_foe":attempts,"unscored_foes":foe_count-scored,
            "moves":demand,"substitutions":substitutions,
            "uncovered_uses":short.iter().sum::<u8>()})
    })
}

// Keep the live early-room policy and the read-only forecast on the
// same score, exclusions and last-slot tie break.
fn candidate(m: &Attack, types: [u8; 2], target: [u8; 2]) -> Option<(u32, u32)> {
    let data = move_data(Game::Crystal, m.id)?;
    if m.pp == 0
        || data.power <= 1
        || matches!(data.effect, "EFFECT_STATIC_DAMAGE" | "EFFECT_FUTURE_SIGHT")
    {
        return None;
    }
    let score = move_score(Game::Crystal, m.id, types, target);
    (score > 0).then(|| (score, effectiveness(Game::Crystal, data.kind, target)))
}

pub(crate) fn preferred_uses(mon: &Pokemon) -> Option<[u8; 4]> {
    if mon.egg
        || mon.status != 0
        || mon.hp == 0
        || mon.hp > mon.max_hp
        || !(1..=100).contains(&mon.level)
    {
        return None;
    }
    let types = species_types(Game::Crystal, mon.species_index)?;
    let moves = attacks(mon).ok()?;
    let mut counts = [0; 4];
    for (_, dex, count) in FOES {
        let target = species_types(Game::Crystal, dex)?;
        if let Some((_, slot)) = moves
            .iter()
            .enumerate()
            .filter_map(|(slot, m)| candidate(m, types, target).map(|(score, _)| (score, slot)))
            .max()
        {
            counts[slot] += count;
        }
    }
    Some(counts)
}

fn member(slot: usize, mon: &Pokemon, coverage: &mut Coverage) -> Result<Value> {
    if mon.egg {
        return Ok(json!({"slot":slot,"egg":true}));
    }
    let types = species_types(Game::Crystal, mon.species_index).ok_or("Unknown Crystal species")?;
    if !(1..=100).contains(&mon.level)
        || mon.max_hp == 0
        || mon.hp > mon.max_hp
        || matches!(decode_gen2_status(mon.status), StatusCondition::Other(_))
    {
        return Err("Unreadable party health or level".into());
    }
    let mut moves = attacks(mon)?;
    let mut matchups = vec![];
    let mut options = vec![];
    let healthy = mon.hp == mon.max_hp && mon.status == 0;
    let screened = healthy && mon.level >= BACKUP_LEVEL;
    let mut pool: Vec<_> = moves
        .iter()
        .map(|m| PartyMove {
            member: slot,
            slot: m.slot,
            name: m.name,
            pp: m.pp,
            scores: [0; FOES.len()],
        })
        .collect();

    for ((trainer, dex, count), advantage) in FOES.into_iter().zip(&mut coverage.advantages) {
        let target = species_types(Game::Crystal, dex).ok_or("Unknown League target")?;
        let candidates: Vec<_> = moves
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                let (score, factor) = candidate(m, types, target)?;
                if factor > 10 {
                    *advantage |= screened;
                    pool[i].scores[matchups.len()] = score;
                }
                Some((score, factor, i))
            })
            .collect();
        let best = candidates
            .iter()
            .copied()
            .max_by_key(|(score, _, _)| *score);
        let choice = best.map(|(top_score, factor, preferred)| {
            for (score, _, alternative) in candidates {
                if alternative != preferred {
                    options.push(Alternative {
                        score_loss: top_score - score,
                        group: matchups.len(),
                        preferred,
                        alternative,
                    });
                }
            }
            let m = &mut moves[preferred];
            m.preferred_for += count;
            json!({"move":m.name, "pp":m.pp, "effectiveness_tenths":factor})
        });
        matchups.push(
            json!({"trainer":trainer, "species":species_name(dex),"count":count, "choice":choice}),
        );
    }
    if screened {
        coverage.pool.extend(pool);
    } else if slot > 1 && healthy {
        coverage.prospects.push(pool);
    }
    let pressure: Vec<_> = moves
        .iter()
        .filter(|m| m.preferred_for > 0 && m.pp <= m.preferred_for)
        .map(|m| m.name)
        .collect();
    let backup = slot > 1 && screened && moves.iter().any(|m| m.preferred_for > 0);
    if backup {
        coverage.backups.push(slot);
    }
    Ok(json!({
        "slot":slot, "species":species_name(mon.species_index), "level":mon.level,
        "hp":mon.hp, "max_hp":mon.max_hp, "status":mon.status, "healthy":healthy,
        "backup_candidate":backup, "moves":moves, "pp_pressure":pressure, "matchups":matchups,
        "pp_scenarios":pp_scenarios(&moves,options)
    }))
}

/// Assess the current party at Indigo, without starting a campaign or shopping.
pub fn assess(obs: &Observation) -> Result<Value> {
    Ok(assess_party(obs)?.0)
}

fn assess_party(obs: &Observation) -> Result<(Value, Vec<&'static str>)> {
    if obs.game_id != Game::Crystal.id()
        || obs.schema_version != SCHEMA_VERSION
        || obs.scene != Scene::Overworld
        || obs.travel != Some(Travel::OnFoot)
        || obs.menu.is_some()
        || obs.battle.is_some()
        || obs.unknown.contains_key("story_facts")
        || [
            "battle",
            "scene",
            "menu",
            "location",
            "party",
            "travel",
            "story_facts.johto_badges",
            "story_facts.indigo_fly_unlocked",
            "johto_badges",
            "indigo_fly_unlocked",
        ]
        .iter()
        .any(|k| unread(obs, k))
        || !obs.location.as_ref().is_some_and(|l| {
            l.map_group == Some(16)
                && l.map_id == 2
                && l.map
                    .as_deref()
                    .is_none_or(|s| s == "INDIGO_PLATEAU_POKECENTER_1F")
        })
        || !obs
            .story_facts
            .as_ref()
            .is_some_and(|s| s.johto_badges == Some(255) && s.indigo_fly_unlocked == Some(true))
    {
        return Err("Expected a stable Crystal Indigo Center with eight Johto badges".into());
    }
    let party = obs
        .party
        .as_deref()
        .filter(|p| (1..=6).contains(&p.len()) && p.iter().any(|m| !m.egg))
        .ok_or("Unreadable Crystal party")?;
    let mut coverage = Coverage::default();
    let members = party
        .iter()
        .enumerate()
        .map(|(i, m)| member(i + 1, m, &mut coverage))
        .collect::<Result<Vec<_>>>()?;
    let gaps: Vec<_> = FOES
        .into_iter()
        .zip(coverage.advantages)
        .filter(|(_, covered)| !covered)
        .map(|((_, dex, _), _)| species_name(dex))
        .collect();
    let budgets = [1, 2, 3].map(|n| party_budget(&coverage.pool, n));
    let mut comparisons = vec![];
    for reserve in coverage.prospects {
        // attacks() rejects empty moves. Each reserve is added alone.
        let slot = reserve[0].member;
        let mut pool = coverage.pool.clone();
        pool.extend(reserve);
        let gains = budgets.each_ref().map(|before| {
            let after = party_budget(&pool, before.attempts_per_foe);
            before.uncovered - after.uncovered
        });
        comparisons.push(
            json!({"slot":slot, "levels_needed": BACKUP_LEVEL-party[slot-1].level,
            "additional_covered_attempts":gains}),
        );
    }
    let stock = supplies(obs)?;
    let mut cautions = vec![];
    if party[0].egg || party[0].hp == 0 {
        cautions.push("Check the lead slot before planning a fight.");
    }
    if !crate::rod::fully_healed(obs) {
        cautions.push("Recover HP and status at the Center.");
    }
    if coverage.backups.is_empty() {
        cautions.push("No healthy backup at Will's opening level with a scored attack. Consider training a second attacker.");
    }
    match &stock {
        None => cautions.push("Recheck the Items pocket. Medicine counts are unknown."),
        Some(s) if s.hyper_potion < 10 || s.full_heal < 5 => cautions.push("Below the League shopping targets of 10 Hyper Potions and 5 Full Heals. Check funds and bag space."),
        Some(_) => {}
    }
    Ok((
        json!({
            "result":"league_readiness","party":members,"backup_slots":coverage.backups,"backup_level":BACKUP_LEVEL,
            "no_super_effective_attack_at_level_floor":gaps,
            "team_super_effective_pp":budgets,
            "reserve_pp_comparison":comparisons,
            "team_pp_scope":"Healthy level 40+ members only. Maximize super-effective attempts across Karen and Lance, then total move score. Each scenario starts with current PP. Neutral attacks, prior battles, switching costs, damage and survival are outside this estimate. Compare each healthy lower-level reserve alone at level 40 with unchanged species, moves and PP for one, two and three attempts per foe. No switch or training authorized.",
            "supplies":stock,"cautions":cautions,
            "pp_assumptions":"Each scenario independently budgets one member against Karen and Lance, counting repeated foes and skipping targets with no scored move. Each attempt costs one PP. Shortfalls precede substitutions. Reserve preferred PP first, then maximize covered uses with spare PP and minimize total score loss on ties. No earlier battles, PP recovery, hit or victory assumptions.",
            "scope":"Karen and Lance only. Gaps and backup slots consider healthy members from level 40 with PP. Per-member choices compare power, accuracy and typing, even for injured members. 10 is neutral. Fixed, variable-power and delayed hits are excluded. PP pressure means at most one use per preferred foe before earlier battles, misses or extra turns. No damage, survival, switch safety or win prediction."
        }),
        gaps,
    ))
}

fn covers(mon: &Pokemon, types: [u8; 2], foe: [u8; 2]) -> bool {
    mon.moves.ids.into_iter().zip(mon.moves.pp).any(|(id, pp)| {
        pp > 0
            && move_data(Game::Crystal, id).is_some_and(|m| {
                m.power > 1
                    && !matches!(
                        m.effect,
                        "EFFECT_STATIC_DAMAGE"
                            | "EFFECT_FUTURE_SIGHT"
                            | "EFFECT_SELFDESTRUCT"
                            | "EFFECT_OHKO"
                    )
                    && effectiveness(Game::Crystal, m.kind, foe) > 10
                    && move_score(Game::Crystal, id, types, foe) > 0
            })
    })
}

#[derive(Serialize)]
struct Upgrade {
    machine: String,
    #[serde(rename = "move")]
    attack: &'static str,
    consumable: bool,
    additional_targets: Vec<&'static str>,
}

#[derive(Serialize)]
struct TrainingXp {
    current: u32,
    to_next_level: Option<u32>,
    to_screen: u32,
}

fn training_xp(m: &Pokemon, data: &Training) -> Option<TrainingXp> {
    let current = m.experience?;
    let floor = level_experience(data.growth, m.level)?;
    let to_next_level = match m.level {
        1..=99 if current >= floor => {
            let next = level_experience(data.growth, m.level + 1)?;
            Some(next.checked_sub(current).filter(|n| *n > 0)?)
        }
        100 if current == floor => None,
        _ => return None,
    };
    Some(TrainingXp {
        current,
        to_next_level,
        to_screen: level_experience(data.growth, BACKUP_LEVEL)?.saturating_sub(current),
    })
}

fn training_checks(m: &Pokemon, data: &Training) -> Option<Value> {
    let evolution = data
        .evolution
        .map(|level| level.max(m.level.saturating_add(1)))
        .filter(|level| *level <= BACKUP_LEVEL);
    let mut moves = Vec::new();
    let mut review = evolution;
    let mut free = m.moves.ids.iter().filter(|&&id| id == 0).count();
    let mut last_slot = None;
    let mut seen = Vec::new();
    for &(level, id) in &data.moves {
        if level > m.level && level <= BACKUP_LEVEL && !m.moves.ids.contains(&id) {
            let name = move_data(Game::Crystal, id)?.name;
            review = Some(review.unwrap_or(level).min(level));
            if free > 0 && !seen.contains(&id) {
                seen.push(id);
                free -= 1;
                if free == 0 {
                    last_slot = Some(level);
                }
            }
            moves.push(json!({"level":level,"move":name}));
        }
    }
    // An XP award can cross several levels. Never treat the next threshold
    // as a battle budget without bounding that award first.
    let until_review = review.and_then(|level| {
        let current = training_xp(m, data)?.current;
        level_experience(data.growth, level)?.checked_sub(current)
    });
    Some(json!({
        "evolution_check_level":evolution,
        "level_up_moves":moves,
        "first_review_level":review,
        "xp_to_first_review":until_review,
        "last_free_slot_fills_at":last_slot.filter(|level|evolution.is_none_or(|e|*level<=e)),
    }))
}

#[derive(Serialize)]
struct Reserve {
    slot: usize,
    species: &'static str,
    level: u8,
    levels_to_screen: u8,
    training_xp: Option<TrainingXp>,
    training_checks: Option<Value>,
    training_alone: Vec<&'static str>,
    best_machine: Option<Upgrade>,
    total_new_species: usize,
    remaining_gaps: Vec<&'static str>,
}

impl Reserve {
    fn consider(
        &mut self,
        machine: &str,
        attack: &'static str,
        consumable: bool,
        targets: &[&'static str],
    ) {
        let additional_targets: Vec<_> = targets
            .iter()
            .copied()
            .filter(|name| self.remaining_gaps.contains(name))
            .collect();
        if additional_targets.is_empty()
            || self.best_machine.as_ref().is_some_and(|old| {
                (
                    std::cmp::Reverse(old.additional_targets.len()),
                    old.consumable,
                    old.machine.as_str(),
                ) <= (
                    std::cmp::Reverse(additional_targets.len()),
                    consumable,
                    machine,
                )
            })
        {
            return;
        }
        self.best_machine = Some(Upgrade {
            machine: machine.to_owned(),
            attack,
            consumable,
            additional_targets,
        });
    }
}

/// Compare independent alternatives against the same healthy team's gaps.
/// Preserve current moves and PP throughout the hypothetical level change.
pub(crate) fn with_reserves(
    obs: &Observation,
    h: &crate::crystal_habitats::Habitats,
) -> Result<Value> {
    let (mut report, gaps) = assess_party(obs)?;
    let party = obs.party.as_deref().ok_or("Unread party")?;
    let mut ranked = vec![];
    for (i, m) in party.iter().enumerate().skip(1) {
        if m.egg || m.hp != m.max_hp || m.status != 0 {
            continue;
        }
        let types = species_types(Game::Crystal, m.species_index).ok_or("Unknown reserve")?;
        let mut training_alone = Vec::new();
        let mut remaining_gaps = Vec::new();
        for (_, dex, _) in FOES {
            let name = species_name(dex);
            if gaps.contains(&name) {
                let foe = species_types(Game::Crystal, dex).ok_or("Unknown target")?;
                if covers(m, types, foe) {
                    training_alone.push(name);
                } else {
                    remaining_gaps.push(name);
                }
            }
        }
        let data = h.training(m.species_index);
        ranked.push(Reserve {
            slot: i + 1,
            species: species_name(m.species_index),
            level: m.level,
            levels_to_screen: BACKUP_LEVEL.saturating_sub(m.level),
            training_xp: data.and_then(|d| training_xp(m, d)),
            training_checks: data.and_then(|d| training_checks(m, d)),
            training_alone,
            best_machine: None,
            total_new_species: 0,
            remaining_gaps,
        });
    }
    let options = machine_options(obs, h, &mut ranked)?;
    for r in &mut ranked {
        if let Some(upgrade) = &r.best_machine {
            r.remaining_gaps
                .retain(|name| !upgrade.additional_targets.contains(name));
        }
        r.total_new_species = gaps.len() - r.remaining_gaps.len();
    }
    ranked.retain(|r| r.total_new_species > 0);
    ranked.sort_by_key(|r| {
        (
            std::cmp::Reverse(r.total_new_species),
            r.levels_to_screen,
            r.best_machine.as_ref().map(|m| m.consumable),
            r.slot,
        )
    });
    report["reserve_training"] = json!({
        "machine_stock_known": !options.is_null(),
        "training_scope": "XP uses the current species and observed total. Unknown or inconsistent totals give null. Check level-up moves that could fill a free slot and the earliest possible level-based, stat or friendship evolution through level 40. A machine option assumes the slot is still free. Last-slot estimates assume the current species and all moves accepted. Check before an XP award reaches the first review level. Recheck after each change.",
        "ranked": ranked,
        "scope": "Healthy reserves adding coverage at the level floor, each considered separately. Keep current species, moves and PP, then compare one owned machine in a free slot. Rank by distinct gaps filled, fewer levels, no machine before HM before TM, then party slot. Recheck after training or evolution. No teaching, spending, survival or win prediction."
    });
    report["owned_machine_options"] = options;
    Ok(report)
}

#[cfg(test)]
fn machines(o: &Observation, h: &crate::crystal_habitats::Habitats) -> Result<Value> {
    machine_options(o, h, &mut [])
}

/// List alternatives, not assignments. Two members can compete for the
/// same consumable TM. Never assume a move may be overwritten.
fn machine_options(
    o: &Observation,
    h: &crate::crystal_habitats::Habitats,
    reserves: &mut [Reserve],
) -> Result<Value> {
    let Some(held) = o
        .pockets
        .as_ref()
        .and_then(|p| p.tm_hms.as_deref())
        .filter(|_| !o.unknown.contains_key("pockets") && !unread(o, "pockets.tm_hms"))
    else {
        return Ok(Value::Null);
    };
    let party = o.party.as_ref().ok_or("Unread party")?;
    let mut choices = Vec::new();
    let mut seen = [false; 57];
    for stack in held {
        let id = stack.item;
        if !(1..=57).contains(&id)
            || !(1..=if id <= 50 { 99 } else { 1 }).contains(&stack.count)
            || std::mem::replace(&mut seen[usize::from(id - 1)], true)
        {
            return Err("Invalid Crystal machine pocket".into());
        }
        let mid = h.machine_move(id).ok_or("Unknown machine slot")?;
        let data = move_data(Game::Crystal, mid).ok_or("Unknown machine move")?;
        if data.power <= 1
            || matches!(
                data.effect,
                "EFFECT_STATIC_DAMAGE"
                    | "EFFECT_FUTURE_SIGHT"
                    | "EFFECT_SELFDESTRUCT"
                    | "EFFECT_OHKO"
            )
        {
            continue;
        }
        let machine = if id <= 50 {
            format!("TM{id:02}")
        } else {
            format!("HM{:02}", id - 50)
        };
        let mut users = Vec::new();
        for (i, m) in party.iter().enumerate() {
            if m.egg
                || m.moves.ids.contains(&mid)
                || h.can_learn(m.species_index, mid) != Some(true)
            {
                continue;
            }
            let types = species_types(Game::Crystal, m.species_index).ok_or("Unknown learner")?;
            let mut targets = Vec::new();
            let mut added = Vec::new();
            for (_, dex, _) in FOES {
                let foe = species_types(Game::Crystal, dex).ok_or("Unknown target")?;
                if effectiveness(Game::Crystal, data.kind, foe) > 10
                    && move_score(Game::Crystal, mid, types, foe) > 0
                {
                    targets.push(species_name(dex));
                    if !covers(m, types, foe) {
                        added.push(species_name(dex));
                    }
                }
            }
            if !targets.is_empty() {
                let free = m.moves.ids.iter().filter(|&&id| id == 0).count();
                if free > 0
                    && let Some(r) = reserves.iter_mut().find(|r| r.slot == i + 1)
                {
                    r.consider(&machine, data.name, id <= 50, &added);
                }
                users.push(json!({
                    "slot":i+1,"species":species_name(m.species_index),
                    "levels_to_screen":BACKUP_LEVEL.saturating_sub(m.level),
                    "free_move_slots":free,
                    "targets":targets, "new_targets_for_member":added
                }));
            }
        }
        if !users.is_empty() {
            choices.push(json!({
                "machine":machine,"move":data.name,"consumable":id<=50,"count":stack.count,
                "competing_learners":id<=50 && users.len()>usize::from(stack.count),
                "alternatives":users
            }));
        }
    }
    Ok(Value::Array(choices))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        observation::{ItemCount, Moves},
        story::{Pockets, StoryFacts},
        testkit::{mon, overworld},
    };

    fn center() -> Observation {
        let mut lead = mon(154, [0; 2], 20);
        lead.level = 58;
        lead.moves = Moves {
            ids: [33, 15, 75, 29],
            pp: [30, 16, 6, 0],
        };
        let mut backup = mon(131, [0; 2], 20);
        backup.level = 40;
        backup.moves = Moves {
            ids: [57, 58, 85, 0],
            pp: [15, 3, 15, 0],
        };
        let mut obs = overworld(vec![lead, backup], 0);
        obs.game_id = Game::Crystal.id().into();
        obs.travel = Some(Travel::OnFoot);
        let loc = obs.location.as_mut().unwrap();
        loc.map_group = Some(16);
        loc.map_id = 2;
        loc.map = Some("INDIGO_PLATEAU_POKECENTER_1F".into());
        obs.story_facts = Some(StoryFacts {
            johto_badges: Some(255),
            indigo_fly_unlocked: Some(true),
            ..Default::default()
        });
        obs.pockets = Some(Pockets {
            items: Some(vec![ItemCount {
                item: ITEM_FULL_HEAL,
                count: 1,
            }]),
            ..Default::default()
        });
        obs
    }

    #[test]
    fn party_pool_reassigns_scarce_pp_and_counts_each_slot_once() {
        let make = |member, a, b| PartyMove {
            member,
            slot: 1,
            name: "Test",
            pp: 1,
            scores: [a, b, 0, 0, 0, 0, 0, 0, 0],
        };
        let pool = [make(1, 100, 1), make(2, 10, 0), make(3, 20, 0)];
        let plan = party_budget(&pool, 1);
        assert_eq!(plan.uncovered, 9);
        assert_eq!(plan.targets[0]["allocation"][0]["member"], 3);
        assert_eq!(plan.targets[1]["allocation"][0]["member"], 1);
        assert_eq!(party_budget(&pool, 3).uncovered, 30);
        assert_eq!(
            party_budget(&pool[..2], 1).targets[0]["allocation"][0]["member"],
            2
        );
    }

    #[test]
    fn team_budget_shares_ice_beam_across_three_dragonite_and_other_targets() {
        let mut obs = center();
        let party = obs.party.as_mut().unwrap();
        party[0].level = 39;
        party[1].moves.pp = [0, 3, 0, 0];
        let report = assess(&obs).unwrap();
        for (i, plan) in report["team_super_effective_pp"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            assert_eq!(plan["uncovered"], 11 * (i + 1) - 3);
            assert_eq!(plan["targets"][6]["allocation"][0]["uses"], 3);
            assert_eq!(plan["targets"][6]["uncovered"], 3 * i);
        }
        obs.party.as_mut().unwrap()[1].hp -= 1;
        assert_eq!(
            assess(&obs).unwrap()["team_super_effective_pp"][2]["uncovered"],
            33
        );
    }

    #[test]
    fn reserve_comparisons_keep_the_baseline_and_other_reserves_fixed() {
        let mut obs = center();
        let party = obs.party.as_mut().unwrap();
        party[0].level = 39;
        party[1].level = 38;
        party[1].moves.pp = [0, 3, 0, 0];
        party.push(party[1].clone());
        party.push(party[1].clone());
        party[3].hp -= 1;
        let report = assess(&obs).unwrap();
        assert_eq!(report["team_super_effective_pp"][0]["uncovered"], 11);
        assert_eq!(
            report["reserve_pp_comparison"],
            json!([
               {"slot":2,"levels_needed":2,"additional_covered_attempts":[3,3,3]},
               {"slot":3,"levels_needed":2,"additional_covered_attempts":[3,3,3]}
            ])
        );
    }

    #[test]
    fn nested_unknowns_block_only_dependent_advice() {
        for key in [
            "party[1].moves.pp",
            "party.0.hp",
            "scene",
            "menu.cursor_line",
            "location.map_id",
            "story_facts.johto_badges",
            "story_facts.indigo_fly_unlocked",
        ] {
            let mut obs = center();
            obs.unknown.insert(key.into(), "unread".into());
            assert!(assess(&obs).is_err(), "{key}");
        }
        let h = crate::crystal_habitats::Habitats::synthetic(vec![], &[131]);
        for (key, items_known) in [
            ("pockets.items[0].count", false),
            ("pockets.tm_hms.0.count", true),
        ] {
            let mut obs = center();
            obs.pockets.as_mut().unwrap().tm_hms = Some(vec![ItemCount { item: 53, count: 1 }]);
            obs.unknown.insert(key.into(), "unread".into());
            let report = with_reserves(&obs, &h).unwrap();
            assert_eq!(!report["supplies"].is_null(), items_known);
            assert_eq!(
                report["reserve_training"]["machine_stock_known"],
                !items_known
            );
            assert_eq!(report["owned_machine_options"].is_null(), items_known);
        }
    }

    #[test]
    fn preferred_budget_matches_member_report_and_requires_valid_slots() {
        let obs = center();
        let report = assess(&obs).unwrap();
        for (index, mon) in obs.party.as_ref().unwrap().iter().enumerate() {
            let mut expected = [0; 4];
            for m in report["party"][index]["moves"].as_array().unwrap() {
                expected[m["slot"].as_u64().unwrap() as usize - 1] =
                    m["preferred_for"].as_u64().unwrap() as u8;
            }
            assert_eq!(preferred_uses(mon), Some(expected));
            assert_eq!(expected.iter().sum::<u8>(), 11);
        }
        let mut mon = obs.party.unwrap().remove(1);
        for (ids, pp) in [
            ([57, 0, 58, 0], [1, 0, 1, 0]),
            ([57, 57, 0, 0], [1, 1, 0, 0]),
            ([57, 0, 0, 0], [1, 1, 0, 0]),
            ([57, 0, 0, 0], [25, 0, 0, 0]),
        ] {
            mon.moves = Moves { ids, pp };
            assert!(preferred_uses(&mon).is_none());
        }
        mon.moves.pp[0] = 1;
        mon.status = 8;
        assert!(preferred_uses(&mon).is_none());
        mon.status = 0;
        mon.hp = 0;
        assert!(preferred_uses(&mon).is_none());
    }

    fn exchange(
        group: usize,
        preferred: usize,
        alternative: usize,
        score_loss: u32,
    ) -> Alternative {
        Alternative {
            group,
            preferred,
            alternative,
            score_loss,
        }
    }

    #[test]
    fn reallocates_scarce_pp_to_foe_without_a_second_alternative() {
        // Spending the cheapest point on Umbreon strands Gengar, which
        // cannot use the second substitute. Reassign it to cover both.
        let options = [
            exchange(0, 0, 1, 1),
            exchange(0, 0, 2, 2),
            exchange(2, 0, 1, 3),
        ];
        assert_eq!(allocate([2, 0, 0, 0], [0, 1, 1, 0], 1, &options), [0, 1, 1]);
    }

    #[test]
    fn pp_allocation_matches_exhaustive_search_on_small_budgets() {
        use std::cmp::Reverse;

        // Enumerate all feasible counts for each exchange independently
        // of the graph algorithm, including the choice to leave PP unused.
        fn oracle(
            options: &[Alternative],
            short: [u8; 4],
            spare: [u8; 4],
            left: [u8; FOES.len()],
        ) -> (u8, Reverse<u64>) {
            let Some((o, tail)) = options.split_first() else {
                return (0, Reverse(0));
            };
            let limit = short[o.preferred]
                .min(spare[o.alternative])
                .min(left[o.group]);
            (0..=limit)
                .map(|n| {
                    let (mut short, mut spare, mut left) = (short, spare, left);
                    short[o.preferred] -= n;
                    spare[o.alternative] -= n;
                    left[o.group] -= n;
                    let (covered, Reverse(loss)) = oracle(tail, short, spare, left);
                    (
                        covered + n,
                        Reverse(loss + u64::from(n) * u64::from(o.score_loss)),
                    )
                })
                .max()
                .unwrap()
        }

        let edges = [
            exchange(0, 0, 2, 1),
            exchange(0, 0, 3, 2),
            exchange(2, 0, 2, 3),
            exchange(2, 0, 3, 11),
            exchange(6, 1, 2, 0),
            exchange(6, 1, 3, 2),
        ];
        for mask in 0..1 << edges.len() {
            let options: Vec<_> = edges
                .iter()
                .enumerate()
                .filter_map(|(i, &o)| (mask & (1 << i) != 0).then_some(o))
                .collect();
            for attempts in [1, 2, 3] {
                let mut left = FOES.map(|(_, _, n)| n * attempts);
                let mut short = [2 * attempts, 3, 0, 0];
                let mut spare = [0, 0, 2, 3];
                let expected = oracle(&options, short, spare, left);
                let allocation = allocate(short, spare, attempts, &options);
                let (mut covered, mut loss) = (0, 0);
                for (o, n) in options.iter().zip(allocation) {
                    short[o.preferred] = short[o.preferred].checked_sub(n).unwrap();
                    spare[o.alternative] = spare[o.alternative].checked_sub(n).unwrap();
                    left[o.group] = left[o.group].checked_sub(n).unwrap();
                    covered += n;
                    loss += u64::from(n) * u64::from(o.score_loss);
                }
                assert_eq!(
                    (covered, Reverse(loss)),
                    expected,
                    "mask {mask} attempts {attempts}"
                );
            }
        }
    }

    #[test]
    fn training_cost_uses_current_total_and_rejects_inconsistent_levels() {
        let data = Training {
            growth: 3,
            evolution: Some(25),
            moves: vec![],
        };
        let mut m = mon(60, [0; 2], 20);
        m.level = 10;
        for xp in [None, Some(559), Some(742), Some(u32::MAX)] {
            m.experience = xp;
            assert!(training_xp(&m, &data).is_none());
        }
        m.experience = Some(600);
        let xp = training_xp(&m, &data).unwrap();
        assert_eq!(xp.to_screen, 56_060);
        assert_eq!(xp.to_next_level, Some(142));
        m.level = 40;
        m.experience = Some(56_660);
        assert_eq!(training_xp(&m, &data).unwrap().to_screen, 0);
        m.level = 100;
        m.experience = Some(1_059_860);
        assert_eq!(training_xp(&m, &data).unwrap().to_next_level, None);
        assert!(training_xp(&m, &Training { growth: 99, ..data }).is_none());
    }

    #[test]
    fn free_slot_can_vanish_before_the_planned_teaching() {
        let mut data = Training {
            growth: 3,
            evolution: Some(25),
            moves: vec![(13, 55), (19, 3)],
        };
        let mut m = mon(60, [0; 2], 28);
        m.level = 10;
        m.moves.ids = [145, 95, 127, 0];
        let unknown = training_checks(&m, &data).unwrap();
        assert!(unknown["xp_to_first_review"].is_null());
        m.experience = Some(560);
        let report = training_checks(&m, &data).unwrap();
        assert_eq!(report["first_review_level"], 13);
        assert_eq!(report["last_free_slot_fills_at"], 13);
        assert_eq!(report["xp_to_first_review"], 701);
        m.moves.ids = [55, 95, 127, 0];
        data.evolution = Some(12);
        let report = training_checks(&m, &data).unwrap();
        assert_eq!(report["first_review_level"], 12);
        assert!(report["last_free_slot_fills_at"].is_null());
    }

    #[test]
    fn checks_end_at_screen_and_include_previously_deferred_evolutions() {
        let data = Training {
            growth: 3,
            evolution: Some(25),
            moves: vec![(25, 55), (26, 33), (40, 55), (41, 58)],
        };
        let mut m = mon(60, [0; 2], 20);
        m.level = 25;
        let checks = training_checks(&m, &data).unwrap();
        assert_eq!(checks["evolution_check_level"], 26);
        assert_eq!(
            checks["level_up_moves"],
            json!([{"level":40,"move":"WATER_GUN"}])
        );
        m.level = 40;
        let checks = training_checks(&m, &data).unwrap();
        assert!(checks["evolution_check_level"].is_null());
        assert_eq!(checks["level_up_moves"], json!([]));
    }

    #[test]
    fn reserve_plan_counts_distinct_team_gaps_and_does_not_spend_a_machine() {
        let h = crate::crystal_habitats::Habitats::synthetic(vec![], &[131]);
        let mut o = center();
        o.pockets.as_mut().unwrap().tm_hms = Some(vec![ItemCount { item: 53, count: 1 }]);
        let lapras = &mut o.party.as_mut().unwrap()[1];
        lapras.level = 39;
        lapras.moves = Moves {
            ids: [58, 0, 0, 0],
            pp: [5, 0, 0, 0],
        };
        let before = o.clone();
        let report = with_reserves(&o, &h).unwrap();
        let r = &report["reserve_training"]["ranked"][0];
        assert_eq!(r["levels_to_screen"], 1);
        assert_eq!(
            r["training_alone"],
            json!(["Vileplume", "Murkrow", "Dragonite", "Aerodactyl"])
        );
        assert_eq!(r["best_machine"]["machine"], "HM03");
        assert_eq!(
            r["best_machine"]["additional_targets"],
            json!(["Houndoom", "Charizard"])
        );
        assert_eq!(r["total_new_species"], 6);
        assert_eq!(
            r["remaining_gaps"],
            json!(["Umbreon", "Gengar", "Gyarados"])
        );
        assert_eq!(o, before);

        o.unknown.insert("pockets.tm_hms".into(), "unread".into());
        let report = with_reserves(&o, &h).unwrap();
        assert_eq!(report["reserve_training"]["machine_stock_known"], false);
        assert_eq!(
            report["reserve_training"]["ranked"][0]["total_new_species"],
            4
        );
        o.party.as_mut().unwrap()[1].moves.pp = [0; 4];
        assert_eq!(
            with_reserves(&o, &h).unwrap()["reserve_training"]["ranked"],
            json!([])
        );
    }

    #[test]
    fn compares_one_machine_at_a_time_and_preserves_consumables_on_ties() {
        let mut r = Reserve {
            slot: 2,
            species: "Lapras",
            level: 40,
            levels_to_screen: 0,
            training_xp: None,
            training_checks: None,
            training_alone: vec![],
            best_machine: None,
            total_new_species: 0,
            remaining_gaps: vec!["Houndoom", "Gyarados", "Dragonite"],
        };
        r.consider("TM25", "THUNDER", true, &["Gyarados", "Charizard"]);
        r.consider("HM03", "SURF", false, &["Houndoom", "Charizard"]);
        r.consider("TM16", "ICY_WIND", true, &["Dragonite"]);
        let choice = r.best_machine.unwrap();
        assert_eq!(choice.machine, "HM03");
        assert_eq!(choice.additional_targets, ["Houndoom"]);
    }

    #[test]
    fn reserve_rank_prefers_more_gaps_then_fewer_levels_then_no_machine() {
        let h = crate::crystal_habitats::Habitats::synthetic(vec![], &[98]);
        let mut o = center();
        o.pockets.as_mut().unwrap().tm_hms = Some(vec![ItemCount { item: 53, count: 1 }]);
        let party = o.party.as_mut().unwrap();
        party[1].level = 5;
        for (level, id) in [(39, 33), (38, 127), (39, 127), (39, 127)] {
            let mut user = mon(98, [0; 2], 20);
            user.level = level;
            user.moves = Moves {
                ids: [id, 0, 0, 0],
                pp: [1, 0, 0, 0],
            };
            party.push(user);
        }
        let report = with_reserves(&o, &h).unwrap();
        let slots: Vec<_> = report["reserve_training"]["ranked"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["slot"].as_u64().unwrap())
            .collect();
        assert_eq!(slots, [2, 5, 6, 3, 4]);
        assert!(report["reserve_training"]["ranked"][1]["best_machine"].is_null());
        let party = o.party.as_mut().unwrap();
        party[1].hp -= 1;
        party[2].moves = Moves {
            ids: [33, 15, 29, 70],
            pp: [5; 4],
        };
        party[3].status = 8;
        party[4].egg = true;
        party[5].hp = 0;
        assert_eq!(
            with_reserves(&o, &h).unwrap()["reserve_training"]["ranked"],
            json!([])
        );
    }

    #[test]
    fn surf_overlaps_waterfall_even_with_an_open_slot() {
        let h = crate::crystal_habitats::Habitats::synthetic(vec![], &[60]);
        let mut o = center();
        o.pockets.as_mut().unwrap().tm_hms = Some(vec![ItemCount { item: 53, count: 1 }]);
        let mut user = mon(60, [0; 2], 20);
        user.moves = Moves {
            ids: [145, 95, 127, 0],
            pp: [30, 20, 15, 0],
        };
        o.party.as_mut().unwrap().push(user);
        let choices = machines(&o, &h).unwrap();
        let learner = &choices[0]["alternatives"][0];
        assert_eq!(learner["free_move_slots"], 1);
        assert_eq!(learner["targets"].as_array().unwrap().len(), 3);
        assert_eq!(learner["new_targets_for_member"], json!([]));
    }

    #[test]
    fn machines_distinguish_unread_stock_compatibility_and_known_moves() {
        let h = crate::crystal_habitats::Habitats::synthetic(vec![], &[98, 131]);
        let mut o = center();
        assert!(machines(&o, &h).unwrap().is_null());
        o.pockets.as_mut().unwrap().tm_hms = Some(vec![ItemCount { item: 53, count: 1 }]);
        assert_eq!(machines(&o, &h).unwrap(), json!([]));
        o.party.as_mut().unwrap().push(mon(98, [8; 2], 20));
        let choices = machines(&o, &h).unwrap();
        assert_eq!(choices[0]["machine"], "HM03");
        assert_eq!(choices[0]["alternatives"][0]["slot"], 3);
        assert_eq!(choices[0]["alternatives"][0]["levels_to_screen"], 37);
        assert_eq!(choices[0]["alternatives"][0]["targets"][0], "Houndoom");
        o.party.as_mut().unwrap()[2].egg = true;
        assert_eq!(machines(&o, &h).unwrap(), json!([]));
        o.pockets.as_mut().unwrap().tm_hms.as_mut().unwrap()[0].count = 2;
        assert!(machines(&o, &h).is_err());
        o.unknown.insert("pockets.tm_hms".into(), "unstable".into());
        assert!(machines(&o, &h).unwrap().is_null());
    }

    #[test]
    fn compares_live_moves_and_counts_three_dragonite_without_spending_pp() {
        let obs = center();
        let before = obs.clone();
        let advice = assess(&obs).unwrap();
        let lead = &advice["party"][0];
        assert_eq!(lead["matchups"][4]["species"], "Houndoom");
        assert_eq!(lead["matchups"][4]["choice"]["move"], "CUT");
        assert_eq!(lead["moves"][3]["pp"], 0);
        assert_eq!(advice["backup_slots"], json!([2]));
        let backup = &advice["party"][1];
        assert_eq!(backup["matchups"][4]["choice"]["move"], "SURF");
        assert_eq!(backup["matchups"][5]["choice"]["effectiveness_tenths"], 40);
        assert_eq!(backup["matchups"][6]["count"], 3);
        assert_eq!(backup["matchups"][6]["choice"]["move"], "ICE_BEAM");
        assert_eq!(backup["matchups"][6]["choice"]["effectiveness_tenths"], 40);
        assert_eq!(backup["pp_pressure"], json!(["ICE_BEAM"]));
        assert_eq!(before, obs);
    }

    #[test]
    fn pp_scenarios_charge_every_dragonite_and_preserve_preferred_demand() {
        let mut obs = center();
        let member = &mut obs.party.as_mut().unwrap()[1];
        member.moves = Moves {
            ids: [58, 0, 0, 0],
            pp: [10, 0, 0, 0],
        };
        let report = assess(&obs).unwrap();
        let scenarios = report["party"][1]["pp_scenarios"].as_array().unwrap();
        assert_eq!(scenarios.len(), 3);
        for (index, scenario) in scenarios.iter().enumerate() {
            let uses = (index + 1) * 11;
            assert_eq!(scenario["attempts_per_foe"], index + 1);
            assert_eq!(scenario["moves"][0]["needed"], uses);
            assert_eq!(scenario["moves"][0]["shortfall"], uses - 10);
            assert_eq!(scenario["substitutions"], json!([]));
            assert_eq!(scenario["uncovered_uses"], uses - 10);
        }
    }

    #[test]
    fn pp_substitutions_never_reuse_a_point_or_assign_an_immune_target() {
        let mut obs = center();
        // Both Normal moves fail against Gengar. All ten scored foes
        // prefer Headbutt. Only three spare Tackle attempts exist.
        obs.party.as_mut().unwrap()[0].moves = Moves {
            ids: [29, 33, 15, 0],
            pp: [9, 3, 0, 0],
        };
        let report = assess(&obs).unwrap();
        let lead = &report["party"][0];
        assert!(lead["matchups"][2]["choice"].is_null());
        assert_eq!(lead["pp_scenarios"][0]["uncovered_uses"], 0);
        let twice = &lead["pp_scenarios"][1];
        assert_eq!(twice["unscored_foes"], 1);
        assert_eq!(twice["moves"][0]["shortfall"], 11);
        let substitutions = twice["substitutions"].as_array().unwrap();
        for sub in substitutions {
            assert_eq!(sub["preferred"], "HEADBUTT");
            assert_eq!(sub["alternative"], "TACKLE");
            assert_ne!(sub["species"], "Gengar");
        }
        assert_eq!(
            substitutions
                .iter()
                .map(|s| s["uses"].as_u64().unwrap())
                .sum::<u64>(),
            3
        );
        assert_eq!(twice["uncovered_uses"], 8);
    }

    #[test]
    fn eggs_injured_low_level_or_empty_moves_cannot_fill_coverage_gaps() {
        let mut obs = center();
        let mut spare = obs.party.as_ref().unwrap()[1].clone();
        for i in 0..6 {
            let mut m = spare.clone();
            match i {
                0 => m.egg = true,
                1 => m.level = 39,
                2 => m.hp = 0,
                3 => m.status = 8,
                4 => m.hp -= 1,
                _ => m.moves.pp = [0; 4],
            }
            obs.party.as_mut().unwrap()[1] = m;
            let a = assess(&obs).unwrap();
            assert_eq!(a["backup_slots"], json!([]));
            assert!(
                a["no_super_effective_attack_at_level_floor"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("Houndoom"))
            );
        }
        spare.moves = Moves {
            ids: [82, 120, 0, 0],
            pp: [10, 5, 0, 0],
        };
        obs.party.as_mut().unwrap()[1] = spare;
        assert_eq!(assess(&obs).unwrap()["backup_slots"], json!([]));
    }

    #[test]
    fn rejects_stale_observations_and_inconsistent_party_reads() {
        for i in 0..8 {
            let mut obs = center();
            let lead = &mut obs.party.as_mut().unwrap()[0];
            match i {
                0 => obs.scene = Scene::Battle,
                1 => obs.location.as_mut().unwrap().map_id = 3,
                2 => obs.story_facts.as_mut().unwrap().johto_badges = None,
                3 => {
                    obs.unknown.insert("party".into(), "changed".into());
                }
                4 => lead.hp = 21,
                5 => lead.moves.ids[1] = lead.moves.ids[0],
                6 => lead.moves.pp[0] = 63,
                _ => obs.game_id = Game::Yellow.id().into(),
            }
            assert!(assess(&obs).is_err());
        }
    }

    #[test]
    fn unknown_stock_is_distinct_from_empty_and_duplicates_are_invalid() {
        let mut obs = center();
        assert_eq!(assess(&obs).unwrap()["supplies"]["hyper_potion"], 0);
        assert_eq!(assess(&obs).unwrap()["supplies"]["full_heal"], 1);
        obs.unknown.insert("pockets.items".into(), "changed".into());
        assert!(assess(&obs).unwrap()["supplies"].is_null());
        obs.unknown.clear();
        let items = obs.pockets.as_mut().unwrap().items.as_mut().unwrap();
        items.push(items[0]);
        assert!(assess(&obs).is_err());
    }
}
