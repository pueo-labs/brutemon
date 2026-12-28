//! Crystal C19 and C20. Replan each ice floor from each observed stop.
use crate::{
    Result,
    errand::{leg, press},
    game::{
        Game,
        crystal_care::{MOVE_STRENGTH, MOVE_SURF},
        crystal_puzzles::{
            ICE_PATH_1F as FLOOR, ICE_PATH_1F_STAIRS_TO_B1F, ICE_PATH_1F_WATERFALL_ITEM as ITEM,
            ICE_PATH_B1F, ICE_PATH_B2F_MAHOGANY_SIDE,
        },
    },
    goldenrod::clear_with_prompts,
    mahogany::{MahoganySettings, route_to_mahogany},
    observation::{Facing, Observation, Scene},
    olivine::find_move_knower,
    protocol::Segment,
    puzzle::solve_ice_walk,
    rod::{heal, key},
    routine::{A, DOWN, Driver, RIGHT},
    walk::{self, Goal},
    world::{Capabilities, MapKey, TileKind, WorldGraph},
};
use std::collections::BTreeSet;

fn proof(obs: &Observation, done: bool) -> bool {
    obs.game_id == Game::Crystal.id()
        && obs.schema_version == crate::observation::SCHEMA_VERSION
        && obs.scene == Scene::Overworld
        && obs.battle.is_none()
        && !obs.unknown.contains_key("battle")
        && obs.story_facts.as_ref().is_some_and(|f| {
            f.flag("cleared_radio_tower") == Some(true)
                && f.flag("got_hm07_waterfall") == Some(done)
        })
        && obs.pockets.as_ref().and_then(|b| b.tm_hm_count(57)) == Some(u8::from(done))
}

pub(crate) fn supported_start(obs: &Observation, done: bool) -> bool {
    proof(obs, done)
        && if done {
            walk::map_key(obs) == Some(FLOOR.to_walk_key())
        } else {
            key("RADIO_TOWER_5F").is_ok_and(|k| walk::map_key(obs) == Some(k))
        }
}

fn tile(obs: &Observation) -> Result<(u8, u8)> {
    if !proof(obs, false) || walk::map_key(obs) != Some(FLOOR.to_walk_key()) {
        return Err(format!("Lost Ice Path approach at {:?}", obs.location).into());
    }
    let loc = obs.location.as_ref().ok_or("Unread Ice Path tile")?;
    Ok((loc.x, loc.y))
}

// The only walkable side of the item in English Crystal 1.1 is west.
const APPROACH: (u8, u8) = (ITEM.0 - 1, ITEM.1);

/// The static graph still sees the locked Card Key door. Retrace the
/// executive stairs on the live map until we reach the public side.
fn leave_tower(driver: &mut impl Driver) -> Result<()> {
    for (floor, x, y, avoid, next) in [
        ("RADIO_TOWER_5F", 12, 0, &[(0, 0)][..], "RADIO_TOWER_4F"),
        (
            "RADIO_TOWER_4F",
            17,
            0,
            &[(0, 0), (9, 0), (12, 0)][..],
            "RADIO_TOWER_3F",
        ),
        (
            "RADIO_TOWER_3F",
            14,
            3,
            &[(0, 0), (7, 0), (17, 0)][..],
            "RADIO_TOWER_3F",
        ),
    ] {
        let obs = leg(driver, key(floor)?, Goal::Tile(x, y), avoid)?;
        if walk::map_key(&obs) != Some(key(next)?) || !proof(&obs, false) {
            return Err(format!("Lost the tower exit on {floor}").into());
        }
    }
    Ok(())
}

fn visit_center(driver: &mut impl Driver, graph: &WorldGraph, name: &str) -> Result<()> {
    let center = graph.map_by_name(name).ok_or("Missing healing center")?.key;
    graph.follow_route(driver, center, &Capabilities::none(), &[], 24)?;
    let healed = heal(driver, center.to_walk_key())?;
    if walk::map_key(&healed) != Some(center.to_walk_key()) || !proof(&healed, false) {
        return Err(format!("Lost C19 state at {name}").into());
    }
    Ok(())
}

fn collect(driver: &mut impl Driver, mut obs: Observation) -> Result<Observation> {
    if tile(&obs)? != APPROACH {
        return Err("Not beside HM07".into());
    }
    if obs.facing != Some(Facing::Right) {
        let frame = obs.frame;
        obs = walk::tap(driver, RIGHT)?;
        if obs.frame <= frame {
            return Err("Stale HM07 observation".into());
        }
    }
    if tile(&obs)? != APPROACH || obs.facing != Some(Facing::Right) {
        return Err("Cannot confirm HM07 facing".into());
    }
    driver.run(&press(A))?;
    let after = clear_with_prompts(driver, "C19", MahoganySettings::default().battle_plan, 8000)?.0;
    if after.frame <= obs.frame || !supported_start(&after, true) {
        return Err("Missing HM07 event or pocket proof".into());
    }
    Ok(after)
}

pub(crate) fn waterfall(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
) -> Result<Observation> {
    if !supported_start(current, false) || find_move_knower(current, MOVE_SURF).is_none() {
        return Err("Expected the cleared tower, a Surf user and no HM07".into());
    }
    let settings = MahoganySettings::default();
    leave_tower(driver)?;
    visit_center(driver, graph, "GOLDENROD_POKECENTER_1F")?;
    route_to_mahogany(driver, graph, "C19", &settings)?;
    visit_center(driver, graph, "MAHOGANY_POKECENTER_1F")?;
    let mut obs = graph.follow_route(driver, FLOOR, &Capabilities::none(), &[], 8)?;
    let node = graph.map(FLOOR).ok_or("Missing Ice Path 1F")?;
    let mut blocked: BTreeSet<_> = node.warps.iter().map(|w| (w.x, w.y)).collect();
    blocked.insert(ITEM);

    for _ in 0..160 {
        let pos = tile(&obs)?;
        if pos == APPROACH {
            return collect(driver, obs);
        }
        let path = solve_ice_walk(
            node,
            pos,
            &[APPROACH],
            &Capabilities::none(),
            &blocked,
            false,
        )
        .ok_or_else(|| format!("No Ice Path route from {pos:?}"))?;
        let dir = path.first().ok_or("Missing ice step")?;
        obs = walk::tap(driver, dir.key())?;
        obs = wait_for_stop(driver, obs, false)?;
    }
    Err(format!("Ice Path step limit at {:?}", obs.location).into())
}

// A slide can cross several tiles or trigger an encounter. Never use a
// projected landing tile to authorize the next input.
fn wait_for_stop(
    driver: &mut impl Driver,
    mut obs: Observation,
    has_hm: bool,
) -> Result<Observation> {
    let milestone = if !has_hm {
        "C19"
    } else if walk::map_key(&obs)
        == Some(crate::game::crystal_puzzles::BLACKTHORN_GYM_2F.to_walk_key())
    {
        "C21"
    } else {
        "C20"
    };
    let plan = MahoganySettings::default().battle_plan;
    for _ in 0..32 {
        if obs.scene != Scene::Overworld || obs.location.is_none() {
            obs = clear_with_prompts(driver, milestone, plan, 80_000)?.0;
            continue;
        }
        if !proof(&obs, has_hm) {
            return Err("Lost Ice Path progress while moving".into());
        }
        let next = driver.run(&[Segment {
            keys: 0,
            frames: 16,
        }])?;
        if next.frame <= obs.frame {
            return Err("Stale Ice Path observation".into());
        }
        if next.location == obs.location && proof(&next, has_hm) {
            return Ok(next);
        }
        obs = next;
    }
    Err("Ice slide did not settle".into())
}

pub(crate) fn settle(driver: &mut impl Driver, obs: Observation) -> Result<Observation> {
    wait_for_stop(driver, obs, true)
}

const BLACKTHORN: MapKey = MapKey::new(5, 10);
const B2F_EAST: MapKey = MapKey::new(3, 64);
const B3F: MapKey = MapKey::new(3, 65);

// The boulder event changes inside B1F. Only the city confirms arrival.
pub(crate) fn supported_cross(obs: &Observation, done: bool) -> bool {
    let map = if done { BLACKTHORN } else { FLOOR };
    proof(obs, true)
        && walk::map_key(obs) == Some(map.to_walk_key())
        && (done
            || obs
                .location
                .as_ref()
                .is_some_and(|l| (l.x, l.y) == APPROACH))
        && obs
            .story_facts
            .as_ref()
            .and_then(|f| f.flag("visited_blackthorn"))
            == Some(done)
        && obs
            .story_facts
            .as_ref()
            .and_then(|f| f.flag("ice_path_boulder_2"))
            == Some(done)
}

fn traverse(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    mut obs: Observation,
    from: MapKey,
    exit: (u8, u8),
    obstacles: &[(u8, u8)],
) -> Result<Observation> {
    let node = graph.map(from).ok_or("Missing Ice Path floor")?;
    let warp = node
        .warps
        .iter()
        .find(|w| (w.x, w.y) == exit)
        .ok_or("Missing Ice Path exit")?;
    let mut blocked: BTreeSet<_> = obstacles.iter().copied().collect();
    // B2F also lists arrivals from holes on ordinary ice. Sliding across
    // those coordinates does not take the player back upstairs.
    for other in &node.warps {
        if (other.x, other.y) != exit && node.tile_at(other.x, other.y) == Some(TileKind::Warp) {
            blocked.insert((other.x, other.y));
        }
    }
    if walk::map_key(&obs) != Some(from.to_walk_key()) {
        return Err(format!("Expected {from:?} before walking to {exit:?}").into());
    }
    for _ in 0..120 {
        if !proof(&obs, true) {
            return Err("Lost HM07 during the Ice Path crossing".into());
        }
        let loc = obs.location.as_ref().ok_or("Missing Ice Path position")?;
        let pos = (loc.x, loc.y);
        let here = walk::map_key(&obs);
        if here == Some(warp.dest_map.to_walk_key()) {
            return Ok(obs);
        }
        if here != Some(from.to_walk_key()) {
            return Err(format!("Unexpected map leaving {from:?}: {loc:?}").into());
        }
        let button = if pos == exit && warp.dest_map == BLACKTHORN {
            DOWN
        } else {
            let path = solve_ice_walk(node, pos, &[exit], &Capabilities::none(), &blocked, false)
                .ok_or_else(|| format!("No route on {from:?} from {pos:?} to {exit:?}"))?;
            path.first().ok_or("Ice Path stairs did not warp")?.key()
        };
        let moved = walk::tap(driver, button)?;
        if moved.frame <= obs.frame {
            return Err("Stale Ice Path step".into());
        }
        obs = settle(driver, moved)?;
    }
    Err(format!("Ice Path step limit on {from:?} at {:?}", obs.location).into())
}

pub(crate) fn cross(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
) -> Result<Observation> {
    if !supported_cross(current, false) || find_move_knower(current, MOVE_STRENGTH).is_none() {
        return Err("Expected Ice Path 1F with HM07 and a Strength user".into());
    }
    let stairs = traverse(
        driver,
        graph,
        current.clone(),
        FLOOR,
        ICE_PATH_1F_STAIRS_TO_B1F,
        &[(35, 9)],
    )?;
    let mut obs = crate::ice_boulders::descend(driver, graph, &stairs)?;
    if obs
        .story_facts
        .as_ref()
        .and_then(|f| f.flag("ice_path_boulder_2"))
        != Some(true)
    {
        return Err("Missing Ice Path boulder event".into());
    }
    // Fixed item balls and the B3F rock are absent from terrain collisions.
    // The boulder dropped through hole 2 stops the first northward slide.
    for (map, exit, obstacles) in [
        (
            ICE_PATH_B2F_MAHOGANY_SIDE,
            (9, 11),
            &[(4, 7), (8, 9), (0, 2)][..],
        ),
        (B3F, (15, 5), &[(5, 7), (6, 6)][..]),
        (B2F_EAST, (3, 15), &[(8, 16)][..]),
        (ICE_PATH_B1F, (5, 25), &[(5, 35)][..]),
        (FLOOR, (36, 27), &[(32, 23), (35, 9)][..]),
    ] {
        obs = traverse(driver, graph, obs, map, exit, obstacles)?;
    }
    if !supported_cross(&obs, true) {
        return Err("Missing Blackthorn arrival proof".into());
    }
    Ok(obs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        observation::ItemCount,
        story::{Pockets, StoryFacts},
        testkit::{Script, overworld},
    };

    fn floor(done: bool) -> Observation {
        let mut o = overworld(vec![], 0);
        o.game_id = Game::Crystal.id().into();
        let loc = o.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = FLOOR.to_walk_key();
        (loc.x, loc.y) = APPROACH;
        o.facing = Some(Facing::Right);
        let mut facts = StoryFacts::default();
        facts.flags.insert("cleared_radio_tower".into(), true);
        facts.flags.insert("got_hm07_waterfall".into(), done);
        o.story_facts = Some(facts);
        o.pockets = Some(Pockets {
            tm_hms: Some(if done {
                vec![ItemCount { item: 57, count: 1 }]
            } else {
                vec![]
            }),
            ..Default::default()
        });
        o.frame = if done { 100 } else { 10 };
        o
    }

    #[test]
    fn a_boulder_drop_inside_the_cave_is_not_an_arrival() {
        let mut obs = floor(true);
        assert!(!supported_cross(&obs, false));
        let event = "ice_path_boulder_2";
        obs.story_facts
            .as_mut()
            .unwrap()
            .flags
            .insert("visited_blackthorn".into(), false);
        obs.story_facts
            .as_mut()
            .unwrap()
            .flags
            .insert(event.into(), false);
        assert!(supported_cross(&obs, false));
        let mut partial = obs.clone();
        partial.location.as_mut().unwrap().x += 1;
        assert!(!supported_cross(&partial, false));
        let mut driver = Script::new([], obs.clone());
        let graph = WorldGraph::from_nodes(vec![]).unwrap();
        assert!(cross(&mut driver, &graph, &obs).is_err());
        assert_eq!(driver.frames, 0);
        obs.story_facts
            .as_mut()
            .unwrap()
            .flags
            .insert(event.into(), true);
        assert!(!supported_cross(&obs, false));
        assert!(!supported_cross(&obs, true));
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = BLACKTHORN.to_walk_key();
        assert!(!supported_cross(&obs, true));
        obs.story_facts
            .as_mut()
            .unwrap()
            .flags
            .insert("visited_blackthorn".into(), true);
        assert!(supported_cross(&obs, true));
        obs.pockets = None;
        assert!(!supported_cross(&obs, true));
    }

    #[test]
    fn a_slide_needs_two_fresh_samples_at_the_same_position() {
        let first = floor(true);
        let mut moving = first.clone();
        moving.frame += 16;
        moving.location.as_mut().unwrap().x -= 1;
        let mut stopped = moving.clone();
        stopped.frame += 16;
        let mut driver = Script::new([moving.clone()], stopped.clone());
        let after = settle(&mut driver, first.clone()).unwrap();
        assert_eq!(after.frame, stopped.frame);
        assert_eq!(driver.frames, 32);
        assert!(driver.presses.is_empty());

        let mut stale = Script::new([], moving.clone());
        assert!(settle(&mut stale, moving).is_err());
        assert!(stale.presses.is_empty());
    }

    #[test]
    fn the_event_and_machine_must_agree() {
        let mut o = floor(true);
        assert!(supported_start(&o, true));
        o.pockets = floor(false).pockets;
        assert!(!supported_start(&o, true));
        o.pockets = None;
        assert!(!supported_start(&o, true));
        let mut pending = floor(false);
        pending.pockets = floor(true).pockets;
        assert!(!proof(&pending, false));
        assert!(!proof(&pending, true));
        let mut driver = Script::new([], floor(true));
        assert!(collect(&mut driver, pending).is_err());
        assert_eq!(driver.frames, 0);
    }

    #[test]
    fn pickup_requires_fresh_position_and_facing_after_turning() {
        let mut left = floor(false);
        left.facing = Some(Facing::Left);
        for change in [
            |o: &mut Observation| o.frame = 10,
            |o: &mut Observation| o.facing = None,
            |o: &mut Observation| o.scene = Scene::Battle,
            |o: &mut Observation| o.location.as_mut().unwrap().x -= 1,
            |o: &mut Observation| o.location.as_mut().unwrap().map_id += 1,
            |o: &mut Observation| o.story_facts = None,
            |o: &mut Observation| o.pockets = None,
        ] {
            let mut turned = floor(false);
            turned.frame = 34;
            change(&mut turned);
            let mut driver = Script::new([turned], floor(true));
            assert!(collect(&mut driver, left.clone()).is_err());
            assert_eq!(driver.presses, [RIGHT]);
        }
        let mut driver = Script::new([], floor(true));
        collect(&mut driver, floor(false)).unwrap();
        assert_eq!(driver.presses, [A]);
    }
}
