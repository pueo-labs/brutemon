//! Crystal C21. Clair sends the player to Dragon's Den after the battle.
//! The Rising Badge is a later milestone.
use crate::{
    Result,
    errand::{leg, press},
    game::{
        Game,
        crystal_care::MOVE_STRENGTH,
        crystal_facts::{JOHTO_BADGE_PLAIN, JOHTO_BADGE_RISING},
        crystal_puzzles::{BLACKTHORN_GYM_2F, BLACKTHORN_GYM_2F_STAIRS_WEST},
    },
    goldenrod::clear_with_prompts,
    mahogany::MahoganySettings,
    observation::{Facing, Observation, SCHEMA_VERSION, Scene},
    olivine::find_move_knower,
    rod::{at, heal},
    routine::{A, Driver, LEFT},
    walk::{self, Goal},
    world::{Capabilities, MapKey, WorldGraph},
};

const GYM: MapKey = MapKey::new(5, 1);
const CENTER: MapKey = MapKey::new(5, 6);
const BRIDGES: [&str; 2] = ["blackthorn_boulder_1", "blackthorn_boulder_3"];

fn verified(obs: &Observation, map: MapKey, beaten: bool, bridges: bool) -> bool {
    obs.game_id == Game::Crystal.id()
        && obs.schema_version == SCHEMA_VERSION
        && obs.scene == Scene::Overworld
        && obs.battle.is_none()
        && !obs.unknown.contains_key("battle")
        && obs.pockets.as_ref().and_then(|p| p.tm_hm_count(57)) == Some(1)
        && walk::map_key(obs) == Some(map.to_walk_key())
        && obs.story_facts.as_ref().is_some_and(|f| {
            f.all_known(&[
                "visited_blackthorn",
                "ice_path_boulder_2",
                "got_hm07_waterfall",
            ]) == Some(true)
                && f.flag("beat_clair") == Some(beaten)
                && f.johto_badges.is_some_and(|bits| {
                    bits & (JOHTO_BADGE_PLAIN | JOHTO_BADGE_RISING) == JOHTO_BADGE_PLAIN
                })
                && BRIDGES.iter().all(|name| f.flag(name) == Some(bridges))
        })
}

pub(crate) fn supported_start(obs: &Observation, done: bool) -> bool {
    if done {
        verified(obs, GYM, true, true)
    } else {
        crate::ice_path::supported_cross(obs, true)
            && verified(obs, MapKey::new(5, 10), false, false)
    }
}

fn beside_clair(obs: &Observation) -> bool {
    verified(obs, GYM, false, true) && at(obs) == Some((6, 3))
}

fn fully_healed(obs: &Observation) -> bool {
    obs.party.as_ref().is_some_and(|party| {
        party.iter().any(|m| !m.egg)
            && party
                .iter()
                .filter(|m| !m.egg)
                .all(|m| m.hp > 0 && m.hp == m.max_hp && m.status == 0)
    })
}

fn healed_return(obs: &Observation) -> bool {
    verified(obs, MapKey::new(5, 10), false, true) && at(obs) == Some((21, 30)) && fully_healed(obs)
}

fn challenge(driver: &mut impl Driver, mut obs: Observation) -> Result<Observation> {
    if !beside_clair(&obs) {
        return Err(format!("Expected the tile east of Clair, got {:?}", obs.location).into());
    }
    if obs.facing != Some(Facing::Left) {
        let frame = obs.frame;
        obs = walk::tap(driver, LEFT)?;
        if obs.frame <= frame || !beside_clair(&obs) || obs.facing != Some(Facing::Left) {
            return Err("Cannot confirm position and facing beside Clair".into());
        }
    }
    driver.run(&press(A))?;
    let after = clear_with_prompts(
        driver,
        "C21",
        MahoganySettings::default().battle_plan,
        80_000,
    )?
    .0;
    if after.frame <= obs.frame || !(supported_start(&after, true) || healed_return(&after)) {
        return Err(format!("Missing Clair victory proof at {:?}", after.location).into());
    }
    Ok(after)
}

pub(crate) fn defeat(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
) -> Result<Observation> {
    if !supported_start(current, false) || find_move_knower(current, MOVE_STRENGTH).is_none() {
        return Err("Expected Blackthorn City with a Strength user before Clair".into());
    }
    let caps = Capabilities::none();
    let center = graph.follow_route(driver, CENTER, &caps, &[], 8)?;
    if center.frame <= current.frame || !verified(&center, CENTER, false, false) {
        return Err("Missed Blackthorn Pokemon Center".into());
    }
    let healed = heal(driver, CENTER.to_walk_key())?;
    if healed.frame <= center.frame
        || !fully_healed(&healed)
        || !verified(&healed, CENTER, false, false)
    {
        return Err("Lost Blackthorn progress during healing".into());
    }
    let mut start = healed;
    for trip in 0..=5 {
        let after = visit(driver, graph, &start, trip != 0)?;
        if supported_start(&after, true) {
            return Ok(after);
        }
        if !healed_return(&after) {
            return Err("Unverified return after Clair".into());
        }
        start = after;
    }
    Err("Clair return limit reached".into())
}

fn visit(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    start: &Observation,
    bridges: bool,
) -> Result<Observation> {
    let gym = graph.follow_route(driver, GYM, &Capabilities::none(), &[], 8)?;
    if gym.frame <= start.frame || !verified(&gym, GYM, false, bridges) {
        return Err("Missed Blackthorn Gym".into());
    }
    let (x, y) = BLACKTHORN_GYM_2F_STAIRS_WEST;
    let upstairs = leg(
        driver,
        GYM.to_walk_key(),
        Goal::Tile(x, y),
        &[(4, 17), (5, 17), (7, 9)],
    )?;
    if upstairs.frame <= gym.frame || !verified(&upstairs, BLACKTHORN_GYM_2F, false, bridges) {
        return Err(format!(
            "Missed Blackthorn Gym west stairs at {:?}",
            upstairs.location
        )
        .into());
    }
    let downstairs = crate::gym_rocks::clear_floor(driver, graph, &upstairs)?;
    if downstairs.frame <= upstairs.frame || !verified(&downstairs, GYM, false, true) {
        return Err("Lost Blackthorn Gym bridges after descending".into());
    }
    // The fallen rocks open (8, 7) and (8, 3) on the live map.
    let approach = leg(
        driver,
        GYM.to_walk_key(),
        Goal::Tile(6, 3),
        &[(1, 7), (7, 9), (5, 3)],
    )?;
    if approach.frame <= downstairs.frame {
        return Err("Stale observation approaching Clair".into());
    }
    if healed_return(&approach) {
        return Ok(approach);
    }
    challenge(driver, approach)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        story::StoryFacts,
        testkit::{Script, overworld},
    };

    fn ready() -> Observation {
        let mut obs = overworld(vec![], 0);
        obs.game_id = Game::Crystal.id().into();
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = GYM.to_walk_key();
        (loc.x, loc.y) = (6, 3);
        let mut facts = StoryFacts {
            johto_badges: Some(0x7f),
            ..Default::default()
        };
        for name in [
            "visited_blackthorn",
            "ice_path_boulder_2",
            "got_hm07_waterfall",
        ]
        .into_iter()
        .chain(BRIDGES)
        {
            facts.flags.insert(name.into(), true);
        }
        facts.flags.insert("beat_clair".into(), false);
        obs.story_facts = Some(facts);
        obs.pockets = Some(crate::story::Pockets {
            tm_hms: Some(vec![crate::observation::ItemCount { item: 57, count: 1 }]),
            ..Default::default()
        });
        obs.facing = Some(Facing::Up);
        obs
    }

    #[test]
    fn no_confirmation_after_a_stale_turn_or_missing_bridge() {
        let mut turned = ready();
        turned.facing = Some(Facing::Left);
        let mut script = Script::new([], turned.clone());
        assert!(challenge(&mut script, ready()).is_err());
        assert_eq!(script.presses, [LEFT]);
        turned.frame += 24;
        turned
            .story_facts
            .as_mut()
            .unwrap()
            .flags
            .remove(BRIDGES[1]);
        let mut script = Script::new([], turned);
        assert!(challenge(&mut script, ready()).is_err());
        assert_eq!(script.presses, [LEFT]);
    }

    #[test]
    fn return_needs_the_exit_a_fully_healed_party_and_both_bridges() {
        let mut obs = ready();
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = MapKey::new(5, 10).to_walk_key();
        (loc.x, loc.y) = (21, 30);
        assert!(!healed_return(&obs));
        obs.party = Some(vec![crate::testkit::mon(157, [0x11, 0x11], 20)]);
        assert!(healed_return(&obs));
        for change in [
            |o: &mut Observation| o.pockets = None,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].status = 1,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].egg = true,
            |o: &mut Observation| o.location.as_mut().unwrap().x += 1,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].hp -= 1,
            |o: &mut Observation| o.scene = Scene::Battle,
            |o: &mut Observation| {
                o.story_facts.as_mut().unwrap().flags.remove(BRIDGES[0]);
            },
            |o: &mut Observation| {
                o.story_facts
                    .as_mut()
                    .unwrap()
                    .flags
                    .insert("beat_clair".into(), true);
            },
        ] {
            let mut bad = obs.clone();
            change(&mut bad);
            assert!(!healed_return(&bad));
        }
    }

    #[test]
    fn victory_precedes_the_rising_badge() {
        let mut obs = ready();
        assert!(!supported_start(&obs, true));
        obs.story_facts
            .as_mut()
            .unwrap()
            .flags
            .insert("beat_clair".into(), true);
        assert!(supported_start(&obs, true));
        let mut missing = obs.clone();
        missing.pockets = None;
        assert!(!supported_start(&missing, true));
        obs.story_facts.as_mut().unwrap().johto_badges = Some(0xff);
        assert!(!supported_start(&obs, true));
    }
}
