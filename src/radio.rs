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

fn travel(driver: &mut impl Driver, graph: &WorldGraph, name: &str) -> Result<Observation> {
    let dest = graph
        .map_by_name(name)
        .ok_or_else(|| format!("Missing map {name}"))?
        .key;
    graph
        .follow_route(driver, dest, &Capabilities::none(), &[], 24)
        .map_err(|e| format!("Heading to {name}: {e}").into())
}

fn has_key(obs: &Observation) -> Option<bool> {
    obs.pockets.as_ref()?.has_key_item(BASEMENT_KEY)
}

pub(crate) fn supported_start(obs: &Observation, id: &str, done: bool) -> bool {
    let name = match (id, done) {
        ("C16", false) => "MAHOGANY_GYM",
        ("C16", true) | ("C17", false) => "GOLDENROD_UNDERGROUND",
        ("C17", true) | ("C18", false) => WAREHOUSE,
        ("C18", true) => "RADIO_TOWER_5F",
        _ => return false,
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
    travel(driver, graph, "MAHOGANY_POKECENTER_1F")?;
    heal(driver, key("MAHOGANY_POKECENTER_1F")?)?;
    travel(driver, graph, "ROUTE_42")?;
    let gate = surf_leg_auto(
        driver,
        key("ROUTE_42")?,
        Goal::Tile(0, 8),
        &[(10, 5), (28, 9), (46, 7)],
        "C16",
        plan,
    )?;
    if walk::map_key(&gate) == Some(key("ROUTE_42")?) && at(&gate) == Some((0, 8)) {
        travel(driver, graph, "ROUTE_42_ECRUTEAK_GATE")?;
    } else if walk::map_key(&gate) != Some(key("ROUTE_42_ECRUTEAK_GATE")?) {
        return Err("Missed the Route 42 gate".into());
    }
    travel(driver, graph, "GOLDENROD_POKECENTER_1F")?;
    heal(driver, key("GOLDENROD_POKECENTER_1F")?)?;
    travel(driver, graph, "RADIO_TOWER_5F")?;
    let office = key("RADIO_TOWER_5F")?;
    leg(driver, office, Goal::Tile(0, 3), &[(0, 0), (12, 0)])?;
    let (after, _) = clear_with_prompts(driver, "C16", plan, 80000)?;
    if walk::map_key(&after) != Some(office) || has_key(&after) != Some(true) {
        return Err(format!("Basement Key not confirmed at {:?}", after.location).into());
    }
    travel(driver, graph, "GOLDENROD_UNDERGROUND")?;
    let underground = key("GOLDENROD_UNDERGROUND")?;
    let facing = face_up(driver, underground, 18, 7, &[(3, 2), (3, 34), (18, 6)])?;
    if has_key(&facing) != Some(true) {
        return Err("Cannot confirm Basement Key at the underground door".into());
    }
    driver.run(&press(A))?;
    Ok(clear_with_prompts(driver, "C16", plan, 10000)?.0)
}

const WAREHOUSE: &str = "GOLDENROD_UNDERGROUND_WAREHOUSE";
const SWITCHES: &str = "GOLDENROD_UNDERGROUND_SWITCH_ROOM_ENTRANCES";
const CARD_KEY: u8 = 0x7f;
const ORDER: [(u8, &str); 3] = [
    (2, "underground_switch_3"),
    (10, "underground_switch_2"),
    (16, "underground_switch_1"),
];

fn switches_at(obs: &Observation, enabled: usize) -> bool {
    flag(obs, "emergency_switch") == Some(false)
        && flag(obs, "used_card_key") == Some(false)
        && ORDER
            .iter()
            .enumerate()
            .all(|(i, (_, name))| flag(obs, name) == Some(i < enabled))
}

// The switch label and the confirmation cursor appear on different pages.
// Keep the label only for this interaction, at this exact switch.
fn flip(driver: &mut impl Driver, step: u8, x: u8, name: &str) -> Result<Observation> {
    use crate::{
        game::crystal_prompts::decide_crystal_prompt,
        prompt::{PromptAnswer, PromptContext, PromptDecision, PromptKind},
    };
    let emergency = step == 4;
    let milestone = if emergency { "C18" } else { "C17" };
    let mut recognized = false;
    driver.run(&press(A))?;
    let mut obs = driver.run(&[crate::protocol::Segment { keys: 0, frames: 2 }])?;
    for _ in 0..60 {
        if walk::map_key(&obs) != Some(key(SWITCHES)?)
            || at(&obs) != Some((x.into(), if emergency { 12 } else { 2 }))
            || obs.facing != Some(Facing::Up)
            || obs.scene != Scene::Scripted
            || flag(&obs, name) != Some(false)
            || flag(&obs, "got_card_key") != Some(emergency)
        {
            return Err(format!(
                "Lost switch context for {name}: {:?} {:?} {:?} {:?}",
                obs.scene,
                obs.facing,
                at(&obs),
                flag(&obs, name)
            )
            .into());
        }
        if let Some(lines) = obs.screen_text.as_deref() {
            recognized |= matches!(
                decide_crystal_prompt(&PromptContext {
                    milestone,
                    map: Some(SWITCHES),
                    step: Some(step),
                    screen_text: lines,
                    story: obs.story_facts.as_ref()
                }),
                PromptDecision::Answer {
                    kind: PromptKind::SwitchOrder,
                    answer: PromptAnswer::Yes,
                    ..
                }
            );
        }
        if let Some(menu) = &obs.menu {
            if !recognized
                || !menu.cursor_line.contains("\u{25b6}YES")
                || !switches_at(&obs, if emergency { 0 } else { usize::from(step - 1) })
            {
                return Err("Unrecognized switch question".into());
            }
            driver.run(&press(A))?;
            return Ok(clear_with_prompts(
                driver,
                milestone,
                MahoganySettings::default().battle_plan,
                10000,
            )?
            .0);
        }
        obs = driver.run(&press(crate::routine::B))?;
    }
    Err("Switch prompt timed out".into())
}
fn flag(obs: &Observation, name: &str) -> Option<bool> {
    obs.story_facts.as_ref()?.flag(name)
}

fn face_up(
    driver: &mut impl Driver,
    map: walk::MapKey,
    x: u8,
    y: u8,
    avoid: &[(u8, u8)],
) -> Result<Observation> {
    let near = leg(driver, map, Goal::Tile(x, y), avoid)?;
    let there = |o: &Observation| {
        walk::map_key(o) == Some(map)
            && at(o) == Some((x.into(), y.into()))
            && o.scene == Scene::Overworld
    };
    if !there(&near) {
        return Err(format!("Could not reach {x},{y} at {:?}", near.location).into());
    }
    let faced = walk::tap(driver, UP)?;
    if !there(&faced) || faced.facing != Some(Facing::Up) {
        return Err(format!("Could not face target at {x},{y}: {:?}", faced.location).into());
    }
    Ok(faced)
}

pub(crate) fn card_key(driver: &mut impl Driver, current: &Observation) -> Result<Observation> {
    let plan = MahoganySettings::default().battle_plan;
    let underground = key("GOLDENROD_UNDERGROUND")?;
    let switches = key(SWITCHES)?;
    if !switches_at(current, 0) {
        return Err("Expected the underground switches to be reset".into());
    }
    if flag(current, "got_card_key") != Some(false)
        || current
            .pockets
            .as_ref()
            .and_then(|p| p.has_key_item(CARD_KEY))
            != Some(false)
    {
        return Err("Expected a known empty Card Key slot".into());
    }
    let warehouse = key(WAREHOUSE)?;
    if at(current) == Some((18, 7)) {
        walk::tap(driver, UP)?;
        let (entered, _) = clear_with_prompts(driver, "C17", plan, 2000)?;
        if walk::map_key(&entered) != Some(underground)
            || !matches!(at(&entered), Some((21 | 22, 31)))
        {
            return Err(format!("Door did not open at {:?}", entered.location).into());
        }
    } else if !matches!(at(current), Some((21 | 22, 31))) {
        return Err(format!("Not at the basement door: {:?}", current.location).into());
    }
    leg(
        driver,
        underground,
        Goal::Tile(22, 27),
        &[(21, 31), (22, 31)],
    )?;
    let stairs = [(23, 3), (22, 10), (23, 10)];
    for (i, (x, name)) in ORDER.into_iter().enumerate() {
        let faced = face_up(driver, switches, x, 2, &stairs)?;
        if !switches_at(&faced, i) {
            return Err(format!("Expected {name} off").into());
        }
        let after = flip(driver, i as u8 + 1, x, name)?;
        if walk::map_key(&after) != Some(switches) || !switches_at(&after, i + 1) {
            return Err(format!("Could not confirm {name}").into());
        }
    }
    let arrival = leg(driver, switches, Goal::Tile(22, 10), &[(23, 3)])?;
    if walk::map_key(&arrival) != Some(warehouse) {
        return Err(format!("Missed warehouse at {:?}", arrival.location).into());
    }
    face_up(driver, warehouse, 12, 9, &[(2, 12), (3, 12), (17, 2)])?;
    driver.run(&press(A))?;
    let (after, _) = clear_with_prompts(driver, "C17", plan, 20000)?;
    if after
        .pockets
        .as_ref()
        .and_then(|p| p.has_key_item(CARD_KEY))
        != Some(true)
    {
        return Err("Card Key not confirmed".into());
    }
    Ok(after)
}

pub(crate) fn clear_tower(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
) -> Result<Observation> {
    let has_card =
        |o: &Observation| o.pockets.as_ref().and_then(|p| p.has_key_item(CARD_KEY)) == Some(true);
    if !has_card(current) || !switches_at(current, 0) {
        return Err("Expected the Card Key and reset warehouse switches".into());
    }
    let plan = MahoganySettings::default().battle_plan;
    let room = key(SWITCHES)?;
    travel(driver, graph, SWITCHES)?;
    let emergency = face_up(driver, room, 20, 12, &[(22, 10), (23, 10)])?;
    if !has_card(&emergency) || !switches_at(&emergency, 0) {
        return Err("Cannot confirm emergency switch state".into());
    }
    let opened = flip(driver, 4, 20, "emergency_switch")?;
    if flag(&opened, "emergency_switch") != Some(true) {
        return Err("Emergency switch not confirmed".into());
    }
    leg(driver, room, Goal::Tile(23, 3), &[(22, 10), (23, 10)])?;
    let under = key("GOLDENROD_UNDERGROUND")?;
    let exit = leg(driver, under, Goal::Tile(21, 30), &[(21, 31), (22, 31)])?;
    if walk::map_key(&exit) != Some(under) || at(&exit) != Some((21, 30)) {
        return Err("Missed the underground exit".into());
    }
    let mut outside = false;
    for _ in 0..3 {
        walk::tap(driver, crate::routine::DOWN)?;
        let (o, _) = clear_with_prompts(driver, "C18", plan, 2000)?;
        if walk::map_key(&o) != Some(under) {
            return Err("Exited wrong basement map".into());
        }
        if matches!(at(&o), Some((18, 6..=9))) {
            outside = true;
            break;
        }
        if !matches!(at(&o), Some((21, 30..=31))) {
            return Err(format!("Unexpected basement tile {:?}", at(&o)).into());
        }
    }
    if !outside {
        return Err("Still inside basement".into());
    }
    leg(driver, under, Goal::Tile(3, 2), &[(18, 6), (3, 34)])?;
    travel(driver, graph, "GOLDENROD_POKECENTER_1F")?;
    heal(driver, key("GOLDENROD_POKECENTER_1F")?)?;
    travel(driver, graph, "RADIO_TOWER_3F")?;
    let third = key("RADIO_TOWER_3F")?;
    let faced = face_up(driver, third, 14, 3, &[(0, 0), (7, 0), (17, 0)])?;
    if !has_card(&faced) || flag(&faced, "used_card_key") != Some(false) {
        return Err("Cannot confirm Card Key at slot".into());
    }
    driver.run(&press(A))?;
    let (after, _) = clear_with_prompts(driver, "C18", plan, 10000)?;
    if flag(&after, "used_card_key") != Some(true) {
        return Err("Card Key not used".into());
    }
    leg(driver, third, Goal::Tile(17, 0), &[(0, 0), (7, 0)])?;
    leg(
        driver,
        key("RADIO_TOWER_4F")?,
        Goal::Tile(12, 0),
        &[(0, 0), (9, 0), (17, 0)],
    )?;
    leg(
        driver,
        key("RADIO_TOWER_5F")?,
        Goal::Tile(16, 5),
        &[(0, 0), (12, 0)],
    )?;
    Ok(clear_with_prompts(driver, "C18", plan, 80000)?.0)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        story::Pockets,
        testkit::{Script, mon, overworld},
    };

    #[test]
    fn switch_label_only_authorizes_the_same_interaction() {
        use crate::{observation::Menu, routine::B, story::StoryFacts};
        let mut label = overworld(vec![], 0);
        label.game_id = Game::Crystal.id().into();
        let loc = label.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = key(SWITCHES).unwrap();
        (loc.x, loc.y) = (2, 2);
        label.scene = Scene::Scripted;
        label.facing = Some(Facing::Up);
        let name = "underground_switch_3";
        let mut facts = StoryFacts::default();
        for (_, switch) in ORDER {
            facts.flags.insert(switch.into(), false);
        }
        facts.flags.insert("used_card_key".into(), false);
        facts.flags.insert("emergency_switch".into(), false);
        facts.flags.insert("got_card_key".into(), false);
        label.story_facts = Some(facts);
        label.screen_text = Some(vec!["SWITCH".into()]);
        let mut cursor = label.clone();
        cursor.screen_text = None;
        cursor.menu = Some(Menu {
            cursor_line: "\u{25b6}YES".into(),
            current_item: 1,
            max_item: 2,
        });
        let mut done = label.clone();
        done.scene = Scene::Overworld;
        done.story_facts
            .as_mut()
            .unwrap()
            .flags
            .insert(name.into(), true);

        let run = |first: Observation, second: Observation| {
            let mut script = Script::new([label.clone(), first, second], done.clone());
            let result = flip(&mut script, 1, 2, name);
            (result.is_ok(), script.presses)
        };
        assert_eq!(run(label.clone(), cursor.clone()), (true, vec![A, B, A]));
        assert_eq!(run(cursor.clone(), cursor.clone()), (false, vec![A]));
        let mut no = cursor.clone();
        no.menu.as_mut().unwrap().cursor_line = "\u{25b6}NO".into();
        let mut interrupted = Script::new(
            [label.clone(), label.clone(), no, cursor.clone()],
            done.clone(),
        );
        assert!(flip(&mut interrupted, 1, 2, name).is_err());
        assert_eq!(interrupted.presses, [A, B]);
        assert!(switches_at(&label, 0));
        for state in [Some(true), None] {
            let mut partial = label.clone();
            let flags = &mut partial.story_facts.as_mut().unwrap().flags;
            let key = ORDER[1].1;
            if let Some(v) = state {
                flags.insert(key.into(), v);
            } else {
                flags.remove(key);
            }
            assert!(!switches_at(&partial, 0));
            let mut driver = Script::new([], done.clone());
            assert!(card_key(&mut driver, &partial).is_err());
            assert_eq!(driver.frames, 0);
        }
        for change in [
            |o: &mut Observation| o.facing = Some(Facing::Left),
            |o: &mut Observation| o.location.as_mut().unwrap().x += 1,
            |o: &mut Observation| o.location.as_mut().unwrap().map_id += 1,
            |o: &mut Observation| o.story_facts = None,
            |o: &mut Observation| o.scene = Scene::Battle,
            |o: &mut Observation| o.scene = Scene::Overworld,
            |o: &mut Observation| {
                o.story_facts
                    .as_mut()
                    .unwrap()
                    .flags
                    .insert("got_card_key".into(), true);
            },
        ] {
            let mut wrong = cursor.clone();
            change(&mut wrong);
            assert_eq!(run(label.clone(), wrong), (false, vec![A, B]));
        }
    }
    #[test]
    fn missing_surf_or_unknown_or_already_held_key_stops_before_travel() {
        let graph = WorldGraph::from_nodes(vec![]).unwrap();
        let mut obs = overworld(vec![], 0);
        obs.game_id = Game::Crystal.id().into();
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = key("MAHOGANY_GYM").unwrap();
        assert!(supported_start(&obs, "C16", false));
        assert!(!supported_start(&obs, "C16", true));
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
