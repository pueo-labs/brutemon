//! Crystal C19. Replan the first ice floor from each observed stop.
use crate::{
    Result,
    errand::{leg, press},
    game::{
        Game,
        crystal_care::MOVE_SURF,
        crystal_puzzles::{ICE_PATH_1F as FLOOR, ICE_PATH_1F_WATERFALL_ITEM as ITEM},
    },
    goldenrod::clear_with_prompts,
    mahogany::{MahoganySettings, route_to_mahogany},
    observation::{Facing, Observation, Scene},
    olivine::find_move_knower,
    protocol::Segment,
    puzzle::solve_ice_walk,
    rod::{heal, key},
    routine::{A, Driver, RIGHT},
    walk::{self, Goal},
    world::{Capabilities, WorldGraph},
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
    let plan = settings.battle_plan;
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
        let mut settled = false;
        for _ in 0..32 {
            if obs.scene != Scene::Overworld || obs.location.is_none() {
                obs = clear_with_prompts(driver, "C19", plan, 80000)?.0;
                continue;
            }
            let before = tile(&obs)?;
            obs = driver.run(&[Segment {
                keys: 0,
                frames: 16,
            }])?;
            if obs.scene == Scene::Overworld && obs.location.is_some() && tile(&obs)? == before {
                settled = true;
                break;
            }
        }
        if !settled {
            return Err("Ice slide did not settle".into());
        }
    }
    Err(format!("Ice Path step limit at {:?}", obs.location).into())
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
