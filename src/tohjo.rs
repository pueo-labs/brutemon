//! Crystal C23. Cross Tohjo Falls and reach the southern badge checkpoint.
use crate::{
    Result, den,
    errand::{SCENE_BUDGET, clear, leg},
    game::crystal_care::{MOVE_SURF, MOVE_WATERFALL},
    league::{check, exit},
    mahogany::{MahoganySettings, surf_leg_auto},
    observation::{AREA_WATER, Facing, Observation, Travel},
    olivine::find_move_knower,
    rod::{at, talk},
    routine::{DOWN, Driver, RIGHT, UP},
    walk::{self, Goal},
    world::{MapKey, TileKind, WorldGraph},
};

const HOME: MapKey = MapKey::new(24, 4);
const ROUTE_27: MapKey = MapKey::new(24, 2);
const FALLS: MapKey = MapKey::new(3, 83);
const ROUTE_26: MapKey = MapKey::new(24, 1);
const HOUSE: MapKey = MapKey::new(24, 10);
const GATE: MapKey = MapKey::new(23, 13);
type Tile = (u8, u8);

fn equipped(obs: &Observation) -> bool {
    obs.pockets.as_ref().and_then(|p| p.tm_hm_count(57)) == Some(1)
        && obs
            .story_facts
            .as_ref()
            .and_then(|f| f.flag("got_hm07_waterfall"))
            == Some(true)
        && find_move_knower(obs, MOVE_SURF).is_some()
        && find_move_knower(obs, MOVE_WATERFALL).is_some()
}

fn reach(
    driver: &mut impl Driver,
    start: &Observation,
    map: MapKey,
    goal: Tile,
    avoid: &[Tile],
    travel: Travel,
) -> Result<Observation> {
    if !den::verified(start, map, true) || !equipped(start) {
        return Err(format!("Lost field moves or progress on {map:?}").into());
    }
    let tile = Goal::Tile(goal.0, goal.1);
    let after = if map == ROUTE_26 || map == HOUSE {
        leg(driver, map.to_walk_key(), tile, avoid)?
    } else {
        surf_leg_auto(
            driver,
            map.to_walk_key(),
            tile,
            avoid,
            "C23",
            MahoganySettings::default().battle_plan,
        )?
    };
    check(&after, map, start.frame)?;
    if at(&after) != Some((i32::from(goal.0), i32::from(goal.1))) || after.travel != Some(travel) {
        return Err(format!(
            "Missed {goal:?} on {map:?} at {:?} {:?}",
            after.location, after.travel
        )
        .into());
    }
    Ok(after)
}

fn climb(driver: &mut impl Driver, graph: &WorldGraph, start: &Observation) -> Result<Observation> {
    // The live area marks a waterfall as water. Confirm the actual cascade
    // against the ROM and the live facing before answering its prompt.
    let floor = graph.map(FALLS).ok_or("Missing Tohjo Falls map")?;
    if !(8..=11).all(|y| floor.tile_at(11, y) == Some(TileKind::Waterfall))
        || floor.tile_at(11, 7) != Some(TileKind::Water)
        || floor.tile_at(11, 12) != Some(TileKind::Water)
    {
        return Err("Unverified western Tohjo Falls cascade".into());
    }
    let mut foot = reach(
        driver,
        start,
        FALLS,
        (11, 12),
        &[(13, 15), (11, 11)],
        Travel::Surf,
    )?;
    if foot.facing != Some(Facing::Up) {
        let turned = walk::tap(driver, UP)?;
        if turned.frame <= foot.frame {
            return Err("Stale Waterfall turn".into());
        }
        foot = clear(driver, SCENE_BUDGET)?;
        check(&foot, FALLS, turned.frame)?;
    }
    if at(&foot) != Some((11, 12))
        || foot.travel != Some(Travel::Surf)
        || foot.facing != Some(Facing::Up)
        || foot.ahead() != Some(AREA_WATER)
        || !equipped(&foot)
    {
        return Err("Cannot confirm Waterfall approach".into());
    }
    let used = crate::field_prompt::activate(driver, FALLS, foot.frame, "WATERFALL")?;
    check(&used, FALLS, foot.frame)?;
    if at(&used) != Some((11, 7)) || used.travel != Some(Travel::Surf) {
        return Err(format!("Waterfall climb unconfirmed at {:?}", used.location).into());
    }
    // Stepping south on the eastern waterfall carries the player down.
    let crest = reach(driver, &used, FALLS, (21, 5), &[(11, 8)], Travel::Surf)?;
    let pool = reach(driver, &crest, FALLS, (21, 10), &[(11, 8)], Travel::Surf)?;
    let mat = reach(driver, &pool, FALLS, (25, 15), &[(13, 15)], Travel::OnFoot)?;
    exit(driver, &mat, FALLS, DOWN, ROUTE_27)
}

fn rest(driver: &mut impl Driver, south: &Observation) -> Result<Observation> {
    let door = reach(
        driver,
        south,
        ROUTE_26,
        (15, 58),
        &[(15, 57), (5, 71)],
        Travel::OnFoot,
    )?;
    let inside = exit(driver, &door, ROUTE_26, UP, HOUSE)?;
    let healed = talk(driver, HOUSE.to_walk_key(), (2, 4), UP, &[])?;
    check(&healed, HOUSE, inside.frame)?;
    if !crate::rod::fully_healed(&healed) {
        return Err("Route 26 house did not heal the party".into());
    }
    let mat = reach(driver, &healed, HOUSE, (2, 7), &[(3, 7)], Travel::OnFoot)?;
    exit(driver, &mat, HOUSE, DOWN, ROUTE_26)
}

pub(crate) fn cross(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
) -> Result<Observation> {
    let edge = reach(
        driver,
        current,
        HOME,
        (19, 8),
        &[(6, 3), (13, 5), (3, 11), (11, 13)],
        Travel::Surf,
    )?;
    let west = exit(driver, &edge, HOME, RIGHT, ROUTE_27)?;
    let entry = reach(
        driver,
        &west,
        ROUTE_27,
        (26, 6),
        &[(26, 5), (33, 7), (36, 5)],
        Travel::OnFoot,
    )?;
    let cave = exit(driver, &entry, ROUTE_27, UP, FALLS)?;
    let east = climb(driver, graph, &cave)?;
    let bridge = reach(
        driver,
        &east,
        ROUTE_27,
        (79, 11),
        &[(36, 5), (26, 5), (33, 7), (66, 14)],
        Travel::OnFoot,
    )?;
    let south = exit(driver, &bridge, ROUTE_27, RIGHT, ROUTE_26)?;
    let north = rest(driver, &south)?;
    let door = reach(
        driver,
        &north,
        ROUTE_26,
        (7, 6),
        &[(15, 57), (5, 71), (7, 5)],
        Travel::OnFoot,
    )?;
    exit(driver, &door, ROUTE_26, UP, GATE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        observation::ItemCount,
        story::{Pockets, StoryFacts},
        testkit::{Script, mon, overworld},
    };

    fn prepared() -> Observation {
        let mut surfer = mon(98, [0, 0], 20);
        surfer.moves.ids[0] = MOVE_SURF;
        let mut climber = mon(60, [0, 0], 20);
        climber.moves.ids[0] = MOVE_WATERFALL;
        let mut obs = overworld(vec![surfer, climber], 0);
        obs.game_id = crate::game::Game::Crystal.id().into();
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = HOME.to_walk_key();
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
        for name in ["beat_clair", "got_hm06_whirlpool", "got_hm07_waterfall"] {
            facts.flags.insert(name.into(), true);
        }
        facts.flags.insert("dragon_quiz_wrong".into(), false);
        obs.story_facts = Some(facts);
        obs
    }

    #[test]
    fn missing_field_moves_or_badges_stop_before_travel() {
        let graph = WorldGraph::from_nodes(vec![]).unwrap();
        assert!(equipped(&prepared()));
        assert!(den::verified(&prepared(), HOME, true));
        for change in [
            |o: &mut Observation| o.party.as_mut().unwrap()[0].moves.ids[0] = 0,
            |o: &mut Observation| o.party.as_mut().unwrap()[1].egg = true,
            |o: &mut Observation| o.story_facts.as_mut().unwrap().johto_badges = Some(0x7f),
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
            let mut obs = prepared();
            change(&mut obs);
            let mut script = Script::new([], obs.clone());
            assert!(cross(&mut script, &graph, &obs).is_err());
            assert_eq!(script.frames, 0);
        }
    }
}
