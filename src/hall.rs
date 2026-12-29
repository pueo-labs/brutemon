//! Crystal C25. The Hall event precedes the automatic save.
use crate::{
    Result, champion,
    client::Client,
    game::Game,
    hunt::TeamProof,
    observation::{Observation, SCHEMA_VERSION, Scene, Travel},
    protocol::Segment,
    routine::{B, Driver, WorkerDriver, continue_saved_game},
    session::{self, Session},
    walk,
};

use std::path::Path;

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

/// Evidence for one C24 to C25 publication. A failure can leave a
/// successful prefix, so a valid save and a verified team count separately.
#[derive(Default, Debug)]
pub struct HallVerification {
    pub published: bool,
    pub booted: bool,
    pub roster: bool,
    pub frames: u64,
}

impl HallVerification {
    /// Require the exact revision acknowledged at C25. A prior valid Hall
    /// save cannot stand in for an interrupted or superseded publication.
    pub fn verify(
        &mut self,
        saved: &Session,
        before: u64,
        published: u64,
        hall: &Observation,
        exe: &Path,
        backend: &Path,
    ) -> Result<()> {
        *self = Self::default();
        check_publication(saved, before, published)?;
        verify_hall_save(hall, saved.newest_save())?;
        self.published = true;

        // Boot a copy so verification cannot advance the candidate save.
        let copy = session::branch_revision(saved, &session::branch_name(saved.game)?, published)?;
        let result = (|| -> Result<Observation> {
            let mut worker = Client::spawn_headless(exe, &copy, backend)?;
            let mut driver = WorkerDriver::start(&mut worker)?;
            let home = continue_saved_game(&mut driver, 8000);
            self.frames = driver.frames();
            worker.stop()?;
            home
        })();
        session::remove_branch(&copy)?;
        self.check_home(hall, &result?)
    }

    fn check_home(&mut self, hall: &Observation, home: &Observation) -> Result<()> {
        if !compatible(home)
            || home.scene != Scene::Overworld
            || home.location.as_ref().and_then(|l| l.map.as_deref()) != Some("NEW_BARK_TOWN")
            || home
                .story_facts
                .as_ref()
                .and_then(|f| f.flag("entered_hall_of_fame"))
                != Some(true)
            || home
                .player
                .as_ref()
                .ok_or("Unread returning trainer")?
                .trainer_id
                != hall
                    .player
                    .as_ref()
                    .ok_or("Unread Hall trainer")?
                    .trainer_id
        {
            return Err("Reopened Hall location, event or trainer mismatch".into());
        }
        self.booted = true;
        if TeamProof::read(home)? != TeamProof::read(hall)? {
            return Err("Reopened Hall team mismatch".into());
        }
        self.roster = true;
        Ok(())
    }
}

fn check_publication(saved: &Session, before: u64, published: u64) -> Result<()> {
    if saved.recovery().is_some() {
        return Err("Hall save requires recovery".into());
    }
    if saved.game != Game::Crystal || published <= before || published != saved.revision() {
        return Err("Missing or stale Hall revision".into());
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
    fn a_failed_or_superseded_publication_cannot_reuse_a_known_save() {
        let mut saved = session::tests::crystal_session("hall-revision", &crystal_save(&[], &[]));
        let dir = saved.directory.clone();
        let prior = saved.persist(&crystal_save(&[(155, [0; 2])], &[])).unwrap();
        assert_eq!(prior, 1);
        check_publication(&saved, 0, prior).unwrap();
        assert!(saved.persist(&[0]).is_err());
        assert_eq!(saved.revision(), prior);
        assert!(check_publication(&saved, prior, prior).is_err());
        assert!(check_publication(&saved, prior, prior + 1).is_err());
        drop(saved);
        std::fs::create_dir(dir.join("revisions/.pending-cut")).unwrap();
        let saved = Session::mock(&dir).unwrap();
        assert!(saved.recovery().is_some());
        assert!(
            check_publication(&saved, 0, 1)
                .unwrap_err()
                .to_string()
                .contains("recovery")
        );
        drop(saved);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_fresh_boot_must_keep_names_and_order_even_for_identical_spreads() {
        let mut first = mon(155, [0; 2], 3);
        first.nickname = Some("Ember".into());
        first.held_item = Some(0);
        let mut second = first.clone();
        second.nickname = Some("Ash".into());
        let mut home = overworld(vec![first, second], 0);
        home.game_id = Game::Crystal.id().into();
        home.player = Some(Player {
            name: "Gold".into(),
            trainer_id: 9,
            money: 0,
            badges: 255,
        });
        home.location.as_mut().unwrap().map = Some("NEW_BARK_TOWN".into());
        let mut facts = StoryFacts::default();
        facts.flags.insert("entered_hall_of_fame".into(), true);
        home.story_facts = Some(facts);
        let hall = home.clone();
        HallVerification::default()
            .check_home(&hall, &home)
            .unwrap();
        home.party.as_mut().unwrap().swap(0, 1);
        let mut check = HallVerification::default();
        assert!(check.check_home(&hall, &home).is_err());
        assert!(check.booted && !check.roster);
        home.party.as_mut().unwrap().swap(0, 1);
        home.party.as_mut().unwrap()[1].nickname = Some("Coal".into());
        assert!(check.check_home(&hall, &home).is_err());
        assert!(check.booted && !check.roster);
    }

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
