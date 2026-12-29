//! Snapshot advice for a locally caught Crystal Magikarp. A save cannot
//! establish who took part in previous battles.
use super::{Advice, Capabilities, Game, Observation, Planner, Result};
use crate::{
    game::crystal_care::{CRYSTAL_CURE_ITEMS, CRYSTAL_HEAL_ITEMS},
    game::move_data,
    observation::Pokemon,
    story::{StatusCondition, decode_gen2_status},
};
use std::collections::BTreeMap;

/// Advice for a fresh overworld reading, never a command or a claim
/// that the next opponent is safe. Recompute after every change.
#[derive(Debug, serde::Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum SoloNext {
    SeekRevival,
    InspectStatus,
    InspectItems,
    SeekCure,
    SeekHealing,
    ConsiderMedicine { item: &'static str, count: u8 },
    ChangeLead,
    FindSplashOpponent,
    AssessRecoil,
    AssessMatchup,
}

fn next_step(
    obs: &Observation,
    fish: &Pokemon,
    slot: u8,
    pp: &BTreeMap<&'static str, u8>,
) -> SoloNext {
    use SoloNext::*;
    if fish.hp == 0 {
        return SeekRevival;
    }
    let status = decode_gen2_status(fish.status);
    if matches!(status, StatusCondition::Other(_)) {
        return InspectStatus;
    }
    let depleted = pp.values().all(|&v| v == 0);
    // Preserve low-HP Flail options. Without usable moves, recoil makes
    // spending the last HP especially costly. Half HP is a planning margin,
    // not an estimate of the damage a specific opponent can inflict.
    if status != StatusCondition::Healthy
        || (fish.hp <= fish.max_hp / 2 && pp.get("FLAIL").copied().unwrap_or(0) == 0)
    {
        let Some(bag) = obs
            .pockets
            .as_ref()
            .filter(|p| p.items.is_some() && !obs.unknown.contains_key("pockets.items"))
        else {
            return InspectItems;
        };
        let count = |item| bag.item_count(item).filter(|&n| n > 0);
        if status != StatusCondition::Healthy {
            return CRYSTAL_CURE_ITEMS
                .iter()
                .filter(|c| c.effect.cures(status))
                .find_map(|c| {
                    count(c.item).map(|count| ConsiderMedicine {
                        item: c.name,
                        count,
                    })
                })
                .unwrap_or(SeekCure);
        }
        let missing = fish.max_hp - fish.hp;
        // Restore as much as possible with one item, then minimize waste.
        return CRYSTAL_HEAL_ITEMS
            .iter()
            .filter_map(|h| Some((h, count(h.item)?)))
            .min_by_key(|(h, _)| {
                let amount = h.amount.unwrap_or(u16::MAX);
                (missing.saturating_sub(amount), amount, h.cures_status)
            })
            .map_or(SeekHealing, |(h, count)| ConsiderMedicine {
                item: h.name,
                count,
            });
    }
    if slot != 1 {
        ChangeLead
    } else if depleted {
        AssessRecoil
    } else if pp.iter().any(|(&name, &left)| name != "SPLASH" && left > 0) {
        AssessMatchup
    } else {
        FindSplashOpponent
    }
}

impl Planner {
    pub fn solo_magikarp(&self, obs: &Observation, slot: u8) -> Result<Advice> {
        self.start(obs, &Capabilities::none())?;
        let party = obs.party.as_deref().ok_or("Unread party")?;
        let fish = slot
            .checked_sub(1)
            .and_then(|index| party.get(usize::from(index)))
            .ok_or("Select a current party slot from 1 to 6")?;
        if fish.egg
            || fish.species_index != 129
            || !(1..=100).contains(&fish.level)
            || fish.max_hp == 0
            || fish.hp > fish.max_hp
        {
            return Err("Expected a hatched Magikarp with readable health and level".into());
        }
        let mut pp = BTreeMap::new();
        let mut end = false;
        for (id, raw) in fish.moves.ids.into_iter().zip(fish.moves.pp) {
            if id == 0 && raw == 0 {
                end = true;
                continue;
            }
            let data = move_data(Game::Crystal, id).ok_or("Unknown move")?;
            let required = match data.name {
                "SPLASH" => 1,
                "TACKLE" => 15,
                "FLAIL" => 30,
                _ => return Err("Expected ordinary Crystal Magikarp moves".into()),
            };
            let remaining = raw & 63;
            let maximum = match raw >> 6 {
                // The live Crystal reader exposes remaining PP without
                // PP Up bits. Accept any attainable decoded count.
                0 => data.pp + 3 * (data.pp / 5).min(7),
                boosts => data.pp + boosts * (data.pp / 5).min(7),
            };
            if end
                || fish.level < required
                || remaining > maximum
                || pp.insert(data.name, remaining).is_some()
            {
                return Err("Inconsistent Magikarp moves or PP".into());
            }
        }
        if pp.is_empty() {
            return Err("No readable Magikarp moves".into());
        }
        let total = pp.values().copied().sum::<u8>();
        let next = next_step(obs, fish, slot, &pp);
        let mut steps = Vec::new();
        match next {
            SoloNext::InspectItems => {
                steps.push("Check the Items pocket before planning recovery.")
            }
            SoloNext::InspectStatus => steps.push("Recheck the unreadable status before battling."),
            SoloNext::SeekRevival => steps.push("Revive Magikarp before attempting another fight."),
            SoloNext::SeekCure | SoloNext::SeekHealing | SoloNext::ConsiderMedicine { .. } => {
                steps.push(
                    "Recover HP or cure status before battling. Preserve depleted PP for Ghosts.",
                );
            }
            _ => {}
        }
        if slot != 1 {
            steps.push("Move Magikarp to the front. Keep helpers out of battle.");
        }
        if total == 0 {
            steps.push(
                "All PP spent. Budget HP for Struggle recoil. Avoid PP restoration before Ghosts.",
            );
        } else {
            if pp.get("SPLASH").copied() == Some(total) {
                steps.push(
                    "Seek a safe Splash user. Spend Splash PP, then flee before the opponent uses Struggle.",
                );
            }
            steps.push("Before Ghosts, spend all remaining PP for Struggle. Check again after learning moves or healing.");
        }
        if fish.level < 15 {
            steps.push("Train to level 15 for Tackle without switching in a helper.");
        }
        if fish.level < 100 {
            steps.push("Prevent evolution on level-ups from level 20 onward.");
        }
        if fish.level < 30 {
            steps
                .push("Learn Flail at level 30. It gets stronger at low HP but cannot hit Ghosts.");
        }
        Ok(Advice::SoloMagikarp {
            party_slot: slot,
            nickname: fish.nickname.clone(),
            level: fish.level,
            hp: fish.hp,
            max_hp: fish.max_hp,
            status: fish.status,
            pp,
            pp_to_struggle: total,
            next,
            steps,
        })
    }
}
