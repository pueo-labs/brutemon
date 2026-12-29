//! C23 from the Route 26 badge check through Victory Road to Indigo.
use crate::{
    Result, den,
    errand::{SCENE_BUDGET, leg, through},
    goldenrod::clear_with_prompts,
    mahogany::MahoganySettings,
    observation::{Observation, Travel},
    rod::{at, talk},
    routine::{Driver, UP},
    walk::{self, Goal},
    world::{MapKey, TileKind, WorldGraph},
};

const GATE: MapKey = MapKey::new(23, 13);
const ROAD: MapKey = MapKey::new(3, 91);
const PLATEAU: MapKey = MapKey::new(16, 1);
pub(crate) const CENTER: MapKey = MapKey::new(16, 2);

pub(crate) fn wild_on_road(obs: &Observation) -> bool {
    obs.scene == crate::observation::Scene::Battle
        && obs.game_id == crate::game::Game::Crystal.id()
        && walk::map_key(obs) == Some(ROAD.to_walk_key())
        && !obs.unknown.contains_key("location")
        && !obs.unknown.contains_key("battle")
        && obs
            .battle
            .as_ref()
            .is_some_and(|b| b.kind == crate::observation::BattleKind::Wild)
}

fn check(obs: &Observation, map: MapKey) -> Result<()> {
    let unlocked = map == PLATEAU || map == CENTER;
    if !den::verified(obs, map, true)
        || obs.travel != Some(Travel::OnFoot)
        || obs.story_facts.as_ref().and_then(|f| f.indigo_fly_unlocked) != Some(unlocked)
    {
        return Err(format!("Expected {map:?} with eight badges and Indigo unlock {unlocked}, got {:?}, unlock {:?}", obs.location, obs.story_facts.as_ref().and_then(|f| f.indigo_fly_unlocked)).into());
    }
    Ok(())
}

fn require(obs: &Observation, before: u64, map: MapKey, tile: (u8, u8)) -> Result<()> {
    check(obs, map)?;
    if obs.frame <= before || at(obs) != Some((i32::from(tile.0), i32::from(tile.1))) {
        return Err(format!(
            "Expected fresh Victory Road position {tile:?} on {map:?}, got {:?}",
            obs.location
        )
        .into());
    }
    Ok(())
}

fn clear(driver: &mut impl Driver) -> Result<Observation> {
    Ok(clear_with_prompts(
        driver,
        "C23",
        MahoganySettings::default().battle_plan,
        SCENE_BUDGET,
    )?
    .0)
}

fn north(
    driver: &mut impl Driver,
    approach: &Observation,
    landing: (u8, u8),
) -> Result<Observation> {
    let mut frame = approach.frame;
    for _ in 0..4 {
        walk::tap(driver, UP)?;
        let obs = clear(driver)?;
        check(&obs, ROAD)?;
        if obs.frame <= frame {
            return Err("Stale Victory Road step".into());
        }
        if at(&obs) != at(approach) {
            require(&obs, frame, ROAD, landing)?;
            return Ok(obs);
        }
        frame = obs.frame;
    }
    Err("Could not step north on Victory Road".into())
}

// Stay away from every staircase until the approach tile has been read.
// The two ladder pairs connect different floors of a single grouped map.
fn climb(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    mut obs: Observation,
) -> Result<Observation> {
    let node = graph.map(ROAD).ok_or("Missing Victory Road")?;
    let mut avoid: Vec<_> = node.warps.iter().map(|w| (w.x, w.y)).collect();
    for y in 0..node.tile_height() {
        for x in 0..node.tile_width() {
            if matches!(node.tile_at(x, y), Some(TileKind::Ledge(_) | TileKind::Pit)) {
                avoid.push((x, y));
            }
        }
    }
    for (id, landing) in [(2, (1, 35)), (4, (13, 17))] {
        let warp = node.warp_by_id(id).ok_or("Missing Victory Road ladder")?;
        if warp.dest_map != ROAD || warp.dest_xy != Some(landing) {
            return Err("Unexpected Victory Road ladder".into());
        }
        let below = (warp.x, warp.y.checked_add(1).ok_or("Bad ladder position")?);
        let approach = leg(
            driver,
            ROAD.to_walk_key(),
            Goal::Tile(below.0, below.1),
            &avoid,
        )?;
        require(&approach, obs.frame, ROAD, below)?;
        obs = north(driver, &approach, landing)?;
    }

    // The rival intercepts both lanes at y=8. Resolve the challenge on the
    // road before approaching the cave mouth, never route back on blackout.
    let approach = leg(driver, ROAD.to_walk_key(), Goal::Tile(13, 9), &avoid)?;
    require(&approach, obs.frame, ROAD, (13, 9))?;
    obs = north(driver, &approach, (13, 8))?;
    let exit = leg(driver, ROAD.to_walk_key(), Goal::Tile(13, 6), &avoid)?;
    require(&exit, obs.frame, ROAD, (13, 6))?;
    through(driver, ROAD.to_walk_key(), UP)?;
    let outside = clear(driver)?;
    require(&outside, exit.frame, PLATEAU, (9, 13))?;
    Ok(outside)
}

pub(crate) fn reach(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
) -> Result<Observation> {
    check(current, GATE)?;
    if !matches!(at(current), Some((9 | 10, 12..=17))) {
        return Err("Expected southern Victory Road Gate entrance".into());
    }
    // The guard checks badges in the eastern lane at (10,11).
    let inspected = leg(driver, GATE.to_walk_key(), Goal::Tile(10, 10), &[(9, 11)])?;
    require(&inspected, current.frame, GATE, (10, 10))?;
    let gate = leg(driver, GATE.to_walk_key(), Goal::Tile(9, 1), &[])?;
    require(&gate, inspected.frame, GATE, (9, 1))?;
    through(driver, GATE.to_walk_key(), UP)?;
    let entrance = clear(driver)?;
    require(&entrance, gate.frame, ROAD, (9, 67))?;
    let outside = climb(driver, graph, entrance)?;
    let door = leg(driver, PLATEAU.to_walk_key(), Goal::Tile(9, 6), &[])?;
    require(&door, outside.frame, PLATEAU, (9, 6))?;
    through(driver, PLATEAU.to_walk_key(), UP)?;
    let inside = clear(driver)?;
    require(&inside, door.frame, CENTER, (5, 13))?;
    // Indigo has a combined Mart and Center, with a lower counter.
    let healed = talk(
        driver,
        CENTER.to_walk_key(),
        (3, 9),
        UP,
        &["Shall we heal your"],
    )?;
    require(&healed, inside.frame, CENTER, (3, 9))?;
    if !crate::rod::fully_healed(&healed) {
        return Err("Indigo healing not confirmed".into());
    }
    Ok(healed)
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

    #[test]
    fn victory_requires_shrine_proof_and_the_expected_indigo_bit() {
        let mut obs = overworld(vec![mon(157, [0; 2], 20)], 0);
        obs.game_id = Game::Crystal.id().into();
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = ROAD.to_walk_key();
        obs.travel = Some(Travel::OnFoot);
        obs.pockets = Some(Pockets {
            tm_hms: Some(vec![ItemCount { item: 56, count: 1 }]),
            ..Default::default()
        });
        let mut facts = StoryFacts {
            johto_badges: Some(u8::MAX),
            indigo_fly_unlocked: Some(false),
            ..Default::default()
        };
        facts.flags.insert("beat_clair".into(), true);
        facts.flags.insert("got_hm06_whirlpool".into(), true);
        facts.flags.insert("dragon_quiz_wrong".into(), false);
        obs.story_facts = Some(facts);
        check(&obs, ROAD).unwrap();
        for flag in ["beat_clair", "got_hm06_whirlpool", "dragon_quiz_wrong"] {
            let mut missing = obs.clone();
            missing.story_facts.as_mut().unwrap().flags.remove(flag);
            assert!(check(&missing, ROAD).is_err());
        }
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = CENTER.to_walk_key();
        assert!(check(&obs, CENTER).is_err());
        obs.story_facts.as_mut().unwrap().indigo_fly_unlocked = Some(true);
        check(&obs, CENTER).unwrap();
    }

    #[test]
    fn conserve_only_in_identified_wild_road_battles() {
        use crate::observation::BattleKind;
        let base = overworld(vec![mon(157, [0; 2], 20)], 0);
        let mut o = crate::testkit::battle(&base, mon(42, [0; 2], 20), &[]);
        o.game_id = crate::game::Game::Crystal.id().into();
        let l = o.location.as_mut().unwrap();
        l.map_group = Some(3);
        l.map_id = 91;
        assert!(wild_on_road(&o));
        o.battle.as_mut().unwrap().kind = BattleKind::Trainer;
        assert!(!wild_on_road(&o));
        o.battle.as_mut().unwrap().kind = BattleKind::Wild;
        o.unknown.insert("location".into(), "changing".into());
        assert!(!wild_on_road(&o));
        o.unknown.clear();
        o.location.as_mut().unwrap().map_id = 90;
        assert!(!wild_on_road(&o));
    }

    #[test]
    fn indigo_requires_a_healed_non_egg() {
        let mut obs = overworld(vec![mon(157, [0; 2], 20)], 0);
        assert!(crate::rod::fully_healed(&obs));
        obs.party.as_mut().unwrap()[0].egg = true;
        assert!(!crate::rod::fully_healed(&obs));
        obs.party.as_mut().unwrap()[0].egg = false;
        obs.party.as_mut().unwrap()[0].status = 1;
        assert!(!crate::rod::fully_healed(&obs));
    }
}
