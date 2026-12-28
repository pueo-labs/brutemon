//! Crystal C25. The Hall event precedes the automatic save.
use crate::{
    Result, champion,
    game::Game,
    observation::{Observation, SCHEMA_VERSION, Scene, Travel},
    protocol::Segment,
    routine::{B, Driver},
    walk,
};

fn compatible(obs: &Observation) -> bool {
    obs.game_id == Game::Crystal.id()
        && obs.schema_version == SCHEMA_VERSION
        && obs.battle.is_none()
        && !obs.unknown.contains_key("battle")
        && obs.menu.is_none()
}

fn hall(obs: &Observation, done: bool) -> bool {
    compatible(obs)
        && walk::map_key(obs) == Some((Some(16), 8))
        && obs.scene == Scene::Scripted
        && obs.travel == Some(Travel::OnFoot)
        && obs.story_facts.as_ref().is_some_and(|f| {
            f.johto_badges == Some(255)
                && f.indigo_fly_unlocked == Some(true)
                && f.all_known(&champion::FLAGS) == Some(true)
                && f.flag("entered_hall_of_fame") == Some(done)
                && f.flag("beat_red") == Some(!done)
        })
}

pub(crate) fn supported_start(obs: &Observation, done: bool) -> bool {
    if done {
        hall(obs, true)
    } else {
        champion::supported_start(obs, true)
    }
}

pub(crate) fn enter(driver: &mut impl Driver, current: &Observation) -> Result<Observation> {
    if !supported_start(current, false) {
        return Err("Expected verified Champion dialogue".into());
    }
    let mut o = current.clone();
    let limit = driver.frames().saturating_add(20000);
    let mut arrived = false;
    while driver.frames() < limit {
        if hall(&o, true) {
            // The event is set before the Hall animation and SRAM write.
            // Wait without buttons, then let the session verify publication.
            for _ in 0..40 {
                let after = driver.run(&[Segment {
                    keys: 0,
                    frames: 120,
                }])?;
                if after.frame <= o.frame || !hall(&after, true) {
                    return Err("Lost Hall of Fame proof".into());
                }
                o = after;
            }
            return Ok(o);
        }
        if !compatible(&o) {
            return Err("Unexpected Hall of Fame interruption".into());
        }
        let before = o.frame;
        o = if hall(&o, false) {
            arrived = true;
            walk::tap(driver, B)?
        } else if !arrived && champion::supported_start(&o, true) {
            walk::tap(driver, B)?
        } else if matches!(o.scene, Scene::Unknown | Scene::OutsideMap) || o.location.is_none() {
            driver.run(&[Segment {
                keys: 0,
                frames: 12,
            }])?
        } else {
            return Err("Unverified Hall of Fame transition".into());
        };
        if o.frame <= before {
            return Err("Stale Hall of Fame observation".into());
        }
    }
    Err("Hall of Fame script timed out".into())
}

/// A late script snapshot may precede the automatic save. Verify the copy's
/// own validated SRAM even on a two-frame resume that ran no campaign task.
pub fn verify_hall_save(obs: &Observation, save: &[u8]) -> Result<()> {
    use crate::game::crystal_facts::{CRYSTAL_FLAGS, JOHTO_BADGES_ADDR};
    let player = obs.player.as_ref().ok_or("Missing Hall trainer")?;
    let party = obs
        .party
        .as_ref()
        .filter(|p| !p.is_empty())
        .ok_or("Missing Hall party")?;
    let saved = Game::Crystal.inspect_save(save)?;
    // Crystal 1.1 copies the player block starting at wPlayerID into
    // sGameData. Only consult fields within that checksummed block.
    const START: usize = 0x2009;
    let player_byte = |addr: u16| {
        let offset = START + usize::from(addr.checked_sub(0xd47b)?);
        save.get(..0x2b83)?.get(offset).copied()
    };
    let flags = crate::story::read_flag_table(CRYSTAL_FLAGS, player_byte);
    if !hall(obs, true)
        || flags.get("entered_hall_of_fame") != Some(&true)
        || flags.get("beat_red") != Some(&false)
        || player_byte(JOHTO_BADGES_ADDR) != Some(255)
        || save[START..START + 2] != player.trainer_id.to_be_bytes()
        || saved.party.len() != party.len()
        || saved.party.iter().zip(party).any(|(a, b)| {
            a.species_index != b.species_index
                || a.dvs != b.dvs
                || a.egg != b.egg
                || a.level != b.level
        })
    {
        return Err("Hall of Fame save does not match this checkpoint".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::collection::tests::crystal_save,
        observation::Player,
        story::StoryFacts,
        testkit::{mon, overworld},
    };
    #[test]
    fn hall_script_before_publication_is_not_a_valid_replay() {
        let mut o = overworld(vec![mon(155, [0; 2], 3)], 0);
        o.game_id = Game::Crystal.id().into();
        o.scene = Scene::Scripted;
        o.travel = Some(Travel::OnFoot);
        o.player = Some(Player {
            name: "GOLD".into(),
            trainer_id: 0,
            money: 0,
            badges: 255,
        });
        let loc = o.location.as_mut().unwrap();
        loc.map_group = Some(16);
        loc.map_id = 8;
        let mut facts = StoryFacts {
            johto_badges: Some(255),
            indigo_fly_unlocked: Some(true),
            ..Default::default()
        };
        for key in champion::FLAGS {
            facts.flags.insert(key.into(), true);
        }
        facts.flags.insert("entered_hall_of_fame".into(), true);
        facts.flags.insert("beat_red".into(), false);
        o.story_facts = Some(facts);
        let mut save = crystal_save(&[(155, [0; 2])], &[]);
        let seal = |s: &mut [u8]| {
            let sum = s[0x2009..0x2b83]
                .iter()
                .fold(0u16, |sum, b| sum.wrapping_add(u16::from(*b)));
            s[0x2d0d..0x2d0f].copy_from_slice(&sum.to_le_bytes());
        };
        save[0x2009 + 0xd857 - 0xd47b] = 255;
        seal(&mut save);
        assert!(supported_start(&o, true));
        assert!(verify_hall_save(&o, &save).is_err());
        save[0x2009 + 0xda7a - 0xd47b] |= 16;
        seal(&mut save);
        verify_hall_save(&o, &save).unwrap();
        o.player.as_mut().unwrap().trainer_id = 1;
        assert!(verify_hall_save(&o, &save).is_err());
        o.player.as_mut().unwrap().trainer_id = 0;
        o.party.as_mut().unwrap()[0].level += 1;
        assert!(verify_hall_save(&o, &save).is_err());
    }
}
