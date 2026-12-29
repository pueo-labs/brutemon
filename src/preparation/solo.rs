//! Snapshot advice for a locally caught Crystal Magikarp. A save cannot
//! establish who took part in previous battles.
use super::{Advice, Capabilities, Game, Observation, Planner, Result};
use crate::game::move_data;
use std::collections::BTreeMap;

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
            let maximum = data.pp + (raw >> 6) * (data.pp / 5).min(7);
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
        let mut steps = Vec::new();
        if fish.hp == 0 || fish.status != 0 {
            steps.push(
                "Recover HP or cure status before battling. Preserve depleted PP for Ghosts.",
            );
        }
        if slot != 1 {
            steps.push("Move Magikarp to the front. Keep helpers out of battle.");
        }
        if total == 0 {
            steps.push(
                "All PP spent. Budget HP for Struggle recoil. Avoid PP restoration before Ghosts.",
            );
        } else {
            if !pp.iter().any(|(&name, &left)| name != "SPLASH" && left > 0) {
                steps.push(
                    "No damaging move has PP. Spend remaining Splash PP safely to unlock Struggle.",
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
            steps,
        })
    }
}
