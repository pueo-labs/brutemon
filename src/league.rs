//! Crystal C23. Return from the shrine and reach the Indigo Plateau Center.
use crate::{
    Result,
    crystal_habitats::Habitats,
    den,
    errand::{SCENE_BUDGET, clear, leg, through},
    game::crystal_care::{MOVE_SURF, MOVE_WATERFALL, MOVE_WHIRLPOOL},
    mahogany::{MahoganySettings, surf_leg_auto},
    observation::{AREA_BORDER, AREA_WATER, Facing, Observation, Travel},
    olivine::find_move_knower,
    puzzle::solve_ice_walk,
    rod::{at, heal, leave_center, talk},
    routine::{DOWN, Driver, LEFT, RIGHT, UP},
    walk::{self, Goal},
    world::{Capabilities, MapKey, WorldGraph},
};
use std::collections::BTreeSet;

const SHRINE: MapKey = MapKey::new(3, 82);
const DEN: MapKey = MapKey::new(3, 81);
const CAVE: MapKey = MapKey::new(3, 80);
const CITY: MapKey = MapKey::new(5, 10);
const CENTER: MapKey = MapKey::new(5, 6);
const ROUTE_45: MapKey = MapKey::new(5, 8);
const ROUTE_46: MapKey = MapKey::new(5, 9);
const GATE: MapKey = MapKey::new(24, 13);
const ROUTE_29: MapKey = MapKey::new(24, 3);
const NEW_BARK: MapKey = MapKey::new(24, 4);
const LAB: MapKey = MapKey::new(24, 5);
type Tile = (u8, u8);

pub(crate) fn check(obs: &Observation, map: MapKey, before: u64) -> Result<()> {
    if obs.frame <= before || !den::verified(obs, map, true) {
        return Err(format!(
            "Lost the road to Indigo Plateau, expected {map:?} at {:?}",
            obs.location
        )
        .into());
    }
    Ok(())
}

fn position(obs: &Observation) -> Result<Tile> {
    let loc = obs
        .location
        .as_ref()
        .ok_or("Unread position on the road to New Bark")?;
    Ok((loc.x, loc.y))
}

pub(crate) fn exit(
    driver: &mut impl Driver,
    obs: &Observation,
    from: MapKey,
    dir: u8,
    to: MapKey,
) -> Result<Observation> {
    if !den::verified(obs, from, true) {
        return Err("Cannot confirm departure map".into());
    }
    let arrival = through(driver, from.to_walk_key(), dir)?;
    if arrival.frame <= obs.frame || walk::map_key(&arrival) != Some(to.to_walk_key()) {
        return Err(format!("Unexpected exit from {from:?} at {:?}", arrival.location).into());
    }
    // Clair waits outside the shrine, and Elm calls on leaving the den.
    let after = clear(driver, SCENE_BUDGET)?;
    check(&after, to, arrival.frame)?;
    Ok(after)
}

fn return_crossing(driver: &mut impl Driver, obs: &Observation) -> Result<Observation> {
    let map = DEN.to_walk_key();
    let plan = MahoganySettings::default().battle_plan;
    let south = surf_leg_auto(
        driver,
        map,
        Goal::Tile(10, 21),
        &[(19, 29), (10, 20)],
        "C23",
        plan,
    )?;
    check(&south, DEN, obs.frame)?;
    if at(&south) != Some((10, 21)) || south.travel != Some(Travel::Surf) {
        return Err("Missed southern Whirlpool approach".into());
    }
    let faced = if south.facing == Some(Facing::Up) {
        south
    } else {
        let turned = walk::tap(driver, UP)?;
        if turned.frame <= south.frame {
            return Err("Stale turn at Whirlpool".into());
        }
        let settled = clear(driver, SCENE_BUDGET)?;
        check(&settled, DEN, turned.frame)?;
        settled
    };
    if at(&faced) != Some((10, 21))
        || faced.travel != Some(Travel::Surf)
        || faced.facing != Some(Facing::Up)
        || faced.ahead() != Some(AREA_WATER)
        || find_move_knower(&faced, MOVE_WHIRLPOOL).is_none()
    {
        return Err("Cannot confirm return Whirlpool position or user".into());
    }
    let used = crate::field_prompt::activate(driver, DEN, faced.frame, "WHIRLPOOL")?;
    check(&used, DEN, faced.frame)?;
    if position(&used)? != (10, 21) || used.travel != Some(Travel::Surf) {
        return Err("Lost Whirlpool position".into());
    }
    let north = surf_leg_auto(driver, map, Goal::Tile(10, 19), &[(19, 29)], "C23", plan)?;
    check(&north, DEN, used.frame)?;
    if position(&north)? != (10, 19) || north.travel != Some(Travel::Surf) {
        return Err("Whirlpool return not confirmed".into());
    }
    let shore = surf_leg_auto(
        driver,
        map,
        Goal::Tile(20, 4),
        &[(20, 3), (10, 20)],
        "C23",
        plan,
    )?;
    check(&shore, DEN, north.frame)?;
    if position(&shore)? != (20, 4) || shore.travel != Some(Travel::OnFoot) {
        return Err("Missed Dragon's Den northern shore".into());
    }
    exit(driver, &shore, DEN, UP, CAVE)
}

fn return_to_city(driver: &mut impl Driver, current: &Observation) -> Result<Observation> {
    let mat = leg(driver, SHRINE.to_walk_key(), Goal::Tile(4, 9), &[(5, 9)])?;
    check(&mat, SHRINE, current.frame)?;
    if position(&mat)? != (4, 9) {
        return Err("Missed shrine exit".into());
    }
    let den = exit(driver, &mat, SHRINE, DOWN, DEN)?;
    let cave = return_crossing(driver, &den)?;
    // Both staircases are on the same map, separated by a wall.
    let stairs = leg(driver, CAVE.to_walk_key(), Goal::Tile(5, 14), &[(5, 15)])?;
    check(&stairs, CAVE, cave.frame)?;
    if position(&stairs)? != (5, 14) {
        return Err("Missed lower Dragon's Den stairs".into());
    }
    let stepped = walk::tap(driver, UP)?;
    let upper = clear(driver, SCENE_BUDGET)?;
    check(&upper, CAVE, stepped.frame)?;
    if stepped.frame <= stairs.frame || position(&upper)? != (3, 3) {
        return Err(format!("Unexpected upper stairs at {:?}", upper.location).into());
    }
    let mat = leg(driver, CAVE.to_walk_key(), Goal::Tile(3, 5), &[(3, 3)])?;
    check(&mat, CAVE, upper.frame)?;
    if position(&mat)? != (3, 5) {
        return Err("Missed Dragon's Den exit".into());
    }
    let city = exit(driver, &mat, CAVE, DOWN, CITY)?;
    let door = surf_leg_auto(
        driver,
        CITY.to_walk_key(),
        Goal::Tile(21, 30),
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
        "C23",
        MahoganySettings::default().battle_plan,
    )?;
    check(&door, CITY, city.frame)?;
    if position(&door)? != (21, 30) || door.travel != Some(Travel::OnFoot) {
        return Err("Missed Blackthorn Pokemon Center".into());
    }
    let center = exit(driver, &door, CITY, UP, CENTER)?;
    let healed = heal(driver, CENTER.to_walk_key())?;
    check(&healed, CENTER, center.frame)?;
    let outside = leave_center(driver, CENTER.to_walk_key())?;
    check(&outside, CITY, healed.frame)?;
    Ok(outside)
}

// A failed step can mean a temporary obstruction. Discard inferred
// blocks only after a neutral sample confirms the same standing player.
fn recheck_descent(before: &Observation, after: &Observation, map: MapKey) -> Result<()> {
    check(after, map, before.frame)?;
    if before.location != after.location
        || before.player.is_none()
        || before.player != after.player
        || before.party.is_none()
        || before.party != after.party
        || before.pockets != after.pockets
        || after.travel != Some(Travel::OnFoot)
        || after.menu.is_some()
        || after.area.is_none()
        || after.unknown.keys().any(|k| {
            matches!(
                k.split('.').next(),
                Some("location" | "area" | "party" | "player" | "pockets" | "menu" | "travel")
            )
        })
    {
        return Err("Lost the standing party while rechecking descent".into());
    }
    Ok(())
}

// The ordinary walker cannot cross a wall by jumping from a ledge.
// Replan each hop using ROM ledges and occupied tiles on the live map.
fn descend(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    mut obs: Observation,
    map: MapKey,
    goal: Tile,
) -> Result<Observation> {
    let node = graph.map(map).ok_or("Missing mountain route")?;
    let warps: BTreeSet<_> = node
        .warps
        .iter()
        .map(|w| (w.x, w.y))
        .filter(|&tile| tile != goal)
        .collect();
    let mut blocked = warps.clone();
    let mut retried = false;
    let mut stalls = 0;
    for _ in 0..260 {
        if !den::verified(&obs, map, true) {
            return Err("Lost position on mountain route".into());
        }
        let pos = position(&obs)?;
        if pos == goal {
            return Ok(obs);
        }
        let mut avoid = blocked.clone();
        let area = obs.area.as_ref().ok_or("Unread mountain obstacles")?;
        let border = AREA_BORDER as usize;
        for (y, row) in area
            .iter()
            .skip(border)
            .take(usize::from(node.tile_height()))
            .enumerate()
        {
            for (x, cell) in row
                .bytes()
                .skip(border)
                .take(usize::from(node.tile_width()))
                .enumerate()
            {
                if cell == b'o' {
                    avoid.insert((x as u8, y as u8));
                }
            }
        }
        let Some(dir) = solve_ice_walk(node, pos, &[goal], &Capabilities::none(), &avoid, false)
            .and_then(|path| path.first().copied())
        else {
            if retried || blocked == warps {
                return Err(format!("No downhill path on {map:?} from {pos:?} to {goal:?}").into());
            }
            let fresh = driver.run(&[crate::protocol::Segment {
                keys: 0,
                frames: 32,
            }])?;
            recheck_descent(&obs, &fresh, map)?;
            retried = true;
            stalls = 0;
            blocked.clone_from(&warps);
            obs = fresh;
            continue;
        };
        let moved = walk::tap(driver, dir.key())?;
        if moved.frame <= obs.frame {
            return Err("Stale mountain movement".into());
        }
        let next = clear(driver, SCENE_BUDGET)?;
        check(&next, map, moved.frame)?;
        if position(&next)? == pos {
            stalls += 1;
            if stalls >= 6 {
                return Err(format!("Stuck descending {map:?} at {pos:?} toward {dir:?}").into());
            }
            if stalls >= 3 {
                let (dx, dy) = dir.delta();
                if let (Ok(x), Ok(y)) = (
                    u8::try_from(i32::from(pos.0) + dx),
                    u8::try_from(i32::from(pos.1) + dy),
                ) {
                    blocked.insert((x, y));
                }
            }
        } else {
            stalls = 0;
        }
        obs = next;
    }
    Err(format!("Step limit descending {map:?}").into())
}

fn new_bark(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    city: Observation,
) -> Result<Observation> {
    let edge = descend(driver, graph, city, CITY, (10, 35))?;
    let north = exit(driver, &edge, CITY, DOWN, ROUTE_45)?;
    let bend = descend(driver, graph, north, ROUTE_45, (0, 79))?;
    let east = exit(driver, &bend, ROUTE_45, LEFT, ROUTE_46)?;
    let mat = descend(driver, graph, east, ROUTE_46, (7, 33))?;
    let gate = exit(driver, &mat, ROUTE_46, DOWN, GATE)?;
    let mat = leg(
        driver,
        GATE.to_walk_key(),
        Goal::Tile(4, 7),
        &[(4, 0), (5, 0), (5, 7)],
    )?;
    check(&mat, GATE, gate.frame)?;
    if position(&mat)? != (4, 7) {
        return Err("Missed Route 29 exit".into());
    }
    let route = exit(driver, &mat, GATE, DOWN, ROUTE_29)?;
    let edge = descend(driver, graph, route, ROUTE_29, (59, 8))?;
    exit(driver, &edge, ROUTE_29, RIGHT, NEW_BARK)
}

pub(crate) fn approach(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
    habitats: &Habitats,
    recover: bool,
) -> Result<Observation> {
    if !supported_start(current, false) || habitats.hm_slot(MOVE_WATERFALL) != Some(57) {
        return Err("Expected a completed shrine and HM07".into());
    }
    // A blackout can return a prepared party to the Center door. Only a
    // new, explicit campaign call can resume there. Do not replay the
    // shrine, fish again or replace moves to repair missing evidence.
    let city = if prepared_in_blackthorn(current) {
        current.clone()
    } else {
        return_to_city(driver, current)?
    };
    let ready = crate::waterfall_user::prepare(driver, habitats, &city)?;
    if ready.frame < city.frame
        || !den::verified(&ready, CITY, true)
        || ready.travel != Some(Travel::OnFoot)
        || [MOVE_SURF, MOVE_WATERFALL]
            .iter()
            .any(|&id| find_move_knower(&ready, id).is_none())
    {
        return Err("Expected Surf and Waterfall users in Blackthorn City".into());
    }
    let town = new_bark(driver, graph, ready)?;
    let caps = Capabilities::none();
    let lab = graph.follow_route(driver, LAB, &caps, &[], 4)?;
    check(&lab, LAB, town.frame)?;
    let healed = talk(
        driver,
        LAB.to_walk_key(),
        (2, 2),
        UP,
        &["Would you like to heal your"],
    )?;
    check(&healed, LAB, lab.frame)?;
    if !crate::rod::fully_healed(&healed) {
        return Err("Elm's healing machine did not restore the party".into());
    }
    let home = graph.follow_route(driver, NEW_BARK, &caps, &[], 4)?;
    check(&home, NEW_BARK, healed.frame)?;
    let gate = crate::tohjo::cross(driver, graph, &home, recover)?;
    let indigo = crate::victory::reach(driver, graph, &gate)?;
    if !supported_start(&indigo, true) {
        return Err("Indigo Plateau checkpoint not verified".into());
    }
    Ok(indigo)
}

fn prepared_in_blackthorn(o: &Observation) -> bool {
    den::verified(o, CITY, true)
        && o.travel == Some(Travel::OnFoot)
        && o.menu.is_none()
        && at(o) == Some((21, 30))
        && ![
            "location",
            "party",
            "travel",
            "story_facts",
            "pockets",
            "pockets.tm_hms",
            "menu",
        ]
        .iter()
        .any(|k| o.unknown.contains_key(*k))
        && o.party
            .as_ref()
            .is_some_and(|p| (1..=6).contains(&p.len()) && !p[0].egg)
        && crate::rod::fully_healed(o)
        && [MOVE_SURF, MOVE_WHIRLPOOL, MOVE_WATERFALL]
            .iter()
            .all(|&id| find_move_knower(o, id).is_some())
}

pub(crate) fn supported_start(obs: &Observation, done: bool) -> bool {
    if obs.pockets.as_ref().and_then(|p| p.tm_hm_count(57)) != Some(1)
        || !obs.story_facts.as_ref().is_some_and(|facts| {
            facts.flag("got_hm07_waterfall") == Some(true)
                && facts.indigo_fly_unlocked == Some(done)
        })
        || obs.travel != Some(Travel::OnFoot)
        || obs.menu.is_some()
    {
        return false;
    }
    if done {
        den::verified(obs, crate::victory::CENTER, true)
            && at(obs) == Some((3, 9))
            && crate::rod::fully_healed(obs)
            && [MOVE_SURF, MOVE_WATERFALL]
                .iter()
                .all(|&id| find_move_knower(obs, id).is_some())
    } else {
        den::supported_start(obs, true) || prepared_in_blackthorn(obs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::Game,
        observation::ItemCount,
        story::{Pockets, StoryFacts},
        testkit::{mon, overworld},
    };

    fn shrine() -> Observation {
        let mut helper = mon(60, [0; 2], 20);
        helper.moves.ids = [MOVE_SURF, MOVE_WHIRLPOOL, MOVE_WATERFALL, 0];
        let mut obs = overworld(vec![helper], 0);
        obs.game_id = Game::Crystal.id().into();
        obs.travel = Some(Travel::OnFoot);
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = SHRINE.to_walk_key();
        obs.pockets = Some(Pockets {
            tm_hms: Some(vec![
                ItemCount { item: 56, count: 1 },
                ItemCount { item: 57, count: 1 },
            ]),
            ..Default::default()
        });
        let mut facts = StoryFacts {
            johto_badges: Some(0xff),
            ..Default::default()
        };
        for flag in ["beat_clair", "got_hm06_whirlpool", "got_hm07_waterfall"] {
            facts.flags.insert(flag.into(), true);
        }
        facts.flags.insert("dragon_quiz_wrong".into(), false);
        obs.story_facts = Some(facts);
        obs
    }

    #[test]
    fn recheck_requires_fresh_stationary_overworld_and_readable_obstacles() {
        let mut before = shrine();
        before.player = Some(crate::observation::Player {
            name: "Test".into(),
            trainer_id: 12,
            money: 1000,
            badges: 255,
        });
        let loc = before.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = ROUTE_45.to_walk_key();
        before.area = Some(vec!["o.".into()]);
        let mut after = before.clone();
        assert!(recheck_descent(&before, &after, ROUTE_45).is_err());
        after.frame += 32;
        after.area = Some(vec![".o".into()]);
        recheck_descent(&before, &after, ROUTE_45).unwrap();
        after.location.as_mut().unwrap().y += 1;
        assert!(recheck_descent(&before, &after, ROUTE_45).is_err());
        after.location = before.location.clone();
        after.area = None;
        assert!(recheck_descent(&before, &after, ROUTE_45).is_err());
        after.area = before.area.clone();
        after.party = None;
        assert!(recheck_descent(&before, &after, ROUTE_45).is_err());
    }

    #[test]
    fn restart_at_blackthorn_requires_exact_door_a_healed_team_and_field_moves() {
        let mut o = shrine();
        let loc = o.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = CITY.to_walk_key();
        loc.map = Some("BLACKTHORN_CITY".into());
        (loc.x, loc.y) = (21, 30);
        o.story_facts.as_mut().unwrap().indigo_fly_unlocked = Some(false);
        assert!(supported_start(&o, false));
        assert!(!supported_start(&o, true));
        for change in [
            |o: &mut Observation| o.location.as_mut().unwrap().y += 1,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].status = 16,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].hp -= 1,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].moves.ids[2] = 0,
            |o: &mut Observation| o.story_facts.as_mut().unwrap().johto_badges = Some(127),
            |o: &mut Observation| o.story_facts.as_mut().unwrap().indigo_fly_unlocked = Some(true),
            |o: &mut Observation| {
                o.unknown.insert("party".into(), "unstable".into());
            },
        ] {
            let mut bad = o.clone();
            change(&mut bad);
            assert!(!supported_start(&bad, false));
        }
    }

    #[test]
    fn indigo_flag_alone_cannot_authorize_a_restart() {
        let mut obs = shrine();
        assert!(!supported_start(&obs, false));
        obs.story_facts.as_mut().unwrap().indigo_fly_unlocked = Some(false);
        assert!(supported_start(&obs, false));
        obs.story_facts.as_mut().unwrap().indigo_fly_unlocked = Some(true);
        assert!(!supported_start(&obs, false));
        assert!(!supported_start(&obs, true));
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = crate::victory::CENTER.to_walk_key();
        (loc.x, loc.y) = (3, 9);
        assert!(supported_start(&obs, true));
        for change in [
            |o: &mut Observation| o.location.as_mut().unwrap().x += 1,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].hp -= 1,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].moves.ids[2] = 0,
            |o: &mut Observation| {
                o.story_facts
                    .as_mut()
                    .unwrap()
                    .flags
                    .remove("got_hm07_waterfall");
            },
            |o: &mut Observation| {
                o.pockets.as_mut().unwrap().tm_hms.as_mut().unwrap().pop();
            },
        ] {
            let mut partial = obs.clone();
            change(&mut partial);
            assert!(!supported_start(&partial, true));
        }
    }
}
