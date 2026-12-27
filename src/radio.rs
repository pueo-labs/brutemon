//! Guided Crystal return to Goldenrod after Pryce.
use crate::{
    Result,
    errand::{leg, press},
    game::{Game, crystal_care::MOVE_SURF},
    goldenrod::clear_with_prompts,
    mahogany::{MahoganySettings, surf_leg_auto},
    observation::{Facing, Observation, Scene},
    olivine::find_move_knower,
    rod::{at, heal, key},
    routine::{A, Driver, UP},
    walk::{self, Goal},
    world::{Capabilities, WorldGraph},
};

const BASEMENT_KEY: u8 = 0x85;

fn has_key(obs: &Observation) -> Option<bool> {
    obs.pockets.as_ref()?.has_key_item(BASEMENT_KEY)
}

pub(crate) fn supported_start(obs: &Observation, done: bool) -> bool {
    let name = if done {
        "GOLDENROD_UNDERGROUND"
    } else {
        "MAHOGANY_GYM"
    };
    obs.game_id == Game::Crystal.id() && key(name).is_ok_and(|m| walk::map_key(obs) == Some(m))
}

pub(crate) fn open_basement(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
) -> Result<Observation> {
    if find_move_knower(current, MOVE_SURF).is_none() || has_key(current) != Some(false) {
        return Err("Expected a Surf user and a readable pocket without the Basement Key".into());
    }
    let plan = MahoganySettings::default().battle_plan;
    let travel = |d: &mut _, name: &str| -> Result<Observation> {
        let dest = graph
            .map_by_name(name)
            .ok_or_else(|| format!("Missing map {name}"))?
            .key;
        graph
            .follow_route(d, dest, &Capabilities::none(), &[], 24)
            .map_err(|e| format!("Heading to {name}: {e}").into())
    };
    travel(driver, "MAHOGANY_POKECENTER_1F")?;
    heal(driver, key("MAHOGANY_POKECENTER_1F")?)?;
    travel(driver, "ROUTE_42")?;
    let gate = surf_leg_auto(
        driver,
        key("ROUTE_42")?,
        Goal::Tile(0, 8),
        &[(10, 5), (28, 9), (46, 7)],
        "C16",
        plan,
    )?;
    if walk::map_key(&gate) == Some(key("ROUTE_42")?) && at(&gate) == Some((0, 8)) {
        travel(driver, "ROUTE_42_ECRUTEAK_GATE")?;
    } else if walk::map_key(&gate) != Some(key("ROUTE_42_ECRUTEAK_GATE")?) {
        return Err("Missed the Route 42 gate".into());
    }
    travel(driver, "GOLDENROD_POKECENTER_1F")?;
    heal(driver, key("GOLDENROD_POKECENTER_1F")?)?;
    travel(driver, "RADIO_TOWER_5F")?;
    let office = key("RADIO_TOWER_5F")?;
    leg(driver, office, Goal::Tile(0, 3), &[(0, 0), (12, 0)])?;
    let (after, _) = clear_with_prompts(driver, "C16", plan, 80000)?;
    if walk::map_key(&after) != Some(office) || has_key(&after) != Some(true) {
        return Err(format!("Basement Key not confirmed at {:?}", after.location).into());
    }
    travel(driver, "GOLDENROD_UNDERGROUND")?;
    let underground = key("GOLDENROD_UNDERGROUND")?;
    let near = leg(
        driver,
        underground,
        Goal::Tile(18, 7),
        &[(3, 2), (3, 34), (18, 6)],
    )?;
    if walk::map_key(&near) != Some(underground) || at(&near) != Some((18, 7)) {
        return Err("Missed underground door".into());
    }
    let facing = walk::tap(driver, UP)?;
    if walk::map_key(&facing) != Some(underground)
        || at(&facing) != Some((18, 7))
        || facing.scene != Scene::Overworld
        || facing.facing != Some(Facing::Up)
        || has_key(&facing) != Some(true)
    {
        return Err("Cannot confirm Basement Key at the underground door".into());
    }
    driver.run(&press(A))?;
    Ok(clear_with_prompts(driver, "C16", plan, 10000)?.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        story::Pockets,
        testkit::{Script, mon, overworld},
    };

    #[test]
    fn missing_surf_or_unknown_or_already_held_key_stops_before_travel() {
        let graph = WorldGraph::from_nodes(vec![]).unwrap();
        let mut obs = overworld(vec![], 0);
        obs.game_id = Game::Crystal.id().into();
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = key("MAHOGANY_GYM").unwrap();
        assert!(supported_start(&obs, false));
        assert!(!supported_start(&obs, true));
        for (items, expected) in [
            (None, None),
            (Some(vec![BASEMENT_KEY]), Some(true)),
            (Some(vec![]), Some(false)),
        ] {
            let mut swimmer = mon(160, [0, 0], 60);
            swimmer.moves.ids[0] = MOVE_SURF;
            obs.party = Some(if expected == Some(false) {
                vec![]
            } else {
                vec![swimmer]
            });
            obs.pockets = Some(Pockets {
                key_items: items,
                ..Default::default()
            });
            assert_eq!(has_key(&obs), expected);
            let mut driver = Script::new([], obs.clone());
            assert!(open_basement(&mut driver, &graph, &obs).is_err());
            assert_eq!(driver.frames, 0);
        }
    }
}
