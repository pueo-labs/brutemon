//! Crystal C22. Teach Whirlpool, cross Dragon's Den and enter the shrine.
use crate::{
    Result,
    crystal_habitats::Habitats,
    errand::{leg, press, through},
    game::{
        Game,
        crystal_care::{MOVE_SURF, MOVE_WHIRLPOOL, PROTECTED_HM_MOVES},
        crystal_facts::JOHTO_BADGE_RISING,
        crystal_puzzles::{BLACKTHORN_GYM_2F, BLACKTHORN_GYM_2F_HOLES},
    },
    mahogany::{MahoganySettings, surf_leg_auto},
    observation::{AREA_WATER, Facing, Observation, SCHEMA_VERSION, Scene, Travel},
    olivine::{answer_field_move_prompt, find_move_knower, machine_learners, teach_hm_to_slot},
    rod::{at, heal, leave_center},
    routine::{A, DOWN, Driver, UP},
    walk::{self, Goal},
    world::{Capabilities, MapKey, WorldGraph},
};

const GYM: MapKey = MapKey::new(5, 1);
const CENTER: MapKey = MapKey::new(5, 6);
const CITY: MapKey = MapKey::new(5, 10);
const CAVE: MapKey = MapKey::new(3, 80);
const DEN: MapKey = MapKey::new(3, 81);
const SHRINE: MapKey = MapKey::new(3, 82);
const HM06: u8 = 56;

pub(crate) fn verified(obs: &Observation, map: MapKey, done: bool) -> bool {
    let badges = if done { u8::MAX } else { !JOHTO_BADGE_RISING };
    obs.game_id == Game::Crystal.id()
        && obs.schema_version == SCHEMA_VERSION
        && obs.scene == Scene::Overworld
        && obs.battle.is_none()
        && !obs.unknown.contains_key("battle")
        && walk::map_key(obs) == Some(map.to_walk_key())
        && obs.pockets.as_ref().and_then(|p| p.tm_hm_count(HM06)) == Some(1)
        && obs.story_facts.as_ref().is_some_and(|f| {
            f.all_known(&["beat_clair", "got_hm06_whirlpool"]) == Some(true)
                && f.flag("dragon_quiz_wrong") == Some(false)
                && f.johto_badges == Some(badges)
        })
}

pub(crate) fn supported_start(obs: &Observation, done: bool) -> bool {
    if done {
        verified(obs, SHRINE, true)
            && find_move_knower(obs, MOVE_SURF).is_some()
            && find_move_knower(obs, MOVE_WHIRLPOOL).is_some()
    } else {
        crate::clair::supported_start(obs, true) && verified(obs, GYM, false)
    }
}

fn require(obs: &Observation, map: MapKey, before: u64) -> Result<()> {
    if obs.frame <= before || !verified(obs, map, false) {
        return Err(format!("Lost Dragon's Den route to {map:?} at {:?}", obs.location).into());
    }
    Ok(())
}

// Prefer a helper with an open slot. A full moveset must still have a
// replaceable move, and the teaching routine verifies the selected slot.
fn learner(obs: &Observation, allowed: &[u8]) -> Option<usize> {
    obs.party
        .as_ref()?
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            !m.egg
                && allowed.contains(&m.species_index)
                && m.moves
                    .ids
                    .iter()
                    .any(|id| !PROTECTED_HM_MOVES.contains(id))
        })
        .min_by_key(|(i, m)| (*i == 0, !m.moves.ids.contains(&0)))
        .map(|(i, _)| i)
}

fn prepare(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
    habitats: &Habitats,
) -> Result<Observation> {
    let allowed = machine_learners(habitats, MOVE_WHIRLPOOL, HM06)?;
    let known = find_move_knower(current, MOVE_WHIRLPOOL);
    let slot = known
        .or_else(|| learner(current, &allowed))
        .ok_or("No available Whirlpool learner")?;
    let upper = leg(driver, GYM.to_walk_key(), Goal::Tile(7, 9), &[(1, 7)])?;
    require(&upper, BLACKTHORN_GYM_2F, current.frame)?;
    let lower = leg(
        driver,
        BLACKTHORN_GYM_2F.to_walk_key(),
        Goal::Tile(1, 7),
        BLACKTHORN_GYM_2F_HOLES,
    )?;
    require(&lower, GYM, upper.frame)?;
    let center = graph.follow_route(driver, CENTER, &Capabilities::none(), &[], 8)?;
    require(&center, CENTER, lower.frame)?;
    let healed = heal(driver, CENTER.to_walk_key())?;
    require(&healed, CENTER, center.frame)?;
    let ready = if known.is_none() {
        let taught = teach_hm_to_slot(driver, slot, "WHIRLPOOL", MOVE_WHIRLPOOL, HM06, &allowed)?;
        require(&taught, CENTER, healed.frame)?;
        taught
    } else {
        healed
    };
    if find_move_knower(&ready, MOVE_WHIRLPOOL) != Some(slot)
        || find_move_knower(&ready, MOVE_SURF).is_none()
    {
        return Err("Missing Surf or Whirlpool after preparing for Dragon's Den".into());
    }
    let city = leave_center(driver, CENTER.to_walk_key())?;
    require(&city, CITY, ready.frame)?;
    Ok(city)
}

fn enter_den(driver: &mut impl Driver, city: &Observation) -> Result<Observation> {
    let shore = surf_leg_auto(
        driver,
        CITY.to_walk_key(),
        Goal::Tile(20, 2),
        &[
            (18, 11),
            (20, 1),
            (21, 29),
            (15, 29),
            (13, 21),
            (29, 23),
            (9, 31),
            (36, 9),
        ],
        "C22",
        MahoganySettings::default().battle_plan,
    )?;
    require(&shore, CITY, city.frame)?;
    if at(&shore) != Some((20, 2)) {
        return Err("Missed Dragon's Den entrance".into());
    }
    let cave = through(driver, CITY.to_walk_key(), UP)?;
    require(&cave, CAVE, shore.frame)?;
    // The first staircase leads back into the same map, across a wall.
    let stairs = leg(driver, CAVE.to_walk_key(), Goal::Tile(3, 4), &[(3, 5)])?;
    require(&stairs, CAVE, cave.frame)?;
    if at(&stairs) != Some((3, 4)) {
        return Err("Missed Dragon's Den stairs".into());
    }
    let stepped = walk::tap(driver, UP)?;
    let landed = crate::goldenrod::clear_with_prompts(
        driver,
        "C22",
        MahoganySettings::default().battle_plan,
        8_000,
    )?
    .0;
    if stepped.frame <= stairs.frame || landed.frame <= stepped.frame {
        return Err("Stale stair observation".into());
    }
    require(&landed, CAVE, stairs.frame)?;
    if at(&landed) != Some((5, 13)) {
        return Err(format!(
            "Unexpected Dragon's Den stair landing {:?}",
            landed.location
        )
        .into());
    }
    let mat = leg(driver, CAVE.to_walk_key(), Goal::Tile(5, 15), &[(5, 13)])?;
    require(&mat, CAVE, landed.frame)?;
    if at(&mat) != Some((5, 15)) {
        return Err("Missed Dragon's Den exit mat".into());
    }
    let den = through(driver, CAVE.to_walk_key(), DOWN)?;
    require(&den, DEN, mat.frame)?;
    Ok(den)
}

fn can_whirlpool(obs: &Observation) -> bool {
    verified(obs, DEN, false)
        && at(obs) == Some((10, 19))
        && obs.travel == Some(Travel::Surf)
        && obs.facing == Some(Facing::Down)
        && obs.ahead() == Some(AREA_WATER)
        && find_move_knower(obs, MOVE_WHIRLPOOL).is_some()
}

// The turn toward the whirlpool can start a wild encounter. During
// the transition there is no safe prompt to answer.
fn settled_turn(
    driver: &mut impl Driver,
    mut obs: Observation,
    before: u64,
) -> Result<Observation> {
    for _ in 0..48 {
        if obs.frame <= before
            || walk::map_key(&obs) != Some(DEN.to_walk_key())
            || at(&obs) != Some((10, 19))
        {
            return Err("Lost position turning toward Whirlpool".into());
        }
        match obs.scene {
            Scene::Overworld => return Ok(obs),
            Scene::Battle => {
                if obs.battle.as_ref().is_some_and(|b| {
                    b.kind == crate::observation::BattleKind::Wild && b.opponent.shiny == Some(true)
                }) {
                    return Err("Stopped for a shiny at Whirlpool".into());
                }
                return crate::goldenrod::clear_with_prompts(
                    driver,
                    "C22",
                    MahoganySettings::default().battle_plan,
                    80_000,
                )
                .map(|r| r.0);
            }
            _ => {
                let frame = obs.frame;
                obs = driver.run(&[crate::protocol::Segment { keys: 0, frames: 8 }])?;
                if obs.frame <= frame {
                    return Err("Stale Whirlpool transition".into());
                }
            }
        }
    }
    Err("Whirlpool turn did not settle".into())
}

fn cross(driver: &mut impl Driver, den: &Observation) -> Result<Observation> {
    let plan = MahoganySettings::default().battle_plan;
    let map = DEN.to_walk_key();
    let mut obs = surf_leg_auto(
        driver,
        map,
        Goal::Tile(10, 19),
        &[(20, 3), (10, 20)],
        "C22",
        plan,
    )?;
    require(&obs, DEN, den.frame)?;
    if at(&obs) != Some((10, 19)) || obs.travel != Some(Travel::Surf) {
        return Err("Missed Whirlpool approach".into());
    }
    if obs.facing != Some(Facing::Down) {
        let turned = walk::tap(driver, DOWN)?;
        let turned = settled_turn(driver, turned, obs.frame)?;
        require(&turned, DEN, obs.frame)?;
        obs = turned;
    }
    if !can_whirlpool(&obs) {
        return Err("Cannot confirm Whirlpool position and user".into());
    }
    driver.run(&press(A))?;
    let used = answer_field_move_prompt(driver, "WHIRLPOOL", 8_000)?;
    require(&used, DEN, obs.frame)?;
    if at(&used) != Some((10, 19)) || used.travel != Some(Travel::Surf) {
        return Err("Lost position using Whirlpool".into());
    }
    // The area reader marks both the obstacle and clear water as water.
    // Require actual passage to the far side before heading to the shrine.
    let across = surf_leg_auto(driver, map, Goal::Tile(10, 21), &[(20, 3)], "C22", plan)?;
    require(&across, DEN, used.frame)?;
    if at(&across) != Some((10, 21)) || across.travel != Some(Travel::Surf) {
        return Err("Whirlpool crossing unconfirmed".into());
    }
    let door = surf_leg_auto(
        driver,
        map,
        Goal::Tile(19, 30),
        &[(19, 29), (10, 20)],
        "C22",
        plan,
    )?;
    require(&door, DEN, across.frame)?;
    if at(&door) != Some((19, 30)) || door.travel != Some(Travel::OnFoot) {
        return Err("Missed Dragon Shrine door".into());
    }
    through(driver, map, UP)
}

pub(crate) fn earn(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
    habitats: &Habitats,
) -> Result<Observation> {
    if !supported_start(current, false) || find_move_knower(current, MOVE_SURF).is_none() {
        return Err("Expected Clair victory, Surf and HM06 at Blackthorn Gym".into());
    }
    let city = prepare(driver, graph, current, habitats)?;
    let den = enter_den(driver, &city)?;
    let shrine = cross(driver, &den)?;
    if shrine.frame <= den.frame || walk::map_key(&shrine) != Some(SHRINE.to_walk_key()) {
        return Err("Missing Dragon Shrine arrival".into());
    }
    let after = crate::shrine::quiz(driver, &shrine)?;
    if after.frame <= shrine.frame || !supported_start(&after, true) {
        return Err("Unverified Rising Badge in Dragon Shrine".into());
    }
    Ok(after)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        observation::{AREA_BORDER, ItemCount},
        story::{Pockets, StoryFacts},
        testkit::{mon, overworld},
    };

    #[test]
    fn whirlpool_learner_prefers_helpers_and_preserves_hms() {
        let mut helper = mon(98, [0, 0], 10);
        let mut lead = mon(160, [0, 0], 10);
        let mut egg = helper.clone();
        egg.egg = true;
        let allowed = [98, 160];
        let obs = overworld(vec![lead.clone(), egg, helper.clone()], 0);
        assert_eq!(learner(&obs, &allowed), Some(2));
        assert_eq!(learner(&obs, &[130]), None);
        helper.moves.ids.copy_from_slice(&PROTECTED_HM_MOVES[..4]);
        lead.moves = helper.moves.clone();
        assert_eq!(learner(&overworld(vec![lead, helper], 0), &allowed), None);
    }

    fn at_whirlpool() -> Observation {
        let mut helper = mon(98, [0, 0], 10);
        helper.moves.ids = [MOVE_SURF, MOVE_WHIRLPOOL, 0, 0];
        let mut obs = overworld(vec![helper], 0);
        obs.game_id = Game::Crystal.id().into();
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = DEN.to_walk_key();
        (loc.x, loc.y) = (10, 19);
        let edge = AREA_BORDER as usize;
        obs.area = Some(vec!["~".repeat(11 + edge); 21 + edge]);
        obs.facing = Some(Facing::Down);
        obs.travel = Some(Travel::Surf);
        let mut facts = StoryFacts {
            johto_badges: Some(0x7f),
            ..Default::default()
        };
        for (name, value) in [
            ("got_hm06_whirlpool", true),
            ("beat_clair", true),
            ("dragon_quiz_wrong", false),
        ] {
            facts.flags.insert(name.into(), value);
        }
        obs.story_facts = Some(facts);
        obs.pockets = Some(Pockets {
            tm_hms: Some(vec![ItemCount {
                item: HM06,
                count: 1,
            }]),
            ..Default::default()
        });
        obs
    }

    #[test]
    fn whirlpool_requires_the_north_approach_and_a_verified_user() {
        assert!(can_whirlpool(&at_whirlpool()));
        for change in [
            |o: &mut Observation| o.location.as_mut().unwrap().y += 1,
            |o: &mut Observation| o.facing = Some(Facing::Up),
            |o: &mut Observation| o.travel = None,
            |o: &mut Observation| o.party = None,
            |o: &mut Observation| o.area = None,
            |o: &mut Observation| o.pockets = None,
            |o: &mut Observation| {
                o.story_facts.as_mut().unwrap().johto_badges =
                    Some(crate::game::crystal_facts::JOHTO_BADGE_FOG)
            },
        ] {
            let mut obs = at_whirlpool();
            change(&mut obs);
            assert!(!can_whirlpool(&obs));
        }
    }

    #[test]
    fn a_wild_transition_during_the_turn_never_confirms_a_shiny() {
        use crate::testkit::{Script, battle};
        let mut turning = at_whirlpool();
        turning.scene = Scene::Scripted;
        turning.frame = 20;
        let mut wild = mon(41, [0xaa, 0xaa], 10);
        wild.shiny = Some(true);
        let mut seen = battle(&turning, wild, &[]);
        seen.frame = 28;
        let mut driver = Script::new([], seen);
        let err = settled_turn(&mut driver, turning, 1).unwrap_err();
        assert!(err.to_string().contains("shiny"));
        assert!(driver.presses.is_empty());
    }

    #[test]
    fn badge_alone_does_not_prove_a_clean_shrine_quiz() {
        let mut obs = at_whirlpool();
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = SHRINE.to_walk_key();
        assert!(!supported_start(&obs, true));
        obs.story_facts.as_mut().unwrap().johto_badges = Some(0xff);
        assert!(supported_start(&obs, true));
        let mut incomplete = obs.clone();
        incomplete.story_facts.as_mut().unwrap().johto_badges = Some(0xfe);
        assert!(!supported_start(&incomplete, true));
        incomplete = obs.clone();
        incomplete.party = None;
        assert!(!supported_start(&incomplete, true));
        obs.story_facts
            .as_mut()
            .unwrap()
            .flags
            .insert("dragon_quiz_wrong".into(), true);
        assert!(!supported_start(&obs, true));
    }
}
