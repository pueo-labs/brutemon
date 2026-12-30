//! Crystal C23. Cross Tohjo Falls and reach the southern badge checkpoint.
use crate::{
    Result, den,
    errand::{SCENE_BUDGET, clear, leg},
    game::crystal_care::{MOVE_SURF, MOVE_WATERFALL},
    hunt::TeamProof,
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

// Extra walking is opt-in. A populated field with an unread child cannot
// establish that we are still on the expected route with a usable lead.
fn recovery_check(o: &Observation, map: MapKey) -> Result<TeamProof> {
    let unread = o.unknown.keys().any(|field| {
        matches!(
            field.split(['.', '[']).next(),
            Some(
                "scene"
                    | "battle"
                    | "location"
                    | "travel"
                    | "menu"
                    | "party"
                    | "pockets"
                    | "story_facts"
                    | "player"
            )
        )
    });
    if unread
        || !den::verified(o, map, true)
        || !equipped(o)
        || o.menu.is_some()
        || o.travel != Some(Travel::OnFoot)
        || o.story_facts.as_ref().and_then(|f| f.indigo_fly_unlocked) != Some(false)
        || !o.party.as_ref().is_some_and(|team| {
            (1..=6).contains(&team.len())
                && !team[0].egg
                && team[0].hp > 0
                && team.iter().all(|m| {
                    m.egg
                        || ((1..=251).contains(&m.species_index)
                            && (1..=100).contains(&m.level)
                            && m.max_hp > 0
                            && m.hp <= m.max_hp)
                })
        })
    {
        return Err(format!("Cannot verify Route 26 recovery on {map:?}. Check the party, badges and position before continuing.").into());
    }
    TeamProof::read(o)
}

fn rest(driver: &mut impl Driver, start: &Observation, revisit: bool) -> Result<Observation> {
    let door = reach(
        driver,
        start,
        ROUTE_26,
        (15, 58),
        if revisit {
            &[(15, 57), (5, 71), (7, 5)]
        } else {
            &[(15, 57), (5, 71)]
        },
        Travel::OnFoot,
    )?;
    if revisit {
        recovery_check(&door, ROUTE_26)?;
    }
    let inside = exit(driver, &door, ROUTE_26, UP, HOUSE)?;
    let visitor = revisit
        .then(|| recovery_check(&inside, HOUSE))
        .transpose()?;
    let healed = talk(driver, HOUSE.to_walk_key(), (2, 4), UP, &[])?;
    check(&healed, HOUSE, inside.frame)?;
    if let Some(team) = visitor
        && (at(&healed) != Some((2, 4))
            || inside.player != healed.player
            || inside.pockets != healed.pockets
            || recovery_check(&healed, HOUSE)? != team)
    {
        return Err("Unconfirmed Route 26 rest house visit".into());
    }
    if !crate::rod::fully_healed(&healed) {
        return Err("Route 26 house did not heal the party".into());
    }
    let mat = reach(driver, &healed, HOUSE, (2, 7), &[(3, 7)], Travel::OnFoot)?;
    if revisit {
        recovery_check(&mat, HOUSE)?;
    }
    exit(driver, &mat, HOUSE, DOWN, ROUTE_26)
}

fn gate_door(driver: &mut impl Driver, north: &Observation) -> Result<Observation> {
    reach(
        driver,
        north,
        ROUTE_26,
        (7, 6),
        &[(15, 57), (5, 71), (7, 5)],
        Travel::OnFoot,
    )
}

// Take at most one detour. The return trip can itself trigger encounters.
// Check the actual party on return instead of assuming a healed gate arrival.
fn recover_once(driver: &mut impl Driver, door: Observation, before: u64) -> Result<Observation> {
    check(&door, ROUTE_26, before)?;
    recovery_check(&door, ROUTE_26)?;
    if at(&door) != Some((7, 6)) {
        return Err("Expected Route 26 badge gate approach".into());
    }
    if crate::rod::fully_healed(&door) {
        return Ok(door);
    }
    let north = rest(driver, &door, true)?;
    recovery_check(&north, ROUTE_26)?;
    let returned = gate_door(driver, &north)?;
    recovery_check(&returned, ROUTE_26)?;
    Ok(returned)
}

pub(crate) fn cross(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
    recover: bool,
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
    let north = rest(driver, &south, false)?;
    let mut door = gate_door(driver, &north)?;
    if recover {
        door = recover_once(driver, door, north.frame)?;
    }
    let gate = exit(driver, &door, ROUTE_26, UP, GATE)?;
    if recover {
        recovery_check(&gate, GATE)?;
    }
    Ok(gate)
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

    fn stop(frame: u64, map: MapKey, tile: Tile) -> Observation {
        let mut o = prepared();
        o.frame = frame;
        o.travel = Some(Travel::OnFoot);
        let location = o.location.as_mut().unwrap();
        (location.map_group, location.map_id) = map.to_walk_key();
        (location.x, location.y) = tile;
        o.story_facts.as_mut().unwrap().indigo_fly_unlocked = Some(false);
        o.player = Some(crate::observation::Player {
            name: "Test".into(),
            trainer_id: 12,
            money: 100,
            badges: u8::MAX,
        });
        for mon in o.party.as_mut().unwrap() {
            mon.nickname = mon.species.clone();
            mon.held_item = Some(0);
        }
        o
    }

    #[test]
    fn recovery_takes_no_input_for_healthy_or_unsafe_starts() {
        let healthy = stop(10, ROUTE_26, (7, 6));
        let mut driver = Script::new([], healthy.clone());
        let mut low_pp = healthy.clone();
        low_pp.party.as_mut().unwrap()[0].moves.pp[0] = 0;
        assert_eq!(recover_once(&mut driver, low_pp, 9).unwrap().frame, 10);
        for change in [
            |o: &mut Observation| o.frame = 9,
            |o: &mut Observation| o.location.as_mut().unwrap().x += 1,
            |o: &mut Observation| o.travel = Some(Travel::Surf),
            |o: &mut Observation| o.story_facts.as_mut().unwrap().indigo_fly_unlocked = Some(true),
            |o: &mut Observation| o.party.as_mut().unwrap()[0].hp = 0,
            |o: &mut Observation| o.party.as_mut().unwrap()[1].hp = 21,
            |o: &mut Observation| o.party.as_mut().unwrap()[1].moves.ids[0] = 0,
            |o: &mut Observation| o.player = None,
            |o: &mut Observation| {
                o.unknown.insert("party[1].hp".into(), "torn".into());
            },
        ] {
            let mut o = healthy.clone();
            o.party.as_mut().unwrap()[0].hp = 10;
            change(&mut o);
            assert!(recover_once(&mut driver, o, 9).is_err());
        }
        assert_eq!(driver.frames, 0);
    }

    #[test]
    fn a_statused_reserve_triggers_just_one_revisit_even_if_hurt_again() {
        let mut door = stop(1, ROUTE_26, (7, 6));
        door.party.as_mut().unwrap()[1].status = 8;
        let mut path = vec![stop(2, ROUTE_26, (15, 58))];
        path.extend((3..=5).map(|f| stop(f, HOUSE, (2, 7))));
        path.extend((6..=10).map(|f| stop(f, HOUSE, (2, 4))));
        for o in &mut path[..8] {
            o.party.as_mut().unwrap()[1].status = 8;
        }
        path.push(stop(11, HOUSE, (2, 7)));
        path.extend((12..=14).map(|f| stop(f, ROUTE_26, (15, 58))));
        let mut returned = stop(15, ROUTE_26, (7, 6));
        returned.party.as_mut().unwrap()[0].hp = 14;
        path.push(returned.clone());
        let mut driver = Script::new(path.clone(), returned.clone());
        let result = recover_once(&mut driver, door.clone(), 0).unwrap();
        assert_eq!(result.frame, 15);
        assert_eq!(driver.presses, [UP, crate::routine::A]);
        assert!(driver.next.is_empty());

        // A dialog ending at the right tile does not establish that healing succeeded.
        for change in [
            |o: &mut Observation| o.party.as_mut().unwrap()[1].status = 8,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].nickname = Some("Other".into()),
            |o: &mut Observation| o.player.as_mut().unwrap().money = 0,
            |o: &mut Observation| o.pockets.as_mut().unwrap().items = Some(vec![]),
        ] {
            let mut wrong = path.clone();
            change(&mut wrong[8]);
            let mut driver = Script::new(wrong, returned.clone());
            assert!(recover_once(&mut driver, door.clone(), 0).is_err());
            assert_eq!(driver.next.front().unwrap().frame, 11);
        }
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
            assert!(cross(&mut script, &graph, &obs, false).is_err());
            assert_eq!(script.frames, 0);
        }
    }
}
