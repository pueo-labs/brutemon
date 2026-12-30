//! Read-only Crystal League planning. An observed total gain is useful for
//! comparing routes, but splitting a fight can change the total XP awarded.

use crate::{
    Result,
    crystal_habitats::{Habitats, Training},
    game::{Game, level_experience},
    observation::{Observation, SCHEMA_VERSION, Scene},
};
use serde_json::{Value, json};

const TARGET: u8 = 50;

/// `projected_xp` is the sum of future XP credited to the current party
/// after all bonuses, participant splits and rounding. The lead must reach
/// level 50 and no member may reach level 51. No route or fight is selected.
pub fn assess(obs: &Observation, habitats: &Habitats, projected_xp: Option<u32>) -> Result<Value> {
    plan(obs, |species| habitats.training(species), projected_xp)
}

fn plan<'a>(
    obs: &Observation,
    training: impl Fn(u8) -> Option<&'a Training>,
    projected_xp: Option<u32>,
) -> Result<Value> {
    if obs.game_id != Game::Crystal.id()
        || obs.schema_version != SCHEMA_VERSION
        || obs.scene != Scene::Overworld
        || obs.menu.is_some()
        || obs.battle.is_some()
        || obs.unknown.keys().any(|key| {
            matches!(
                key.split('.').next(),
                Some("party" | "battle" | "menu" | "scene")
            )
        })
    {
        return Err("Expected a stable Crystal overworld with a known party".into());
    }
    let party = obs
        .party
        .as_deref()
        .filter(|p| (1..=6).contains(&p.len()))
        .ok_or("Unreadable Crystal party")?;
    if party[0].egg || party[0].hp == 0 {
        return Err("Expected a conscious lead in party slot 1".into());
    }

    let mut members = Vec::new();
    let mut over_cap = Vec::new();
    let mut lead_min = 0;
    let mut lead_max = 0;
    let mut reserve_max = 0;
    for (index, mon) in party.iter().enumerate() {
        let slot = index + 1;
        if mon.egg {
            members.push(json!({"slot":slot,"egg":true}));
            continue;
        }
        let data = training(mon.species_index).ok_or("Missing Crystal training data")?;
        let xp = mon.experience.ok_or("Missing Crystal party XP")?;
        let threshold = |level| level_experience(data.growth, level).ok_or("Unknown growth curve");
        if !(1..=100).contains(&mon.level)
            || xp < threshold(mon.level)?
            || (mon.level < 100 && xp >= threshold(mon.level + 1)?)
            || xp > threshold(100)?
            || mon.hp > mon.max_hp
            || mon.max_hp == 0
        {
            return Err(format!("Inconsistent Crystal party data in slot {slot}").into());
        }
        let needed = threshold(TARGET)?.saturating_sub(xp);
        let room = (threshold(TARGET + 1)? - 1).checked_sub(xp);
        if let Some(max) = room {
            if index == 0 {
                lead_min = needed;
                lead_max = max;
            } else if mon.hp > 0 {
                // At most five reserves, each below the level 51 threshold.
                reserve_max += max;
            }
        } else {
            over_cap.push(slot);
        }

        let evolution = data.evolution.map(|level| level.max(mon.level + 1));
        let new_move = data
            .moves
            .iter()
            .filter(|&&(level, id)| level > mon.level && !mon.moves.ids.contains(&id))
            .map(|&(level, _)| level)
            .min();
        let first_review = evolution
            .into_iter()
            .chain(new_move)
            .min()
            .filter(|&level| level <= TARGET)
            .map(|level| -> Result<Value> {
                Ok(json!({
                    "level":level, "gain":threshold(level)? - xp,
                    "possible_evolution":evolution == Some(level),
                    "new_move":new_move == Some(level),
                }))
            })
            .transpose()?;
        members.push(json!({
            "slot":slot, "species_index":mon.species_index, "level":mon.level,
            "xp":xp, "xp_to_50":needed, "max_gain_through_50":room,
            "fainted":mon.hp == 0, "first_review":first_review,
        }));
    }

    let projection = projected_xp.map(|total| {
        // Both endpoints are inclusive. The reserve total moves in the
        // opposite direction and must exactly complement the lead gain.
        let min = lead_min.max(total.saturating_sub(reserve_max));
        let max = lead_max.min(total);
        let fits = over_cap.is_empty() && min <= max;
        json!({
            "projected_xp":total, "fits_arithmetically":fits,
            "lead_gain":fits.then(|| json!({"min":min,"max":max})),
            "reserve_gain":fits.then(|| json!({"min":total-max,"max":total-min})),
        })
    });
    Ok(json!({
        "members":members, "lead_at_target":party[0].level == TARGET,
        "over_cap_slots":over_cap, "projection":projection,
        "scope":"Slot 1 must reach level 50 with all members at or below 50. Inclusive ranges divide total credited XP between the lead and all conscious non-egg reserves combined. Recheck before crossing move or evolution thresholds and after party changes. Actual splits, survival and route completion are unverified."
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observation::Pokemon;
    use crate::testkit::{mon, overworld};

    fn member(level: u8, xp: u32) -> Pokemon {
        let mut m = mon(16, [0; 2], 20);
        m.level = level;
        m.experience = Some(xp);
        m
    }

    fn sample(party: Vec<Pokemon>) -> Observation {
        let mut obs = overworld(party, 0);
        obs.game_id = Game::Crystal.id().into();
        obs
    }

    fn budget(obs: &Observation, total: u32) -> Result<Value> {
        let data = Training {
            growth: 3,
            evolution: None,
            moves: vec![],
        };
        plan(obs, |_| Some(&data), Some(total))
    }

    #[test]
    fn solo_requires_exact_target_band() {
        let obs = sample(vec![member(49, 117_359)]);
        for (total, fits) in [
            (0, false),
            (1, true),
            (7766, true),
            (7767, false),
            (u32::MAX, false),
        ] {
            let p = &budget(&obs, total).unwrap()["projection"];
            assert_eq!(p["fits_arithmetically"], fits);
            assert_eq!(p["lead_gain"].is_null(), !fits);
            assert_eq!(p["reserve_gain"].is_null(), !fits);
        }
    }

    #[test]
    fn split_respects_both_caps_and_excludes_eggs_and_fainted_members() {
        let mut egg = member(5, 135);
        egg.egg = true;
        egg.experience = None;
        let mut fainted = member(49, 117_300);
        fainted.hp = 0;
        let obs = sample(vec![member(50, 125_115), member(50, 125_119), egg, fainted]);
        let report = budget(&obs, 14).unwrap();
        assert_eq!(report["lead_at_target"], true);
        assert_eq!(report["projection"]["lead_gain"], json!({"min":8,"max":10}));
        assert_eq!(
            report["projection"]["reserve_gain"],
            json!({"min":4,"max":6})
        );
        assert_eq!(
            budget(&obs, 17).unwrap()["projection"]["fits_arithmetically"],
            false
        );
        let obs = sample(vec![member(50, 117_360), member(51, 125_126)]);
        let report = budget(&obs, 0).unwrap();
        assert_eq!(report["over_cap_slots"], json!([2]));
        assert!(report["projection"]["lead_gain"].is_null());
    }

    #[test]
    fn earliest_review_includes_deferred_evolution_and_skips_known_moves() {
        let obs = sample(vec![member(48, 110_592)]);
        let mut data = Training {
            growth: 0,
            evolution: Some(20),
            moves: vec![(49, 33), (50, 45)],
        };
        let report = plan(&obs, |_| Some(&data), None).unwrap();
        assert!(report["projection"].is_null());
        assert_eq!(
            report["members"][0]["first_review"],
            json!({"level":49,"gain":7057,"possible_evolution":true,"new_move":false})
        );
        data.evolution = None;
        let report = plan(&obs, |_| Some(&data), None).unwrap();
        assert_eq!(report["members"][0]["first_review"]["level"], 50);
    }

    #[test]
    fn reject_unstable_missing_or_inconsistent_evidence() {
        let mut obs = sample(vec![member(50, 117_360)]);
        assert!(assess(&obs, &Habitats::synthetic(vec![], &[]), None).is_err());
        obs.unknown.insert("party".into(), "changed".into());
        assert!(budget(&obs, 0).is_err());
        obs.unknown.clear();
        obs.scene = Scene::Battle;
        assert!(budget(&obs, 0).is_err());
        obs.scene = Scene::Overworld;
        for xp in [None, Some(117_359), Some(125_126)] {
            obs.party.as_mut().unwrap()[0].experience = xp;
            assert!(budget(&obs, 0).is_err());
        }
    }
}
