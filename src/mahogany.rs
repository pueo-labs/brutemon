//! Live Crystal 1.1 Episode 5: Route 42 -> Mahogany -> Lake of Rage Red
//! Gyarados & Lance (`C13`) -> Mahogany Mart secret stairs & Team Rocket
//! Hideout (`C14`, `HM06 Whirlpool`) -> Mahogany Gym ice puzzle & Pryce
//! Glacier Badge (`C15`, Badge #7).
//!
//! Reuses `WorldGraph::follow_route` (#161), `olivine::plan_surf`,
//! `care::run_fixed_encounter` and `crystal_care::red_gyarados_encounter`
//! (#164), `goldenrod::clear_with_prompts` and `decide_crystal_prompt` (#162),
//! `puzzle::solve_ice_walk` (#165), `StoryFacts` / `CRYSTAL_CAMPAIGN` (#160,
//! #166), and `BattlePlan` (#149, #163). Writes nothing to memory.

use crate::{
    Result,
    campaign::{MilestoneStatus, evaluate_campaign},
    care::{EncounterGoal, EncounterReport, run_fixed_encounter},
    errand::{describe, leg, press},
    game::{
        Game, crystal_campaign::CRYSTAL_CAMPAIGN, crystal_care::red_gyarados_encounter,
        crystal_facts::JOHTO_BADGE_GLACIER,
    },
    goldenrod::clear_with_prompts,
    hunt::{self, MenuMove},
    observation::{AREA_BORDER, AREA_WATER, BattleKind, Facing, Observation, Scene, Travel},
    olivine::plan_surf,
    protocol::Segment,
    puzzle,
    rod::{at, heal, key, lead_level},
    routine::{A, B, BattlePlan, DOWN, Driver, LEFT, RIGHT, Returns, UP, fight_with_plan},
    search::SearchDriver,
    walk::{self, Goal, MapKey},
    world::{Capabilities, Direction as WorldDir, MapKey as WorldMapKey, WorldGraph},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const BATTLE_BUDGET: u64 = 80_000;
const PROMPT_BUDGET: u64 = 60_000;
const SURF_LEG_BUDGET: u64 = 90_000;
const MAX_SURF_STEPS: u32 = 400;
const SURF_REFUSE_AFTER: u8 = 3;
const SURF_STALL_LIMIT: u32 = 40;

/// Settings controlling Episode 5 progression from Olivine Gym through Pryce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MahoganySettings {
    /// Maximum attempts against Red Gyarados from `before-red-gyarados`.
    pub gyarados_max_attempts: u32,
    /// Maximum attempts against Pryce before giving up.
    pub max_gym_tries: u8,
    /// Stop after `C13` if true (for staged debugging).
    pub stop_after_c13: bool,
    /// Stop after `C14` if true (for staged debugging).
    pub stop_after_c14: bool,
    /// Battle plan used for Red Gyarados, Team Rocket Hideout, and Pryce.
    pub battle_plan: BattlePlan,
}

impl Default for MahoganySettings {
    fn default() -> Self {
        Self {
            gyarados_max_attempts: 3,
            max_gym_tries: 5,
            stop_after_c13: false,
            stop_after_c14: false,
            battle_plan: BattlePlan {
                use_cures: true,
                use_heals: true,
                learn_better_moves: true,
                ..BattlePlan::SMOKESCREEN
            },
        }
    }
}

/// Summary of a live Episode 5 run (`C13..C15`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Episode5Report {
    pub final_map: Option<String>,
    pub lead_level: Option<u8>,
    pub lance_agreed_to_help: bool,
    pub rocket_password_1: bool,
    pub rocket_password_2: bool,
    pub rocket_b3f_office_open: bool,
    pub rocket_murkrow_password: bool,
    pub rocket_b2f_door_open: bool,
    pub cleared_rocket_hideout: bool,
    pub got_hm06_whirlpool: bool,
    pub glacier_badge: bool,
    pub c13_status: MilestoneStatus,
    pub c14_status: MilestoneStatus,
    pub c15_status: MilestoneStatus,
    pub gyarados_report: Option<EncounterReport>,
    pub c13_prompt_rules: Vec<String>,
    pub c14_prompt_rules: Vec<String>,
    pub ice_slides: usize,
    pub pryce_attempts: u8,
    pub pryce_checkpoint_id: Option<String>,
    pub blocker_note: Option<String>,
}

struct Maps {
    route_42: WorldMapKey,
    mahogany: WorldMapKey,
    center: WorldMapKey,
    mart: WorldMapKey,
    lake_of_rage: WorldMapKey,
    b1f: WorldMapKey,
    b2f: WorldMapKey,
    b3f: WorldMapKey,
    gym: WorldMapKey,
}

impl Maps {
    fn new() -> Result<Self> {
        let mk = |name: &str| {
            key(name)
                .and_then(|k| WorldMapKey::from_walk_key(k).ok_or_else(|| "ungrouped map".into()))
        };
        Ok(Self {
            route_42: mk("ROUTE_42")?,
            mahogany: mk("MAHOGANY_TOWN")?,
            center: mk("MAHOGANY_POKECENTER_1F")?,
            mart: mk("MAHOGANY_MART_1F")?,
            lake_of_rage: mk("LAKE_OF_RAGE")?,
            b1f: mk("TEAM_ROCKET_BASE_B1F")?,
            b2f: mk("TEAM_ROCKET_BASE_B2F")?,
            b3f: mk("TEAM_ROCKET_BASE_B3F")?,
            gym: mk("MAHOGANY_GYM")?,
        })
    }
}

fn flag(observation: &Observation, name: &str) -> Option<bool> {
    observation
        .story_facts
        .as_ref()
        .and_then(|facts| facts.flag(name))
}

/// Whether `StoryFacts` records `lance_agreed_to_help`, when read.
pub fn has_lance_agreed(observation: &Observation) -> Option<bool> {
    flag(observation, "lance_agreed_to_help")
}

/// Whether `StoryFacts` records `cleared_rocket_hideout`, when read.
pub fn has_cleared_rocket_hideout(observation: &Observation) -> Option<bool> {
    flag(observation, "cleared_rocket_hideout")
}

/// Whether `StoryFacts` records `got_hm06_whirlpool`, when read.
pub fn has_hm06_whirlpool(observation: &Observation) -> Option<bool> {
    flag(observation, "got_hm06_whirlpool")
}

/// Whether the player holds Johto badge bit 6 (Glacier Badge), when read.
pub fn has_glacier_badge(observation: &Observation) -> Option<bool> {
    observation
        .story_facts
        .as_ref()
        .and_then(|facts| facts.johto_badges)
        .or_else(|| observation.player.as_ref().map(|p| p.badges))
        .map(|badges| badges & JOHTO_BADGE_GLACIER != 0)
}

/// Evaluate `C13..C15` against `CRYSTAL_CAMPAIGN`.
pub fn evaluate_episode5(observation: &Observation) -> Option<[MilestoneStatus; 3]> {
    let facts = observation.story_facts.as_ref()?;
    let eval = evaluate_campaign(CRYSTAL_CAMPAIGN, facts);
    Some([
        eval.statuses["C13"],
        eval.statuses["C14"],
        eval.statuses["C15"],
    ])
}

/// Compute the Mahogany Gym ice-slide input plan from `start` toward Pryce
/// (`(5, 4)`, `(4, 3)`, or `(6, 3)`) using `puzzle::solve_ice_walk`.
pub fn mahogany_gym_ice_plan(graph: &WorldGraph, start: (u8, u8)) -> Result<Vec<WorldDir>> {
    let gym = key("MAHOGANY_GYM")
        .and_then(|k| WorldMapKey::from_walk_key(k).ok_or_else(|| "ungrouped map".into()))?;
    let node = graph
        .map(gym)
        .ok_or("MAHOGANY_GYM missing from WorldGraph")?;
    let mut blocked = BTreeSet::new();
    // Pryce (5, 3) and the static Gym trainers/guide from Crystal 1.1 ROM.
    for tile in [(5, 3), (4, 6), (0, 17), (9, 17), (5, 9), (2, 4), (7, 15)] {
        blocked.insert(tile);
    }
    puzzle::solve_ice_walk(
        node,
        start,
        &[(5, 4), (4, 3), (6, 3)],
        &Capabilities::none(),
        &blocked,
        false,
    )
    .ok_or_else(|| format!("No ice-slide solution in MAHOGANY_GYM from {start:?}").into())
}

fn cell(area: &[String], x: i32, y: i32) -> u8 {
    let (col, row) = (x + AREA_BORDER, y + AREA_BORDER);
    if col < 0 || row < 0 {
        return b'#';
    }
    area.get(row as usize)
        .and_then(|line| line.as_bytes().get(col as usize))
        .copied()
        .unwrap_or(b'#')
}

fn dir_delta(direction: u8) -> (i32, i32) {
    match direction {
        UP => (0, -1),
        DOWN => (0, 1),
        LEFT => (-1, 0),
        _ => (1, 0),
    }
}

fn world_dir_key(dir: WorldDir) -> u8 {
    match dir {
        WorldDir::North => UP,
        WorldDir::South => DOWN,
        WorldDir::West => LEFT,
        WorldDir::East => RIGHT,
    }
}

fn shows_shiny_wild(observation: &Observation) -> bool {
    observation
        .battle
        .as_ref()
        .is_some_and(|b| b.kind == BattleKind::Wild && b.opponent.shiny == Some(true))
}

fn flee_wild(driver: &mut impl Driver, budget: u64) -> Result<Observation> {
    let limit = driver.frames().saturating_add(budget);
    let mut obs = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    let mut confirmed = 0u8;
    while obs.scene == Scene::Battle || obs.scene == Scene::Unknown {
        if driver.frames() >= limit || confirmed >= 4 {
            break;
        }
        let cursor = obs.menu.as_ref().map(|m| m.cursor_line.as_str());
        let keys = match hunt::flee_menu(cursor) {
            MenuMove::Down => DOWN,
            MenuMove::Right => RIGHT,
            MenuMove::Confirm => {
                confirmed += 1;
                A
            }
            MenuMove::Advance => B,
        };
        obs = driver.run(&press(keys))?;
    }
    Ok(obs)
}

fn answer_surf_prompt(driver: &mut impl Driver, budget: u64) -> Result<Observation> {
    let limit = driver.frames().saturating_add(budget);
    let mut obs = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    let mut quiet = 0u8;
    loop {
        if obs.scene == Scene::Overworld && obs.menu.is_none() {
            quiet += 1;
            if quiet >= 2 {
                return Ok(obs);
            }
            obs = driver.run(&[Segment {
                keys: 0,
                frames: 16,
            }])?;
            continue;
        }
        quiet = 0;
        if driver.frames() >= limit {
            return Err(format!("Surf prompt stalled: {}", describe(&obs)).into());
        }
        let mentions_surf = obs
            .screen_text
            .as_ref()
            .is_some_and(|rows| rows.iter().any(|r| r.to_ascii_uppercase().contains("SURF")));
        let yes_marked = obs
            .menu
            .as_ref()
            .is_some_and(|m| m.cursor_line.contains("▶YES"));
        let key = if mentions_surf && (yes_marked || obs.menu.is_none()) {
            A
        } else {
            B
        };
        obs = driver.run(&press(key))?;
    }
}

/// Move across mixed land and water tiles on `map`, automatically activating
/// `HM03 Surf` whenever the next step from `plan_surf` enters water (`~`).
/// Stops without pressing a button on any unexpected wild shiny encounter.
pub(crate) fn surf_leg_auto(
    driver: &mut impl Driver,
    map: MapKey,
    goal: Goal,
    avoid: &[(u8, u8)],
    milestone: &str,
    battle_plan: BattlePlan,
) -> Result<Observation> {
    let limit = driver.frames().saturating_add(SURF_LEG_BUDGET);
    let mut blocked: Vec<(i32, i32)> = avoid
        .iter()
        .map(|&(x, y)| (i32::from(x), i32::from(y)))
        .collect();
    let mut attempts: Vec<((i32, i32), u8, u8)> = Vec::new();
    let mut stalls = 0u32;
    let mut last_here: Option<(i32, i32)> = None;
    let mut last_dir: u8 = 0;
    let mut obs = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    for _ in 0..MAX_SURF_STEPS {
        if driver.frames() >= limit {
            return Err(format!(
                "Mixed surf leg to {goal:?} on {map:?} timed out at {last_here:?} dir={last_dir} travel={:?} {}",
                obs.travel,
                describe(&obs)
            )
            .into());
        }
        if obs.scene == Scene::OutsideMap || obs.scene == Scene::Unknown || obs.location.is_none() {
            obs = driver.run(&[Segment { keys: 0, frames: 8 }])?;
            continue;
        }
        if obs.scene == Scene::Battle {
            stalls = 0;
            if shows_shiny_wild(&obs) {
                return Err(format!(
                    "A shiny wild Pokemon appeared while traveling; stopped: {}",
                    describe(&obs)
                )
                .into());
            }
            let is_wild = obs
                .battle
                .as_ref()
                .is_some_and(|b| b.kind == BattleKind::Wild);
            obs = if is_wild {
                let fled = flee_wild(driver, BATTLE_BUDGET)?;
                if fled.scene == Scene::Battle {
                    fight_with_plan(driver, BATTLE_BUDGET, Returns::NEVER, battle_plan)?.0
                } else {
                    fled
                }
            } else {
                clear_with_prompts(driver, milestone, battle_plan, PROMPT_BUDGET)?.0
            };
            continue;
        }
        if obs.scene != Scene::Overworld {
            obs = clear_with_prompts(driver, milestone, battle_plan, PROMPT_BUDGET)?.0;
            continue;
        }
        if walk::map_key(&obs) != Some(map) {
            return Ok(obs);
        }
        let Some(here) = at(&obs) else {
            continue;
        };
        if let Goal::Tile(gx, gy) = goal
            && here == (i32::from(gx), i32::from(gy))
        {
            return Ok(obs);
        }
        let Some(area) = obs.area.as_deref() else {
            obs = driver.run(&[Segment { keys: 0, frames: 8 }])?;
            continue;
        };
        let Some(dir) = plan_surf(area, here, goal, &blocked) else {
            return Err(format!(
                "No land/surf path from {here:?} to {goal:?} on {map:?}: travel={:?} {}",
                obs.travel,
                describe(&obs)
            )
            .into());
        };
        last_here = Some(here);
        last_dir = dir;
        let (dx, dy) = dir_delta(dir);
        let ahead_water = cell(area, here.0 + dx, here.1 + dy) == AREA_WATER;
        let next = if ahead_water && obs.travel != Some(Travel::Surf) {
            let turned = walk::tap(driver, dir)?;
            if turned.travel != Some(Travel::Surf) && turned.scene == Scene::Overworld {
                driver.run(&press(A))?;
                answer_surf_prompt(driver, PROMPT_BUDGET)?
            } else {
                turned
            }
        } else {
            walk::tap(driver, dir)?
        };
        let moved = at(&next) != Some(here) || walk::map_key(&next) != Some(map);
        if next.scene == Scene::Overworld && !moved {
            stalls += 1;
            if stalls > SURF_STALL_LIMIT {
                return Err(format!(
                    "Mixed surf leg to {goal:?} on {map:?} stalled at {here:?} dir={dir} ahead={:?} travel={:?} {}",
                    next.ahead(),
                    next.travel,
                    describe(&next)
                )
                .into());
            }
            let count = match attempts
                .iter_mut()
                .find(|(t, d, _)| *t == here && *d == dir)
            {
                Some((_, _, c)) => {
                    *c += 1;
                    *c
                }
                None => {
                    attempts.push((here, dir, 1));
                    1
                }
            };
            if count >= SURF_REFUSE_AFTER {
                let target = (here.0 + dx, here.1 + dy);
                if !blocked.contains(&target) {
                    blocked.push(target);
                }
            }
        } else {
            stalls = 0;
        }
        obs = next;
    }
    Err(format!(
        "Mixed surf leg to {goal:?} on {map:?} exceeded step limit at {last_here:?} dir={last_dir} travel={:?} {}",
        obs.travel,
        describe(&obs)
    )
    .into())
}

pub(crate) fn route_to_mahogany(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    milestone: &str,
    settings: &MahoganySettings,
) -> Result<Observation> {
    let maps = Maps::new()?;
    let mut obs = graph.follow_route(driver, maps.route_42, &Capabilities::none(), &[], 24)?;
    for _ in 0..8 {
        if walk::map_key(&obs) == Some(maps.mahogany.to_walk_key()) {
            return Ok(obs);
        }
        if walk::map_key(&obs) == Some(maps.route_42.to_walk_key()) {
            // Avoid Mt. Mortar cave entrances and left exit warp carpets.
            obs = surf_leg_auto(
                driver,
                maps.route_42.to_walk_key(),
                Goal::Edge(RIGHT),
                &[(0, 8), (0, 9), (10, 5), (28, 9), (46, 7)],
                milestone,
                settings.battle_plan,
            )?;
        } else {
            obs = graph.follow_route(driver, maps.route_42, &Capabilities::none(), &[], 24)?;
        }
    }
    Err(format!(
        "Did not reach Mahogany Town via Route 42: {}",
        describe(&obs)
    )
    .into())
}

fn talk_adjacent_with_prompts(
    driver: &mut impl Driver,
    map: MapKey,
    candidates: &[((u8, u8), u8)],
    avoid: &[(u8, u8)],
    milestone: &str,
    battle_plan: BattlePlan,
) -> Result<(Observation, Vec<String>)> {
    let mut last_err = None;
    for &(tile, toward) in candidates {
        let standing = match leg(driver, map, Goal::Tile(tile.0, tile.1), avoid) {
            Ok(obs) => obs,
            Err(err) => {
                last_err = Some(err);
                continue;
            }
        };
        if walk::map_key(&standing) != Some(map) {
            return clear_with_prompts(driver, milestone, battle_plan, PROMPT_BUDGET);
        }
        if at(&standing) != Some((i32::from(tile.0), i32::from(tile.1))) {
            continue;
        }
        walk::tap(driver, toward)?;
        driver.run(&press(A))?;
        return clear_with_prompts(driver, milestone, battle_plan, PROMPT_BUDGET);
    }
    Err(last_err.unwrap_or_else(|| format!("Could not reach NPC on {map:?}").into()))
}

/// Clear `C13`: Route 42 -> Mahogany -> Lake of Rage Red Gyarados (checkpoint
/// `before-red-gyarados`) -> talk to Lance on shore (`lance_agreed_to_help`).
pub fn clear_lake_of_rage<D: SearchDriver>(
    driver: &mut D,
    graph: &WorldGraph,
    settings: &MahoganySettings,
) -> Result<(Observation, Option<EncounterReport>, Vec<String>)> {
    let maps = Maps::new()?;
    let mut obs = route_to_mahogany(driver, graph, "C13", settings)?;
    if has_lance_agreed(&obs) == Some(true) {
        return Ok((obs, None, Vec::new()));
    }
    graph.follow_route(driver, maps.center, &Capabilities::none(), &[], 24)?;
    heal(driver, maps.center.to_walk_key())?;

    obs = graph.follow_route(driver, maps.lake_of_rage, &Capabilities::none(), &[], 24)?;
    if has_lance_agreed(&obs) == Some(true) {
        return Ok((obs, None, Vec::new()));
    }

    // Approach Red Gyarados (obj 9 at (18, 22)) on water from (18, 23) facing UP.
    let spec = red_gyarados_encounter(EncounterGoal::Defeat, settings.gyarados_max_attempts);
    let at_gyarados = surf_leg_auto(
        driver,
        maps.lake_of_rage.to_walk_key(),
        Goal::Tile(18, 23),
        &[(7, 3), (27, 31)],
        "C13",
        settings.battle_plan,
    )?;
    let lake = maps.lake_of_rage.to_walk_key();
    let ready = |obs: &Observation| {
        walk::map_key(obs) == Some(lake)
            && obs.scene == Scene::Overworld
            && at(obs) == Some((18, 23))
            && obs.area.as_deref().is_some_and(|a| cell(a, 18, 22) == b'o')
    };
    if !ready(&at_gyarados) {
        return Err("Cannot confirm the fixed encounter at the Lake of Rage".into());
    }
    let gyarados_report = {
        let report = run_fixed_encounter(
            driver,
            &spec,
            |drv, _| {
                let faced = walk::tap(drv, UP)?;
                if !ready(&faced) || faced.facing != Some(Facing::Up) {
                    return Err("Lost the fixed encounter before interacting".into());
                }
                drv.run(&press(A))?;
                // Red Gyarados is intentionally shiny; fight it directly with
                // `fight_with_plan` instead of the random-shiny stop guard.
                let mut cur = drv.run(&[Segment { keys: 0, frames: 2 }])?;
                let limit = drv.frames().saturating_add(PROMPT_BUDGET);
                let mut confirmed = false;
                loop {
                    if cur.scene == Scene::Overworld && cur.menu.is_none() {
                        if !confirmed {
                            return Err("No fixed Gyarados battle observed".into());
                        }
                        break;
                    }
                    if drv.frames() >= limit {
                        return Err(
                            format!("Red Gyarados scene timed out: {}", describe(&cur)).into()
                        );
                    }
                    if cur.scene == Scene::Battle {
                        if cur.battle.is_none() {
                            cur = drv.run(&[Segment { keys: 0, frames: 4 }])?;
                            continue;
                        }
                        if !is_lake_battle(&cur) {
                            return Err("Unexpected opponent at the Lake of Rage".into());
                        }
                        confirmed = true;
                        cur = fight_with_plan(
                            drv,
                            BATTLE_BUDGET,
                            Returns::NEVER,
                            settings.battle_plan,
                        )?
                        .0;
                    } else {
                        cur = drv.run(&press(B))?;
                    }
                }
                Ok(cur)
            },
            |after| {
                if after.scene != Scene::Overworld || walk::map_key(after) != Some(lake) {
                    return None;
                }
                after.area.as_deref().map(|a| cell(a, 18, 22) == AREA_WATER)
            },
        )?;
        if report.outcome != crate::care::EncounterOutcome::Defeated {
            return Err("Fixed Gyarados defeat was not confirmed".into());
        }
        Some(report)
    };

    // Surf back to shore beside Lance (obj 1 at (21, 28)); (21, 27) is a sign.
    surf_leg_auto(
        driver,
        maps.lake_of_rage.to_walk_key(),
        Goal::Tile(20, 28),
        &[(7, 3), (27, 31)],
        "C13",
        settings.battle_plan,
    )?;
    let (_, rules) = talk_adjacent_with_prompts(
        driver,
        maps.lake_of_rage.to_walk_key(),
        &[((20, 28), RIGHT), ((22, 28), LEFT), ((21, 29), UP)],
        &[(7, 3), (27, 31)],
        "C13",
        settings.battle_plan,
    )?;
    let obs = driver.run(&[Segment {
        keys: 0,
        frames: 16,
    }])?;
    Ok((obs, gyarados_report, rules))
}

fn is_lake_battle(obs: &Observation) -> bool {
    obs.battle.as_ref().is_some_and(|b| {
        b.kind == BattleKind::Wild
            && b.opponent.level == 30
            && b.opponent.shiny == Some(true)
            && crate::game::crystal_care::is_shiny_gyarados(&b.opponent)
    })
}

// The second guard walks along this row to challenge the player. Its
// position after battle depends on where the trainer saw the party.
fn password_guard_x(obs: &Observation) -> Option<u8> {
    let area = obs.area.as_deref()?;
    let mut guards = (5..=7).filter(|&x| cell(area, x, 14) == b'o');
    let x = guards.next()?;
    guards.next().is_none().then_some(x as u8)
}

/// Clear `C14`: enter Mahogany Mart secret stairs into Team Rocket Base, gather
/// passwords + Murkrow, open B3F office and B2F HQ door, clear the 3 Electrodes,
/// and collect `HM06 Whirlpool` from Lance.
pub fn clear_rocket_hideout(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    settings: &MahoganySettings,
) -> Result<(Observation, Vec<String>)> {
    let maps = Maps::new()?;
    let mut rules_seen = Vec::new();
    let mut obs = graph.follow_route(driver, maps.center, &Capabilities::none(), &[], 24)?;
    if has_cleared_rocket_hideout(&obs) == Some(true) && has_hm06_whirlpool(&obs) == Some(true) {
        return Ok((obs, rules_seen));
    }
    heal(driver, maps.center.to_walk_key())?;

    // Enter Mahogany Mart 1F and step onto the opened secret stairs at (7, 3).
    graph.follow_route(driver, maps.mart, &Capabilities::none(), &[], 24)?;
    obs = leg(
        driver,
        maps.mart.to_walk_key(),
        Goal::Tile(7, 3),
        &[(3, 7), (4, 7)],
    )?;
    if obs.scene != Scene::Overworld {
        let (after, rules) =
            clear_with_prompts(driver, "C14", settings.battle_plan, PROMPT_BUDGET)?;
        rules_seen.extend(rules);
        obs = after;
    }

    // Helper: route inside B1F/B2F/B3F (avoiding B1F's trap floor warps only
    // when climbing straight to stairs).
    let b1f_caps = Capabilities::none();

    let mut trace = Vec::new();
    for iter in 0..32 {
        let _ = clear_with_prompts(driver, "C14", settings.battle_plan, PROMPT_BUDGET)?;
        obs = driver.run(&[Segment { keys: 0, frames: 8 }])?;
        if has_cleared_rocket_hideout(&obs) == Some(true) && has_hm06_whirlpool(&obs) == Some(true)
        {
            return Ok((obs, rules_seen));
        }
        let here = walk::map_key(&obs);
        let pos = at(&obs);
        let pw1 = flag(&obs, "rocket_password_1") == Some(true);
        let pw2 = flag(&obs, "rocket_password_2").ok_or("Unread second password flag")?;
        let office_open = flag(&obs, "rocket_b3f_office_open") == Some(true);
        let murkrow = flag(&obs, "rocket_murkrow_password") == Some(true);
        let b2f_door = flag(&obs, "rocket_b2f_door_open") == Some(true);
        if trace.len() < 12 || iter >= 26 {
            let up_cell = match (obs.area.as_deref(), pos) {
                (Some(a), Some((x, y))) => cell(a, x, y - 1) as char,
                _ => '?',
            };
            trace.push(format!(
                "i={iter} m={here:?} p={pos:?} f={}{}{}{}{} up={up_cell}",
                u8::from(pw1),
                u8::from(pw2),
                u8::from(office_open),
                u8::from(murkrow),
                u8::from(b2f_door)
            ));
        }

        if here == Some(maps.mart.to_walk_key()) {
            leg(
                driver,
                maps.mart.to_walk_key(),
                Goal::Tile(7, 3),
                &[(3, 7), (4, 7)],
            )?;
            continue;
        }
        if here == Some(maps.b1f.to_walk_key()) {
            // Walk directly to stairs (3, 14) -> B2F (3, 14).
            let _ = leg(
                driver,
                maps.b1f.to_walk_key(),
                Goal::Tile(3, 14),
                &[(27, 2), (5, 15), (25, 2)],
            );
            continue;
        }
        if here == Some(maps.b2f.to_walk_key()) {
            let b2f_stairs = [(3u8, 14u8), (3, 2), (27, 2), (3, 6), (27, 14)];
            let north_corridor = pos.is_some_and(|(_, y)| y <= 3);
            let isolated_west = pos.is_some_and(|(x, y)| x <= 5 && (5..=7).contains(&y));
            if isolated_west {
                let _ = leg(driver, maps.b2f.to_walk_key(), Goal::Tile(3, 6), &[]);
            } else if murkrow {
                if north_corridor {
                    // Return from west wing via B2F (27, 2) -> B3F (27, 2).
                    let _ = leg(driver, maps.b2f.to_walk_key(), Goal::Tile(27, 2), &[]);
                } else if !b2f_door {
                    let (_, rules) = talk_adjacent_with_prompts(
                        driver,
                        maps.b2f.to_walk_key(),
                        &[((14, 13), UP), ((15, 13), UP)],
                        &b2f_stairs,
                        "C14",
                        settings.battle_plan,
                    )?;
                    rules_seen.extend(rules);
                } else {
                    // Step through the opened door onto (14, 11) for the Ariana
                    // double battle with Lance, then defeat the 3 Electrodes.
                    let _ = leg(
                        driver,
                        maps.b2f.to_walk_key(),
                        Goal::Tile(14, 11),
                        &b2f_stairs,
                    );
                    let (after, rules) =
                        clear_with_prompts(driver, "C14", settings.battle_plan, PROMPT_BUDGET)?;
                    rules_seen.extend(rules);
                    if walk::map_key(&after) == Some(maps.b2f.to_walk_key()) {
                        for &(ex, ey) in &[(7u8, 5u8), (7, 7), (7, 9)] {
                            if after
                                .area
                                .as_deref()
                                .is_some_and(|a| cell(a, i32::from(ex), i32::from(ey)) == b'o')
                            {
                                let _ = talk_adjacent_with_prompts(
                                    driver,
                                    maps.b2f.to_walk_key(),
                                    &[((ex + 1, ey), LEFT)],
                                    &b2f_stairs,
                                    "C14",
                                    settings.battle_plan,
                                );
                            }
                        }
                    }
                }
            } else if north_corridor {
                // Heading to B3F west wing office door via (3, 2).
                let _ = leg(driver, maps.b2f.to_walk_key(), Goal::Tile(3, 2), &[]);
            } else {
                // Heading to B3F east wing for password 1 & password 2.
                let _ = leg(driver, maps.b2f.to_walk_key(), Goal::Tile(27, 14), &[]);
            }
            continue;
        }
        if here == Some(maps.b3f.to_walk_key()) {
            let b3f_stairs = [(3u8, 2u8), (27, 2), (3, 6), (27, 14)];
            let west_wing = pos.is_some_and(|(x, y)| x <= 14 && y <= 10);
            if !pw1 {
                if west_wing {
                    let _ = leg(driver, maps.b3f.to_walk_key(), Goal::Tile(3, 2), &[]);
                } else {
                    let (_, rules) = talk_adjacent_with_prompts(
                        driver,
                        maps.b3f.to_walk_key(),
                        &[((21, 8), UP), ((20, 7), RIGHT), ((22, 7), LEFT)],
                        &b3f_stairs,
                        "C14",
                        settings.battle_plan,
                    )?;
                    rules_seen.extend(rules);
                }
            } else if !pw2 {
                if west_wing {
                    let _ = leg(driver, maps.b3f.to_walk_key(), Goal::Tile(3, 2), &[]);
                } else {
                    let map = maps.b3f.to_walk_key();
                    let near = leg(driver, map, Goal::Tile(5, 15), &b3f_stairs)?;
                    if walk::map_key(&near) != Some(map) || at(&near) != Some((5, 15)) {
                        continue;
                    }
                    let x =
                        password_guard_x(&near).ok_or("Cannot locate the second password guard")?;
                    if x != 5 {
                        let beside = leg(driver, map, Goal::Tile(x, 15), &b3f_stairs)?;
                        if walk::map_key(&beside) != Some(map)
                            || at(&beside) != Some((x.into(), 15))
                            || password_guard_x(&beside) != Some(x)
                        {
                            continue;
                        }
                    }
                    let facing = walk::tap(driver, UP)?;
                    if walk::map_key(&facing) != Some(map)
                        || at(&facing) != Some((x.into(), 15))
                        || facing.facing != Some(Facing::Up)
                        || facing.scene != Scene::Overworld
                        || flag(&facing, "rocket_password_2") != Some(false)
                        || password_guard_x(&facing) != Some(x)
                    {
                        continue;
                    }
                    driver.run(&press(A))?;
                    let (_, rules) =
                        clear_with_prompts(driver, "C14", settings.battle_plan, PROMPT_BUDGET)?;
                    rules_seen.extend(rules);
                }
            } else if !office_open {
                if !west_wing {
                    // East wing -> B2F (27, 2) -> B2F (3, 2) -> B3F west wing.
                    let _ = leg(driver, maps.b3f.to_walk_key(), Goal::Tile(27, 2), &[]);
                } else {
                    let (_, rules) = talk_adjacent_with_prompts(
                        driver,
                        maps.b3f.to_walk_key(),
                        &[((10, 10), UP), ((11, 10), UP)],
                        &b3f_stairs,
                        "C14",
                        settings.battle_plan,
                    )?;
                    rules_seen.extend(rules);
                }
            } else if !murkrow {
                if !west_wing {
                    let _ = leg(driver, maps.b3f.to_walk_key(), Goal::Tile(27, 2), &[]);
                } else {
                    let (_, rules) = talk_adjacent_with_prompts(
                        driver,
                        maps.b3f.to_walk_key(),
                        &[((7, 3), UP), ((8, 2), LEFT), ((6, 2), RIGHT)],
                        &b3f_stairs,
                        "C14",
                        settings.battle_plan,
                    )?;
                    rules_seen.extend(rules);
                }
            } else if west_wing {
                let _ = leg(driver, maps.b3f.to_walk_key(), Goal::Tile(3, 2), &[(3, 6)]);
            } else {
                let _ = leg(driver, maps.b3f.to_walk_key(), Goal::Tile(27, 14), &[]);
            }
            continue;
        }
        let _ = graph.follow_route(driver, maps.mart, &b1f_caps, &[], 24);
    }
    Err(format!(
        "Did not finish Team Rocket Hideout (C14): {} rules={rules_seen:?} trace={trace:?}",
        describe(&obs)
    )
    .into())
}

/// Complete `C15`: Mahogany Gym ice-sliding puzzle (`puzzle::solve_ice_walk`)
/// -> checkpoint `before-pryce` -> Pryce Glacier Badge (Badge #7).
pub fn earn_glacier_badge<D: SearchDriver>(
    driver: &mut D,
    graph: &WorldGraph,
    settings: &MahoganySettings,
) -> Result<(Observation, u8, Option<String>, usize)> {
    let maps = Maps::new()?;
    let mut attempts = 0u8;
    let mut checkpoint_id = None;
    let mut max_slides = 0usize;
    let mut obs = driver.run(&[Segment { keys: 0, frames: 2 }])?;

    // Exit the opened B2F boss door (14, 12) -> B1F (27, 2) -> Mahogany Mart
    // before handing off to WorldGraph (static ROM still shows the B2F door closed).
    for _ in 0..8 {
        let here = walk::map_key(&obs);
        if here == Some(maps.b2f.to_walk_key()) {
            let _ = leg(
                driver,
                maps.b2f.to_walk_key(),
                Goal::Tile(3, 14),
                &[(3, 2), (27, 2), (3, 6), (27, 14)],
            );
            obs = driver.run(&[Segment {
                keys: 0,
                frames: 16,
            }])?;
        } else if here == Some(maps.b1f.to_walk_key()) {
            let _ = leg(
                driver,
                maps.b1f.to_walk_key(),
                Goal::Tile(27, 2),
                &[(3, 14), (5, 15), (25, 2)],
            );
            obs = driver.run(&[Segment {
                keys: 0,
                frames: 16,
            }])?;
        } else {
            break;
        }
    }

    while has_glacier_badge(&obs) != Some(true) && attempts < settings.max_gym_tries {
        attempts += 1;
        graph.follow_route(driver, maps.center, &Capabilities::none(), &[], 24)?;
        heal(driver, maps.center.to_walk_key())?;
        obs = graph.follow_route(driver, maps.gym, &Capabilities::none(), &[], 24)?;
        if walk::map_key(&obs) != Some(maps.gym.to_walk_key()) {
            continue;
        }
        // Step up off the exit warp mat onto row 16 before sliding.
        if at(&obs).is_some_and(|(_, y)| y == 17) {
            obs = walk::tap(driver, UP)?;
        }
        // Re-plan closed-loop from the live tile until adjacent to Pryce (5, 3),
        // handling turning before sliding and any trainer stops on the ice.
        let mut slides_this_try = 0usize;
        for _ in 0..32 {
            obs = clear_with_prompts(driver, "C15", settings.battle_plan, PROMPT_BUDGET)?.0;
            if walk::map_key(&obs) != Some(maps.gym.to_walk_key()) {
                break;
            }
            let Some((cx, cy)) = at(&obs) else {
                continue;
            };
            let cur_tile = (cx as u8, cy as u8);
            if matches!(cur_tile, (5, 4) | (4, 3) | (6, 3)) {
                break;
            }
            let plan = mahogany_gym_ice_plan(graph, cur_tile)?;
            let Some(&dir) = plan.first() else {
                break;
            };
            slides_this_try += 1;
            let key_mask = world_dir_key(dir);
            let mut moved = walk::tap(driver, key_mask)?;
            // If the first tap only turned in place, tap once more to start sliding.
            if moved.scene == Scene::Overworld && at(&moved) == Some((cx, cy)) {
                moved = walk::tap(driver, key_mask)?;
            }
            obs = moved;
            let mut prev = at(&obs);
            for _ in 0..32 {
                if obs.scene != Scene::Overworld {
                    obs = clear_with_prompts(driver, "C15", settings.battle_plan, PROMPT_BUDGET)?.0;
                    break;
                }
                let next = driver.run(&[Segment {
                    keys: 0,
                    frames: 16,
                }])?;
                let cur = at(&next);
                obs = next;
                if cur == prev {
                    break;
                }
                prev = cur;
            }
        }
        max_slides = max_slides.max(slides_this_try);
        if walk::map_key(&obs) == Some(maps.gym.to_walk_key())
            && let Some((px, py)) = at(&obs)
            && matches!((px, py), (5, 4) | (4, 3) | (6, 3))
        {
            let face = match (px, py) {
                (4, 3) => RIGHT,
                (6, 3) => LEFT,
                _ => UP,
            };
            walk::tap(driver, face)?;
            if checkpoint_id.is_none() {
                checkpoint_id = driver.checkpoint("before-pryce").ok();
            }
            driver.run(&press(A))?;
            clear_with_prompts(driver, "C15", settings.battle_plan, PROMPT_BUDGET)?;
            obs = driver.run(&[Segment {
                keys: 0,
                frames: 16,
            }])?;
        }
    }
    Ok((obs, attempts, checkpoint_id, max_slides))
}

/// Only the verified endpoints of this guided route can seed the next leg.
/// A completed goal must be at its own endpoint, not the preceding one.
pub(crate) fn supported_start(obs: &Observation, goal: &str, done: bool) -> bool {
    if obs.game_id != Game::Crystal.id() {
        return false;
    }
    let name = match (goal, done) {
        ("C13", false) => "OLIVINE_GYM",
        ("C13", true) => "LAKE_OF_RAGE",
        ("C14", false)
            if has_cleared_rocket_hideout(obs) == Some(false)
                && has_hm06_whirlpool(obs) == Some(false) =>
        {
            "LAKE_OF_RAGE"
        }
        ("C14", true) | ("C15", false) => "TEAM_ROCKET_BASE_B2F",
        ("C15", true) => "MAHOGANY_GYM",
        _ => return false,
    };
    key(name).is_ok_and(|expected| walk::map_key(obs) == Some(expected))
}

pub(crate) fn new_report() -> Episode5Report {
    Episode5Report {
        final_map: None,
        lead_level: None,
        lance_agreed_to_help: false,
        rocket_password_1: false,
        rocket_password_2: false,
        rocket_b3f_office_open: false,
        rocket_murkrow_password: false,
        rocket_b2f_door_open: false,
        cleared_rocket_hideout: false,
        got_hm06_whirlpool: false,
        glacier_badge: false,
        c13_status: MilestoneStatus::Unknown,
        c14_status: MilestoneStatus::Unknown,
        c15_status: MilestoneStatus::Unknown,
        gyarados_report: None,
        c13_prompt_rules: Vec::new(),
        c14_prompt_rules: Vec::new(),
        ice_slides: 0,
        pryce_attempts: 0,
        pryce_checkpoint_id: None,
        blocker_note: None,
    }
}

/// Keep activity local to this invocation. Reconstruct progress on restore.
fn update_report(report: &mut Episode5Report, obs: &Observation) {
    report.lance_agreed_to_help = has_lance_agreed(obs) == Some(true);
    report.rocket_password_1 = flag(obs, "rocket_password_1") == Some(true);
    report.rocket_password_2 = flag(obs, "rocket_password_2") == Some(true);
    report.rocket_b3f_office_open = flag(obs, "rocket_b3f_office_open") == Some(true);
    report.rocket_murkrow_password = flag(obs, "rocket_murkrow_password") == Some(true);
    report.rocket_b2f_door_open = flag(obs, "rocket_b2f_door_open") == Some(true);
    report.cleared_rocket_hideout = has_cleared_rocket_hideout(obs) == Some(true);
    report.got_hm06_whirlpool = has_hm06_whirlpool(obs) == Some(true);
    report.glacier_badge = has_glacier_badge(obs) == Some(true);
    [report.c13_status, report.c14_status, report.c15_status] =
        evaluate_episode5(obs).unwrap_or([MilestoneStatus::Unknown; 3]);
    report.final_map = obs.location.as_ref().and_then(|l| l.map.clone());
    report.lead_level = lead_level(obs);
}

pub(crate) fn step<D: SearchDriver>(
    driver: &mut D,
    graph: &WorldGraph,
    settings: &MahoganySettings,
    id: &str,
    report: &mut Episode5Report,
) -> Result<Observation> {
    let obs = match id {
        "C13" => {
            let (obs, encounter, rules) = clear_lake_of_rage(driver, graph, settings)?;
            report.gyarados_report = encounter;
            report.c13_prompt_rules = rules;
            obs
        }
        "C14" => {
            let (obs, rules) = clear_rocket_hideout(driver, graph, settings)?;
            report.c14_prompt_rules = rules;
            obs
        }
        "C15" => {
            let (obs, tries, cp, slides) = earn_glacier_badge(driver, graph, settings)?;
            report.pryce_attempts = tries;
            report.pryce_checkpoint_id = cp;
            report.ice_slides = slides;
            obs
        }
        _ => return Err("Unsupported Mahogany milestone".into()),
    };
    update_report(report, &obs);
    Ok(obs)
}

/// Run Episode 5 (`C13` Lake of Rage Red Gyarados & Lance -> `C14` Team Rocket
/// Hideout & `HM06 Whirlpool` -> `C15` Mahogany Gym ice puzzle & Pryce Glacier
/// Badge) starting after `olivine::run_episode4` (`C1..C12`, 6 badges).
pub fn run_episode5<D: SearchDriver>(
    driver: &mut D,
    graph: &WorldGraph,
    settings: &MahoganySettings,
) -> Result<(Observation, Episode5Report)> {
    let first = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    if first.game_id != Game::Crystal.id() {
        return Err("Episode 5 Mahogany/Lake of Rage play is English Crystal 1.1 only".into());
    }
    let mut report = new_report();
    let mut obs = step(driver, graph, settings, "C13", &mut report)?;
    if !settings.stop_after_c13 && report.lance_agreed_to_help {
        obs = step(driver, graph, settings, "C14", &mut report)?;
        if !settings.stop_after_c14 && report.cleared_rocket_hideout && report.got_hm06_whirlpool {
            obs = step(driver, graph, settings, "C15", &mut report)?;
        }
    }
    Ok((obs, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::crystal_facts::{CRYSTAL_FLAGS, JOHTO_BADGE_FOG},
        story::StoryFacts,
        testkit::{mon, overworld},
    };
    use std::collections::BTreeMap;

    #[test]
    fn fixed_shiny_exception_requires_a_matching_wild_opponent() {
        use crate::observation::Battle;
        let mut obs = overworld(vec![], 0);
        obs.scene = Scene::Battle;
        assert!(!is_lake_battle(&obs));
        let mut opponent = mon(130, [0xaa, 0xaa], 60);
        opponent.level = 30;
        opponent.shiny = Some(true);
        obs.battle = Some(Battle {
            kind: BattleKind::Wild,
            player: mon(160, [0, 0], 80),
            opponent,
            modifiers: None,
        });
        assert!(is_lake_battle(&obs));
        for change in [
            |b: &mut Battle| b.kind = BattleKind::Trainer,
            |b: &mut Battle| b.opponent.level = 29,
            |b: &mut Battle| b.opponent.species_index = 129,
            |b: &mut Battle| b.opponent.shiny = None,
            |b: &mut Battle| b.opponent.dvs = crate::game::Dvs::from_packed([0, 0]),
        ] {
            let mut other = obs.clone();
            change(other.battle.as_mut().unwrap());
            assert!(!is_lake_battle(&other));
        }
    }

    #[test]
    fn second_password_guard_must_be_visible_and_unique_in_its_lane() {
        let mut obs = overworld(vec![], 0);
        assert_eq!(password_guard_x(&obs), None);
        let border = AREA_BORDER as usize;
        for guard in 5..=7 {
            let mut rows = vec![".".repeat(border + 12); border + 15];
            let row = &mut rows[border + 14];
            let x = border + usize::from(guard);
            row.replace_range(x..=x, "o");
            rows[border + 12].replace_range(border + 3..=border + 3, "o");
            obs.area = Some(rows);
            assert_eq!(password_guard_x(&obs), Some(guard));
        }
        obs.area.as_mut().unwrap()[border + 14].replace_range(border + 5..=border + 5, "o");
        assert_eq!(password_guard_x(&obs), None);
        obs.area = Some(vec![]);
        assert_eq!(password_guard_x(&obs), None);
    }

    #[test]
    fn resume_requires_the_right_endpoint_and_known_hideout_state() {
        let mut obs = overworld(vec![], 0);
        obs.game_id = Game::Crystal.id().into();
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = key("LAKE_OF_RAGE").unwrap();
        assert!(supported_start(&obs, "C13", true));
        assert!(!supported_start(&obs, "C13", false));
        assert!(!supported_start(&obs, "C14", false));
        let mut facts = StoryFacts::default();
        for (cleared, hm) in [(true, false), (false, true), (false, false)] {
            facts.flags.insert("cleared_rocket_hideout".into(), cleared);
            facts.flags.insert("got_hm06_whirlpool".into(), hm);
            obs.story_facts = Some(facts.clone());
            assert_eq!(supported_start(&obs, "C14", false), !cleared && !hm);
        }
        assert!(!supported_start(&obs, "C14", true));
        assert!(!supported_start(&obs, "C15", false));
        obs.game_id = Game::Yellow.id().into();
        assert!(!supported_start(&obs, "C13", true));
    }

    #[test]
    fn episode5_helpers_evaluate_c13_through_c15_from_story_facts() {
        let mut obs = overworld(vec![mon(157, [0x22, 0x22], 100)], 1);
        let mut flags = BTreeMap::new();
        for spec in CRYSTAL_FLAGS {
            let set = matches!(
                spec.name,
                "got_hm03_surf"
                    | "lance_agreed_to_help"
                    | "cleared_rocket_hideout"
                    | "got_hm06_whirlpool"
            );
            flags.insert(spec.name.to_owned(), set);
        }
        obs.story_facts = Some(StoryFacts {
            flags,
            johto_badges: Some(JOHTO_BADGE_FOG | JOHTO_BADGE_GLACIER),
            kanto_badges: Some(0),
            pokegear_flags: Some(0),
            indigo_fly_unlocked: Some(false),
            weekday: None,
        });
        assert_eq!(has_lance_agreed(&obs), Some(true));
        assert_eq!(has_cleared_rocket_hideout(&obs), Some(true));
        assert_eq!(has_hm06_whirlpool(&obs), Some(true));
        assert_eq!(has_glacier_badge(&obs), Some(true));
        assert_eq!(evaluate_episode5(&obs), Some([MilestoneStatus::Done; 3]));
    }
}
