//! Slow facts for the display only. A changed aggregate remains unread in
//! the observation used by the driver and advisor. The display can prove
//! a smaller fact independently using both frames of this same sample.
use crate::{
    Result,
    game::{
        Game,
        observe::{self, Snapshot},
        observe_crystal,
    },
    observation::Scene,
    routine::WorkerDriver,
    world_state::{Cursor, World, sections},
};

pub(super) fn display(game: Game, cursor: Cursor, memory: &[u8], rom: &[u8]) -> Result<World> {
    let obs = WorkerDriver::decode_samples(game, cursor.frame, memory, Some(rom))?;
    let world = World::capture(cursor, &obs)?;
    if matches!(obs.scene, Scene::Unknown | Scene::OutsideMap)
        || obs.unknown.contains_key("scene")
        || (obs.location.is_some() && obs.party.is_some() && obs.player.is_some())
    {
        return Ok(world);
    }

    // decode_samples already checked the paired length and game. Reuse the
    // game's parsers, including the Gen 1 stat checks and Red/Blue layout.
    let sample = |bytes: &[u8]| -> Result<Snapshot> {
        let raw = Snapshot::new(bytes.to_vec())?;
        Ok(if game.red_or_blue() {
            observe::from_red_blue(&raw)
        } else {
            raw
        })
    };
    let (before, after) = memory.split_at(memory.len() / 2);
    let (before, after) = (sample(before)?, sample(after)?);
    let World {
        cursor,
        mut sections,
    } = world;

    if obs.location.is_none() {
        let location = if game == Game::Crystal {
            observe_crystal::location
        } else {
            observe::location
        };
        let (a, b) = (location(&before), location(&after));
        if a.map.is_some() && (a.map_group, a.map_id) == (b.map_group, b.map_id) {
            // Moving within a map establishes neither a tile nor a grid.
            sections.insert("map".into(), sections::map(game, &b));
        }
    }
    if obs.party.is_none() {
        let party = if game == Game::Crystal {
            observe_crystal::party
        } else {
            observe::party
        };
        if let (Ok(a), Ok(b)) = (party(&before), party(&after)) {
            // Compare only the allowlisted roster, including slot order.
            // A visible Egg stays opaque. No status or slot is inferred.
            let roster = sections::roster(game, &b);
            if roster == sections::roster(game, &a) {
                sections.insert("roster".into(), roster);
            }
        }
    }
    if obs.player.is_none() {
        let player = if game == Game::Crystal {
            observe_crystal::player
        } else {
            observe::player
        };
        if let (Ok(a), Ok(b)) = (player(&before), player(&after))
            && a.trainer_id == b.trainer_id
            && a.name == b.name
        {
            // Crystal already checks both regions independently in story
            // facts. Never supply a local mask over an unread region.
            if game.gen1() && a.badges == b.badges {
                sections.insert("player".into(), sections::kanto_player(b.badges));
            }
            if a.money == b.money {
                sections.insert(
                    "inventory".into(),
                    sections::inventory(&obs, game, Some(b.money)),
                );
            }
        }
    }
    World::checked(cursor, sections)
}

#[cfg(test)]
mod tests;
