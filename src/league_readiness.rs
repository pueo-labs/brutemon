//! Read-only advice for the Indigo Center before Crystal's League.
//! A type advantage does not establish that a switch or a hit is safe.
use crate::{
    Result,
    game::{
        Game,
        crystal_care::{ITEM_FULL_HEAL, ITEM_FULL_RESTORE, ITEM_HYPER_POTION},
        effectiveness,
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
const FOES: [(&str, u8, u8); 9] = [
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
        if i != out.len() || mon.moves.ids[..i].contains(&id) || pp > max {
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

fn supplies(obs: &Observation) -> Result<Option<Supplies>> {
    if obs.unknown.contains_key("pockets")
        || obs.unknown.contains_key("pockets.items")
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
    backups: Vec<usize>,
    advantages: [bool; FOES.len()],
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
    let healthy = mon.hp == mon.max_hp && mon.status == 0;
    let screened = healthy && mon.level >= BACKUP_LEVEL;
    for ((trainer, dex, count), advantage) in FOES.into_iter().zip(&mut coverage.advantages) {
        let target = species_types(Game::Crystal, dex).ok_or("Unknown League target")?;
        let best = moves
            .iter_mut()
            .filter_map(|m| {
                let data = move_data(Game::Crystal, m.id)?;
                // Fixed, variable and delayed hits can invalidate type or power comparisons.
                if m.pp == 0
                    || data.power <= 1
                    || matches!(data.effect, "EFFECT_STATIC_DAMAGE" | "EFFECT_FUTURE_SIGHT")
                {
                    return None;
                }
                let score = move_score(Game::Crystal, m.id, types, target);
                let factor = effectiveness(Game::Crystal, data.kind, target);
                *advantage |= screened && score > 0 && factor > 10;
                (score > 0).then_some((score, factor, m))
            })
            .max_by_key(|(score, _, _)| *score);
        let choice = best.map(|(_, factor, m)| {
            m.preferred_for += count;
            json!({"move":m.name, "pp":m.pp, "effectiveness_tenths":factor})
        });
        matchups.push(
            json!({"trainer":trainer, "species":species_name(dex),"count":count, "choice":choice}),
        );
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
        "backup_candidate":backup, "moves":moves, "pp_pressure":pressure, "matchups":matchups
    }))
}

/// Assess the current party at Indigo, without starting a campaign or shopping.
pub fn assess(obs: &Observation) -> Result<Value> {
    if obs.game_id != Game::Crystal.id()
        || obs.schema_version != SCHEMA_VERSION
        || obs.scene != Scene::Overworld
        || obs.travel != Some(Travel::OnFoot)
        || obs.menu.is_some()
        || obs.battle.is_some()
        || [
            "battle",
            "location",
            "party",
            "travel",
            "story_facts",
            "johto_badges",
            "indigo_fly_unlocked",
        ]
        .iter()
        .any(|k| obs.unknown.contains_key(*k))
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
    Ok(json!({
        "result":"league_readiness","party":members,"backup_slots":coverage.backups,"backup_level":BACKUP_LEVEL,
        "no_super_effective_attack_at_level_floor":gaps,
        "supplies":stock,"cautions":cautions,
        "scope":"Karen and Lance only. Gaps and backup slots consider healthy members from level 40 with PP. Per-member choices compare power, accuracy and typing, even for injured members. 10 is neutral. Fixed, variable-power and delayed hits are excluded. PP pressure means at most one use per preferred foe before earlier battles, misses or extra turns. No damage, survival, switch safety or win prediction."
    }))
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

/// List alternatives, not assignments. Two members can compete for the
/// same consumable TM. Never assume a move may be overwritten.
pub(crate) fn machines(o: &Observation, h: &crate::crystal_habitats::Habitats) -> Result<Value> {
    let Some(held) = o
        .pockets
        .as_ref()
        .and_then(|p| p.tm_hms.as_deref())
        .filter(|_| {
            !o.unknown.contains_key("pockets") && !o.unknown.contains_key("pockets.tm_hms")
        })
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
                users.push(json!({
                    "slot":i+1,"species":species_name(m.species_index),
                    "levels_to_screen":BACKUP_LEVEL.saturating_sub(m.level),
                    "free_move_slots":m.moves.ids.iter().filter(|&&id|id==0).count(),
                    "targets":targets, "new_targets_for_member":added
                }));
            }
        }
        if !users.is_empty() {
            let machine = if id <= 50 {
                format!("TM{id:02}")
            } else {
                format!("HM{:02}", id - 50)
            };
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
