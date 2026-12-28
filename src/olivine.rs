//! Live Crystal 1.1 Episode 4: Olivine Cafe HM04 Strength (`C7`) -> Olivine
//! Lighthouse 6F Jasmine (`C8`) -> real Old Rod Water helper catch + HM03 Surf
//! / HM04 Strength teaching -> Surf to Cianwood Pharmacy SecretPotion (`C9`) ->
//! Cianwood Gym boulder puzzle & Chuck Storm Badge (`C10`) -> Chuck's wife
//! HM02 Fly (`C11`) -> Jasmine SecretPotion & Olivine Gym Mineral Badge
//! (`C12`).
//!
//! Reuses `WorldGraph::follow_route` (#161), `care::shop_at_mart` and
//! `care::check_teach_tm_hm` (#164), `hunt::catch` and `hunt::flee_menu`,
//! `goldenrod::clear_with_prompts` and `decide_crystal_prompt` (#162),
//! `crystal_puzzles::cianwood_gym_puzzle` and `puzzle::solve_boulders` (#165),
//! `StoryFacts` / `CRYSTAL_CAMPAIGN` (#160, #166), and `BattlePlan` (#149,
//! #163). Writes nothing to memory.

use crate::{
    Result,
    campaign::{MilestoneStatus, evaluate_campaign},
    care::{ItemOrder, PocketKind, ShoppingTarget, check_teach_tm_hm, shop_at_mart},
    crystal_habitats::Habitats,
    crystal_shops::Shop,
    errand::{SCENE_BUDGET, describe, leg, press},
    game::{
        Game,
        crystal_campaign::CRYSTAL_CAMPAIGN,
        crystal_care::{MOVE_STRENGTH, MOVE_SURF, PROTECTED_HM_MOVES},
        crystal_facts::{JOHTO_BADGE_MINERAL, JOHTO_BADGE_STORM},
        crystal_puzzles::{CIANWOOD_GYM_CHUCK_TILE, cianwood_gym_puzzle},
    },
    goldenrod::clear_with_prompts,
    hunt::{self, CatchEnd, MenuMove, Reading},
    observation::{AREA_BORDER, AREA_WATER, BattleKind, Facing, Observation, Scene, Travel},
    preparation::Planner,
    protocol::Segment,
    puzzle::{self, BoulderStep},
    rod::{OLD_ROD, at, heal, hurt, key, lead_level},
    routine::{
        A, B, BattlePlan, DOWN, Driver, LEFT, RIGHT, Returns, SELECT, START, UP, fight_with_plan,
    },
    search::SearchDriver,
    walk::{self, Goal, MapKey},
    world::{Capabilities, Direction as WorldDir, MapKey as WorldMapKey, TileKind, WorldGraph},
};
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::BinaryHeap};

const BATTLE_BUDGET: u64 = 80_000;
const CATCH_BUDGET: u64 = 80_000;
const PROMPT_BUDGET: u64 = 60_000;
const SHOP_BUDGET: u64 = 40_000;
const SURF_LEG_BUDGET: u64 = 90_000;
const MAX_FISH_CASTS: u32 = 120;
const MAX_SURF_STEPS: u32 = 240;
const MAX_BOULDER_STEPS: usize = 64;
const RISE: u8 = 64;

const HM03_SLOT: u8 = 53;
const HM04_SLOT: u8 = 54;
const ITEM_GREAT_BALL: u8 = 0x04;
const PRICE_GREAT_BALL: u32 = 600;
const MART_FLOOR: u32 = 200;

/// Crystal 1.1 species reachable early on Olivine/Route 40/Cianwood waters
/// (plus common starters/helpers) verified in ROM `BaseData` to learn HM03 Surf.
pub const SURF_COMPATIBLE_SPECIES: &[u8] = &[
    60,  // Poliwag
    61,  // Poliwhirl
    62,  // Poliwrath
    72,  // Tentacool
    73,  // Tentacruel
    79,  // Slowpoke
    80,  // Slowbro
    98,  // Krabby
    99,  // Kingler
    116, // Horsea
    117, // Seadra
    120, // Staryu
    121, // Starmie
    130, // Gyarados
    131, // Lapras
    134, // Vaporeon
    158, // Totodile
    159, // Croconaw
    160, // Feraligatr
    170, // Chinchou
    171, // Lanturn
    183, // Marill
    184, // Azumarill
    194, // Wooper
    195, // Quagsire
    199, // Slowking
    222, // Corsola
    223, // Remoraid
    224, // Octillery
    226, // Mantine
    230, // Kingdra
];

/// Crystal 1.1 species verified in ROM `BaseData` to learn HM04 Strength
/// (includes Krabby/Slowpoke and the Cyndaquil/Totodile evolutions).
pub const STRENGTH_COMPATIBLE_SPECIES: &[u8] = &[
    62,  // Poliwrath
    79,  // Slowpoke
    80,  // Slowbro
    98,  // Krabby
    99,  // Kingler
    130, // Gyarados
    131, // Lapras
    156, // Quilava
    157, // Typhlosion
    159, // Croconaw
    160, // Feraligatr
    185, // Sudowoodo
    195, // Quagsire
    199, // Slowking
];

/// Settings controlling Episode 4 progression from Ecruteak through Jasmine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OlivineSettings {
    /// Target total ball count after buying Great Balls at Olivine Mart.
    pub target_poke_balls: u8,
    /// Maximum Old Rod casts on Route 40 before giving up.
    pub max_fish_casts: u32,
    /// Maximum attempts against Chuck and Jasmine before giving up.
    pub max_gym_tries: u8,
    /// Heal at the nearest Pokecenter when lead HP drops below this share.
    pub heal_below_percent: u8,
    /// Stop after `C9` SecretPotion if true (useful for staged debugging).
    pub stop_after_c9: bool,
    /// Battle plan used for Lighthouse, sea trainers, Chuck, and Jasmine.
    pub battle_plan: BattlePlan,
}

impl Default for OlivineSettings {
    fn default() -> Self {
        Self {
            target_poke_balls: 20,
            max_fish_casts: MAX_FISH_CASTS,
            max_gym_tries: 5,
            heal_below_percent: 50,
            stop_after_c9: false,
            battle_plan: BattlePlan {
                use_cures: true,
                use_heals: true,
                learn_better_moves: true,
                ..BattlePlan::SMOKESCREEN
            },
        }
    }
}

/// Summary of a live Episode 4 run (`C7..C12`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Episode4Report {
    pub final_map: Option<String>,
    pub lead_level: Option<u8>,
    pub got_hm04_strength: bool,
    pub jasmine_asked_for_medicine: bool,
    pub caught_helper_species: Option<u8>,
    pub fish_casts: u32,
    pub taught_surf_slot: Option<usize>,
    pub taught_strength_slot: Option<usize>,
    pub got_secretpotion: bool,
    pub gave_secretpotion_to_jasmine: bool,
    pub storm_badge: bool,
    pub got_hm02_fly: bool,
    pub mineral_badge: bool,
    pub c7_status: MilestoneStatus,
    pub c8_status: MilestoneStatus,
    pub c9_status: MilestoneStatus,
    pub c10_status: MilestoneStatus,
    pub c11_status: MilestoneStatus,
    pub c12_status: MilestoneStatus,
    pub c9_prompt_rules: Vec<String>,
    pub c12_prompt_rules: Vec<String>,
    pub chuck_attempts: u8,
    pub jasmine_attempts: u8,
    pub chuck_checkpoint_id: Option<String>,
    pub jasmine_checkpoint_id: Option<String>,
    pub boulder_pushes: usize,
    pub mart_spent: u32,
    pub blocker_note: Option<String>,
}

struct Maps {
    olivine: WorldMapKey,
    olivine_center: WorldMapKey,
    olivine_cafe: WorldMapKey,
    olivine_mart: WorldMapKey,
    olivine_gym: WorldMapKey,
    lh_1f: WorldMapKey,
    lh_2f: WorldMapKey,
    lh_3f: WorldMapKey,
    lh_4f: WorldMapKey,
    lh_5f: WorldMapKey,
    lh_6f: WorldMapKey,
    route_40: WorldMapKey,
    route_41: WorldMapKey,
    cianwood: WorldMapKey,
    cianwood_center: WorldMapKey,
    cianwood_pharmacy: WorldMapKey,
    cianwood_gym: WorldMapKey,
}

impl Maps {
    fn new() -> Result<Self> {
        let mk = |name: &str| {
            key(name)
                .and_then(|k| WorldMapKey::from_walk_key(k).ok_or_else(|| "ungrouped map".into()))
        };
        Ok(Self {
            olivine: mk("OLIVINE_CITY")?,
            olivine_center: mk("OLIVINE_POKECENTER_1F")?,
            olivine_cafe: mk("OLIVINE_CAFE")?,
            olivine_mart: mk("OLIVINE_MART")?,
            olivine_gym: mk("OLIVINE_GYM")?,
            lh_1f: mk("OLIVINE_LIGHTHOUSE_1F")?,
            lh_2f: mk("OLIVINE_LIGHTHOUSE_2F")?,
            lh_3f: mk("OLIVINE_LIGHTHOUSE_3F")?,
            lh_4f: mk("OLIVINE_LIGHTHOUSE_4F")?,
            lh_5f: mk("OLIVINE_LIGHTHOUSE_5F")?,
            lh_6f: mk("OLIVINE_LIGHTHOUSE_6F")?,
            route_40: mk("ROUTE_40")?,
            route_41: mk("ROUTE_41")?,
            cianwood: mk("CIANWOOD_CITY")?,
            cianwood_center: mk("CIANWOOD_POKECENTER_1F")?,
            cianwood_pharmacy: mk("CIANWOOD_PHARMACY")?,
            cianwood_gym: mk("CIANWOOD_GYM")?,
        })
    }
}

/// Whether `StoryFacts` records `got_hm04_strength`, when read.
pub fn has_hm04_strength(observation: &Observation) -> Option<bool> {
    observation
        .story_facts
        .as_ref()
        .and_then(|facts| facts.flag("got_hm04_strength"))
}

/// Whether `StoryFacts` records `jasmine_asked_for_medicine`, when read.
pub fn has_jasmine_asked(observation: &Observation) -> Option<bool> {
    observation
        .story_facts
        .as_ref()
        .and_then(|facts| facts.flag("jasmine_asked_for_medicine"))
}

/// Whether `StoryFacts` records `got_secretpotion`, when read.
pub fn has_secretpotion(observation: &Observation) -> Option<bool> {
    observation
        .story_facts
        .as_ref()
        .and_then(|facts| facts.flag("got_secretpotion"))
}

/// Whether `StoryFacts` records `gave_secretpotion_to_jasmine`, when read.
pub fn has_delivered_secretpotion(observation: &Observation) -> Option<bool> {
    observation
        .story_facts
        .as_ref()
        .and_then(|facts| facts.flag("gave_secretpotion_to_jasmine"))
}

/// Whether `StoryFacts` records `got_hm02_fly`, when read.
pub fn has_hm02_fly(observation: &Observation) -> Option<bool> {
    observation
        .story_facts
        .as_ref()
        .and_then(|facts| facts.flag("got_hm02_fly"))
}

/// Whether the player holds Johto badge bit 5 (Storm Badge), when read.
pub fn has_storm_badge(observation: &Observation) -> Option<bool> {
    observation
        .story_facts
        .as_ref()
        .and_then(|facts| facts.johto_badges)
        .or_else(|| observation.player.as_ref().map(|p| p.badges))
        .map(|badges| badges & JOHTO_BADGE_STORM != 0)
}

/// Whether the player holds Johto badge bit 4 (Mineral Badge), when read.
pub fn has_mineral_badge(observation: &Observation) -> Option<bool> {
    observation
        .story_facts
        .as_ref()
        .and_then(|facts| facts.johto_badges)
        .or_else(|| observation.player.as_ref().map(|p| p.badges))
        .map(|badges| badges & JOHTO_BADGE_MINERAL != 0)
}

/// Evaluate `C7..C12` against `CRYSTAL_CAMPAIGN`.
pub fn evaluate_episode4(observation: &Observation) -> Option<[MilestoneStatus; 6]> {
    let facts = observation.story_facts.as_ref()?;
    let eval = evaluate_campaign(CRYSTAL_CAMPAIGN, facts);
    Some([
        eval.statuses["C7"],
        eval.statuses["C8"],
        eval.statuses["C9"],
        eval.statuses["C10"],
        eval.statuses["C11"],
        eval.statuses["C12"],
    ])
}

/// Whether `species_index` can learn `HM03 Surf`.
pub fn is_surf_capable(species_index: u8) -> bool {
    SURF_COMPATIBLE_SPECIES.contains(&species_index)
}

/// Whether `species_index` can learn `HM04 Strength`.
pub fn is_strength_capable(species_index: u8) -> bool {
    STRENGTH_COMPATIBLE_SPECIES.contains(&species_index)
}

fn find_party_slot(observation: &Observation, predicate: impl Fn(u8) -> bool) -> Option<usize> {
    observation
        .party
        .as_ref()?
        .iter()
        .position(|member| !member.egg && predicate(member.species_index))
}

pub(crate) fn find_move_knower(observation: &Observation, move_id: u8) -> Option<usize> {
    observation
        .party
        .as_ref()?
        .iter()
        .position(|member| !member.egg && member.moves.ids.contains(&move_id))
}

fn shows_shiny_wild(observation: &Observation) -> bool {
    observation
        .battle
        .as_ref()
        .is_some_and(|b| b.kind == BattleKind::Wild && b.opponent.shiny == Some(true))
}

fn lighthouse_capabilities(graph: &WorldGraph, maps: &Maps) -> Capabilities {
    let mut caps = Capabilities::none();
    for floor in [maps.lh_1f, maps.lh_2f, maps.lh_3f, maps.lh_4f, maps.lh_5f] {
        if let Some(node) = graph.map(floor) {
            for warp in &node.warps {
                if node.tile_at(warp.x, warp.y) == Some(TileKind::Floor) {
                    caps.blocked_warps.insert((floor, (warp.x, warp.y)));
                }
            }
        }
    }
    caps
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

fn area_size(area: &[String]) -> (i32, i32) {
    let rows = area.len() as i32 - 2 * AREA_BORDER;
    let cols = area.first().map_or(0, |r| r.len()) as i32 - 2 * AREA_BORDER;
    (cols.max(0), rows.max(0))
}

fn dir_delta(direction: u8) -> (i32, i32) {
    match direction {
        UP => (0, -1),
        DOWN => (0, 1),
        LEFT => (-1, 0),
        _ => (1, 0),
    }
}

/// Cheapest step direction on `area` allowing land (`.`), grass (`,`), and
/// water (`~`), with water slightly preferred over grass when surfing.
pub fn plan_surf(
    area: &[String],
    from: (i32, i32),
    goal: Goal,
    blocked: &[(i32, i32)],
) -> Option<u8> {
    let (width, height) = area_size(area);
    if width == 0 || height == 0 {
        return None;
    }
    let inside = |x: i32, y: i32| (0..width).contains(&x) && (0..height).contains(&y);
    if !inside(from.0, from.1) {
        return None;
    }
    let open = |x: i32, y: i32| matches!(cell(area, x, y), b'.' | b',' | AREA_WATER);
    let idx = |x: i32, y: i32| (y * width + x) as usize;
    let mut best = vec![u32::MAX; (width * height) as usize];
    let mut first = vec![0u8; (width * height) as usize];
    let mut queue = BinaryHeap::new();
    best[idx(from.0, from.1)] = 0;
    queue.push(Reverse((0u32, from.0, from.1)));
    while let Some(Reverse((cost, x, y))) = queue.pop() {
        if cost > best[idx(x, y)] {
            continue;
        }
        let here = first[idx(x, y)];
        match goal {
            Goal::Tile(gx, gy) if (x, y) == (i32::from(gx), i32::from(gy)) => {
                return (here != 0).then_some(here);
            }
            Goal::Edge(direction) => {
                let (dx, dy) = dir_delta(direction);
                let (nx, ny) = (x + dx, y + dy);
                if !inside(nx, ny) && open(nx, ny) && !blocked.contains(&(nx, ny)) {
                    return Some(if here == 0 { direction } else { here });
                }
            }
            Goal::Tile(..) => {}
        }
        for (dx, dy, key) in [(0, -1, UP), (0, 1, DOWN), (-1, 0, LEFT), (1, 0, RIGHT)] {
            let (nx, ny) = (x + dx, y + dy);
            if !inside(nx, ny) || !open(nx, ny) || blocked.contains(&(nx, ny)) {
                continue;
            }
            let step = match cell(area, nx, ny) {
                b'.' => 1,
                AREA_WATER => 2,
                _ => 8,
            };
            let next = cost + step;
            if next < best[idx(nx, ny)] {
                best[idx(nx, ny)] = next;
                first[idx(nx, ny)] = if here == 0 { key } else { here };
                queue.push(Reverse((next, nx, ny)));
            }
        }
    }
    None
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

pub(crate) fn answer_field_move_prompt(
    driver: &mut impl Driver,
    token: &str,
    budget: u64,
) -> Result<Observation> {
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
            return Err(format!("Field move prompt ({token}) stalled: {}", describe(&obs)).into());
        }
        let text_ok = obs
            .screen_text
            .as_ref()
            .is_some_and(|rows| rows.iter().any(|r| r.to_ascii_uppercase().contains(token)));
        let yes_marked = obs
            .menu
            .as_ref()
            .is_some_and(|m| m.cursor_line.contains("▶YES"));
        let key = if text_ok && (yes_marked || obs.menu.is_none()) {
            A
        } else {
            B
        };
        obs = driver.run(&press(key))?;
    }
}

fn start_surfing(
    driver: &mut impl Driver,
    map: MapKey,
    shore_tile: (u8, u8),
    water_dir: u8,
) -> Result<Observation> {
    let standing = leg(driver, map, Goal::Tile(shore_tile.0, shore_tile.1), &[])?;
    if walk::map_key(&standing) != Some(map) {
        return Ok(standing);
    }
    if standing.travel == Some(Travel::Surf) {
        return Ok(standing);
    }
    let facing = walk::tap(driver, water_dir)?;
    if facing.travel == Some(Travel::Surf) {
        return Ok(facing);
    }
    driver.run(&press(A))?;
    let after = answer_field_move_prompt(driver, "SURF", PROMPT_BUDGET)?;
    if after.travel != Some(Travel::Surf) {
        return Err(format!(
            "Did not enter Surf state at {shore_tile:?} on {map:?}: {}",
            describe(&after)
        )
        .into());
    }
    Ok(after)
}

fn surf_leg(
    driver: &mut impl Driver,
    map: MapKey,
    goal: Goal,
    avoid: &[(u8, u8)],
    milestone: &str,
    battle_plan: BattlePlan,
) -> Result<Observation> {
    let limit = driver.frames().saturating_add(SURF_LEG_BUDGET);
    let blocked: Vec<(i32, i32)> = avoid
        .iter()
        .map(|&(x, y)| (i32::from(x), i32::from(y)))
        .collect();
    let mut obs = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    for _ in 0..MAX_SURF_STEPS {
        if driver.frames() >= limit {
            return Err(format!("Surf leg to {goal:?} on {map:?} timed out").into());
        }
        if obs.scene == Scene::OutsideMap || obs.scene == Scene::Unknown || obs.location.is_none() {
            obs = driver.run(&[Segment { keys: 0, frames: 8 }])?;
            continue;
        }
        if obs.scene == Scene::Battle {
            if shows_shiny_wild(&obs) {
                return Err(format!(
                    "A shiny wild Pokemon appeared while surfing; stopped: {}",
                    describe(&obs)
                )
                .into());
            }
            let is_wild = obs
                .battle
                .as_ref()
                .is_some_and(|b| b.kind == BattleKind::Wild);
            obs = if is_wild {
                let after_flee = flee_wild(driver, BATTLE_BUDGET)?;
                if after_flee.scene == Scene::Battle {
                    fight_with_plan(driver, BATTLE_BUDGET, Returns::NEVER, battle_plan)?.0
                } else {
                    after_flee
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
                "No surf path from {here:?} to {goal:?} on {map:?}: {}",
                describe(&obs)
            )
            .into());
        };
        obs = walk::tap(driver, dir)?;
    }
    Err(format!("Surf leg to {goal:?} on {map:?} exceeded step limit").into())
}

fn surf_olivine_to_cianwood(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    maps: &Maps,
    settings: &OlivineSettings,
    milestone: &str,
) -> Result<Observation> {
    let mut obs = graph.follow_route(driver, maps.route_40, &Capabilities::none(), &[], 24)?;
    let whirl_avoid = [(12u8, 17u8), (36u8, 19u8), (12u8, 37u8), (36u8, 45u8)];
    for _ in 0..8 {
        if walk::map_key(&obs) == Some(maps.cianwood.to_walk_key()) {
            if obs.travel == Some(Travel::Surf) {
                obs = surf_leg(
                    driver,
                    maps.cianwood.to_walk_key(),
                    Goal::Tile(26, 44),
                    &[],
                    milestone,
                    settings.battle_plan,
                )?;
                if obs.travel != Some(Travel::Surf) {
                    return Ok(obs);
                }
            } else {
                return Ok(obs);
            }
        } else if walk::map_key(&obs) == Some(maps.route_40.to_walk_key()) {
            if obs.travel != Some(Travel::Surf) {
                obs = start_surfing(driver, maps.route_40.to_walk_key(), (12, 13), DOWN)?;
            }
            if walk::map_key(&obs) == Some(maps.route_40.to_walk_key()) {
                obs = surf_leg(
                    driver,
                    maps.route_40.to_walk_key(),
                    Goal::Edge(DOWN),
                    &[],
                    milestone,
                    settings.battle_plan,
                )?;
            }
        } else if walk::map_key(&obs) == Some(maps.route_41.to_walk_key()) {
            obs = surf_leg(
                driver,
                maps.route_41.to_walk_key(),
                Goal::Edge(LEFT),
                &whirl_avoid,
                milestone,
                settings.battle_plan,
            )?;
        } else {
            obs = graph.follow_route(driver, maps.route_40, &Capabilities::none(), &[], 24)?;
        }
    }
    Err(format!("Did not reach Cianwood City by Surf: {}", describe(&obs)).into())
}

fn surf_cianwood_to_olivine(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    maps: &Maps,
    settings: &OlivineSettings,
    milestone: &str,
) -> Result<Observation> {
    let mut obs = graph.follow_route(driver, maps.cianwood, &Capabilities::none(), &[], 24)?;
    let whirl_avoid = [(12u8, 17u8), (36u8, 19u8), (12u8, 37u8), (36u8, 45u8)];
    for _ in 0..8 {
        if walk::map_key(&obs) == Some(maps.olivine.to_walk_key()) {
            return Ok(obs);
        }
        if walk::map_key(&obs) == Some(maps.cianwood.to_walk_key()) {
            if obs.travel != Some(Travel::Surf) {
                // Cianwood east shoreline at y=44 faces Route 41 water directly.
                obs = start_surfing(driver, maps.cianwood.to_walk_key(), (27, 44), RIGHT)?;
            }
            if walk::map_key(&obs) == Some(maps.cianwood.to_walk_key()) {
                obs = surf_leg(
                    driver,
                    maps.cianwood.to_walk_key(),
                    Goal::Edge(RIGHT),
                    &[],
                    milestone,
                    settings.battle_plan,
                )?;
            }
        } else if walk::map_key(&obs) == Some(maps.route_41.to_walk_key()) {
            obs = surf_leg(
                driver,
                maps.route_41.to_walk_key(),
                Goal::Edge(UP),
                &whirl_avoid,
                milestone,
                settings.battle_plan,
            )?;
        } else if walk::map_key(&obs) == Some(maps.route_40.to_walk_key()) {
            if obs.travel == Some(Travel::Surf) {
                obs = surf_leg(
                    driver,
                    maps.route_40.to_walk_key(),
                    Goal::Tile(12, 13),
                    &[],
                    milestone,
                    settings.battle_plan,
                )?;
            } else {
                obs = graph.follow_route(driver, maps.olivine, &Capabilities::none(), &[], 24)?;
            }
        } else {
            obs = graph.follow_route(driver, maps.cianwood, &Capabilities::none(), &[], 24)?;
        }
    }
    Err(format!("Did not return to Olivine City by Surf: {}", describe(&obs)).into())
}

/// Climb `OLIVINE_LIGHTHOUSE_1F -> 6F` using ROM-verified stairs and the
/// required 4F-to-3F center-room pit drop `(8, 3)`.
fn climb_lighthouse_to_6f(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    maps: &Maps,
    settings: &OlivineSettings,
    milestone: &str,
) -> Result<Observation> {
    let caps = lighthouse_capabilities(graph, maps);
    let mut obs = graph.follow_route(driver, maps.lh_4f, &caps, &[], 24)?;
    for _ in 0..16 {
        obs = clear_with_prompts(driver, milestone, settings.battle_plan, PROMPT_BUDGET)?.0;
        let here = walk::map_key(&obs);
        if here == Some(maps.lh_6f.to_walk_key()) {
            return Ok(obs);
        }
        if here == Some(maps.lh_4f.to_walk_key()) {
            let Some((x, y)) = at(&obs) else {
                continue;
            };
            // Outer 4F room (x >= 11 or y >= 10 or x <= 4): drop through pit (8, 3)
            // into the isolated 3F center room. Center 4F room: take stairs (9, 7) to 5F.
            if (8..=10).contains(&x) && (4..=7).contains(&y) {
                obs = leg(
                    driver,
                    maps.lh_4f.to_walk_key(),
                    Goal::Tile(9, 7),
                    &[(9, 5), (8, 3), (9, 3)],
                )?;
            } else {
                obs = leg(
                    driver,
                    maps.lh_4f.to_walk_key(),
                    Goal::Tile(8, 3),
                    &[(13, 3), (3, 5), (9, 5), (9, 7), (16, 9), (17, 9)],
                )?;
            }
        } else if here == Some(maps.lh_3f.to_walk_key()) {
            let Some((x, y)) = at(&obs) else {
                continue;
            };
            if (8..=9).contains(&x) && (2..=5).contains(&y) {
                obs = leg(driver, maps.lh_3f.to_walk_key(), Goal::Tile(9, 5), &[])?;
            } else {
                obs = leg(
                    driver,
                    maps.lh_3f.to_walk_key(),
                    Goal::Tile(13, 3),
                    &[(5, 3), (16, 11), (17, 11)],
                )?;
            }
        } else if here == Some(maps.lh_5f.to_walk_key()) {
            obs = leg(
                driver,
                maps.lh_5f.to_walk_key(),
                Goal::Tile(9, 15),
                &[(9, 7), (16, 7), (17, 7)],
            )?;
        } else {
            obs = graph.follow_route(driver, maps.lh_4f, &caps, &[], 24)?;
        }
    }
    Err(format!("Did not reach OLIVINE_LIGHTHOUSE_6F: {}", describe(&obs)).into())
}

/// Exit `OLIVINE_LIGHTHOUSE_6F -> OLIVINE_CITY` down the east pit shaft
/// `(16, 5) -> (16, 7) -> (16, 9) -> (16, 11) -> (16, 13) -> door`.
fn descend_lighthouse_to_olivine(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    maps: &Maps,
    settings: &OlivineSettings,
    milestone: &str,
) -> Result<Observation> {
    let caps = lighthouse_capabilities(graph, maps);
    let mut obs = clear_with_prompts(driver, milestone, settings.battle_plan, PROMPT_BUDGET)?.0;
    for _ in 0..16 {
        obs = clear_with_prompts(driver, milestone, settings.battle_plan, PROMPT_BUDGET)?.0;
        let here = walk::map_key(&obs);
        if here == Some(maps.olivine.to_walk_key()) {
            return Ok(obs);
        }
        if here == Some(maps.lh_6f.to_walk_key()) {
            obs = leg(
                driver,
                maps.lh_6f.to_walk_key(),
                Goal::Tile(16, 5),
                &[(9, 15)],
            )?;
        } else if here == Some(maps.lh_5f.to_walk_key()) {
            obs = leg(
                driver,
                maps.lh_5f.to_walk_key(),
                Goal::Tile(16, 7),
                &[(3, 5), (9, 7)],
            )?;
        } else if here == Some(maps.lh_4f.to_walk_key()) {
            obs = leg(
                driver,
                maps.lh_4f.to_walk_key(),
                Goal::Tile(16, 9),
                &[(13, 3), (3, 5), (9, 5), (9, 7), (8, 3), (9, 3)],
            )?;
        } else if here == Some(maps.lh_3f.to_walk_key()) {
            obs = leg(
                driver,
                maps.lh_3f.to_walk_key(),
                Goal::Tile(16, 11),
                &[(13, 3), (5, 3), (9, 5)],
            )?;
        } else if here == Some(maps.lh_2f.to_walk_key()) {
            obs = leg(
                driver,
                maps.lh_2f.to_walk_key(),
                Goal::Tile(16, 13),
                &[(3, 11), (5, 3)],
            )?;
        } else {
            obs = graph.follow_route(driver, maps.olivine, &caps, &[], 24)?;
        }
    }
    Err(format!(
        "Did not descend from Lighthouse to Olivine City: {}",
        describe(&obs)
    )
    .into())
}

fn total_balls(observation: &Observation) -> Option<u8> {
    if let Some(bag) = observation.bag.as_ref() {
        return Some(
            bag.balls
                .iter()
                .fold(0u8, |acc, s| acc.saturating_add(s.count)),
        );
    }
    observation
        .pockets
        .as_ref()
        .and_then(|p| p.balls.as_deref())
        .map(|balls| balls.iter().fold(0u8, |acc, s| acc.saturating_add(s.count)))
}

fn great_ball_price(shops: &[Shop], map: WorldMapKey, obs: &Observation) -> Result<u32> {
    // The counter is at (2, 3), with the clerk one tile farther left.
    let mut counters = shops
        .iter()
        .filter(|s| s.map == map && s.clerk == (1, 3) && s.available(obs.story_facts.as_ref()));
    let counter = counters.next().ok_or("Missing Olivine Mart clerk")?;
    if counters.next().is_some() {
        return Err("Ambiguous Olivine Mart inventory".into());
    }
    counter
        .items
        .iter()
        .find(|&&(item, price)| item == ITEM_GREAT_BALL && price > 0)
        .map(|&(_, price)| u32::from(price))
        .ok_or_else(|| "Missing Great Ball price at Olivine Mart".into())
}

fn great_ball_stock(obs: &Observation) -> Result<u8> {
    obs.pockets
        .as_ref()
        .and_then(|p| p.ball_count(ITEM_GREAT_BALL))
        .ok_or_else(|| "Unread Great Ball stock".into())
}

fn verify_ball_purchase(
    before: &Observation,
    after: &Observation,
    price: u32,
    spent: u32,
) -> Result<()> {
    let money = |obs: &Observation| {
        obs.player
            .as_ref()
            .map(|p| p.money)
            .ok_or("Unread Olivine Mart balance")
    };
    let balance = money(after)?;
    let gained = great_ball_stock(after)?
        .checked_sub(great_ball_stock(before)?)
        .ok_or("Great Ball stock decreased at the mart")?;
    if money(before)?.checked_sub(balance) != Some(spent)
        || (spent > 0 && balance < MART_FLOOR)
        || u32::from(gained).checked_mul(price) != Some(spent)
    {
        return Err("Olivine Mart balance or Great Ball count disagrees with the plan".into());
    }
    Ok(())
}

fn buy_balls_olivine(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    maps: &Maps,
    target_balls: u8,
    shops: Option<&[Shop]>,
) -> Result<(Observation, u32)> {
    let obs = graph.follow_route(driver, maps.olivine_mart, &Capabilities::none(), &[], 24)?;
    let total = total_balls(&obs).ok_or("Unread ball stock at Olivine Mart")?;
    if total >= target_balls {
        return Ok((obs, 0));
    }
    let have_great = great_ball_stock(&obs)?;
    let price = match shops {
        Some(shops) => great_ball_price(shops, maps.olivine_mart, &obs)?,
        None => PRICE_GREAT_BALL,
    };
    let want_great = have_great.saturating_add(target_balls.saturating_sub(total));
    let exit_mat = [(2u8, 7u8), (3u8, 7u8)];
    let standing = leg(
        driver,
        maps.olivine_mart.to_walk_key(),
        Goal::Tile(3, 3),
        &exit_mat,
    )?;
    if walk::map_key(&standing) != Some(maps.olivine_mart.to_walk_key())
        || at(&standing) != Some((3, 3))
    {
        return Err("Could not reach the Olivine Mart counter".into());
    }
    walk::tap(driver, LEFT)?;
    driver.run(&press(A))?;
    let mut clerk = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    for _ in 0..40 {
        if clerk.menu.is_some() {
            break;
        }
        clerk = driver.run(&press(B))?;
    }
    if clerk.menu.is_none()
        || great_ball_stock(&clerk)? != have_great
        || total_balls(&clerk) != Some(total)
    {
        return Err("Olivine Mart menu or ball stock could not be confirmed".into());
    }
    let target = ShoppingTarget {
        money_floor: MART_FLOOR,
        orders: vec![ItemOrder {
            item: ITEM_GREAT_BALL,
            name: "GREAT BALL",
            target_count: want_great,
            unit_price: price,
            pocket: PocketKind::Balls,
        }],
    };
    let (after, plan) = shop_at_mart(driver, &clerk, &target, SHOP_BUDGET)?;
    verify_ball_purchase(&clerk, &after, price, plan.spent)?;
    Ok((after, plan.spent))
}

fn fish_for_water_helper(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    maps: &Maps,
    settings: &OlivineSettings,
    mart_spent: u32,
    surf_species: &[u8],
) -> Result<(Observation, Option<u8>, u32)> {
    let mut obs = graph.follow_route(driver, maps.route_40, &Capabilities::none(), &[], 24)?;
    let mut casts = 0u32;
    let mut last_catch_note = String::new();
    while casts < settings.max_fish_casts {
        if let Some(slot) = find_party_slot(&obs, |sp| surf_species.contains(&sp)) {
            let sp = obs.party.as_ref().map(|p| p[slot].species_index);
            return Ok((obs, sp, casts));
        }
        let balls = total_balls(&obs);
        if balls == Some(0) {
            let money = obs.player.as_ref().map(|p| p.money);
            let bag_ok = obs.bag.is_some();
            let pocket_ok = obs
                .pockets
                .as_ref()
                .and_then(|p| p.balls.as_ref())
                .is_some();
            return Err(format!(
                "Ran out of balls while fishing (casts={casts}, mart_spent={mart_spent}, money={money:?}, bag_ok={bag_ok}, pocket_ok={pocket_ok}, last_catch={last_catch_note}, state={})",
                describe(&obs)
            )
            .into());
        }
        if balls.is_none() {
            return Err("Unread ball stock while fishing".into());
        }
        if hurt(&obs) {
            graph.follow_route(driver, maps.olivine_center, &Capabilities::none(), &[], 24)?;
            heal(driver, maps.olivine_center.to_walk_key())?;
            let _ = graph.follow_route(driver, maps.route_40, &Capabilities::none(), &[], 24)?;
        } else if walk::map_key(&obs) != Some(maps.route_40.to_walk_key()) {
            let _ = graph.follow_route(driver, maps.route_40, &Capabilities::none(), &[], 24)?;
        }
        obs = leg(driver, maps.route_40.to_walk_key(), Goal::Tile(12, 13), &[])?;
        if obs.facing != Some(Facing::Down) {
            obs = walk::tap(driver, DOWN)?;
        }
        if obs.registered_item != Some(OLD_ROD) {
            return Err(format!(
                "Expected OLD_ROD (0x{OLD_ROD:02x}) registered on SELECT, got {:?}",
                obs.registered_item
            )
            .into());
        }
        casts += 1;
        obs = driver.run(&press(SELECT))?;
        for _ in 0..80 {
            if obs.scene == Scene::Battle || obs.scene == Scene::Overworld {
                break;
            }
            obs = driver.run(&press(B))?;
        }
        if obs.scene == Scene::Battle {
            if shows_shiny_wild(&obs) {
                return Err(format!(
                    "A shiny wild Pokemon appeared while fishing; stopped: {}",
                    describe(&obs)
                )
                .into());
            }
            let opp = obs.battle.as_ref().map(|b| {
                (
                    b.opponent.species_index,
                    b.opponent.dvs,
                    b.opponent.held_item,
                )
            });
            if let Some((sp, dvs, held_item)) = opp
                && surf_species.contains(&sp)
            {
                let reading = Reading {
                    species_index: Some(sp),
                    dvs: Some(dvs),
                    held_item,
                };
                let (after, result) = hunt::catch(driver, reading, CATCH_BUDGET)?;
                obs = after;
                last_catch_note = format!("sp={sp} end={:?} thrown={}", result.end, result.thrown);
                if result.end == CatchEnd::Caught {
                    return Ok((obs, Some(sp), casts));
                }
            } else {
                obs = flee_wild(driver, BATTLE_BUDGET)?;
                if obs.scene == Scene::Battle {
                    obs = fight_with_plan(
                        driver,
                        BATTLE_BUDGET,
                        Returns::NEVER,
                        settings.battle_plan,
                    )?
                    .0;
                }
            }
        }
    }
    Err(format!("Did not catch a Surf-capable Water helper within {casts} casts").into())
}

fn machine_rows(rows: &[String]) -> bool {
    if rows.iter().any(|row| row.contains("ABLE")) {
        return false;
    }
    rows.iter().any(|row| {
        let trimmed = row.trim_start();
        let mut chars = trimmed.chars();
        chars.next().is_some_and(|c| c.is_ascii_digit() || c == 'H')
            && chars.next().is_some_and(|c| c.is_ascii_digit())
            && matches!(chars.next(), Some(' ' | '▶' | '▷'))
    })
}

fn replaceable_move_slot(observation: &Observation, party_slot: usize) -> Option<usize> {
    let member = observation.party.as_ref()?.get(party_slot)?;
    if member.moves.ids.contains(&0) {
        return None;
    }
    member
        .moves
        .ids
        .iter()
        .enumerate()
        .find(|&(_, &id)| id != 0 && !PROTECTED_HM_MOVES.contains(&id))
        .map(|(slot, _)| slot)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TeachAction {
    Done,
    Open,
    Press(u8),
}

fn teach_move_for_slot(
    observation: &Observation,
    party_slot: usize,
    item: &str,
    move_id: u8,
    rising: bool,
    selected: bool,
) -> TeachAction {
    let already = observation
        .party
        .as_ref()
        .and_then(|p| p.get(party_slot))
        .is_some_and(|m| m.moves.ids.contains(&move_id));
    if already {
        return TeachAction::Done;
    }
    let Some(menu) = observation.menu.as_ref() else {
        return if observation.scene == Scene::Overworld {
            TeachAction::Open
        } else {
            TeachAction::Press(B)
        };
    };
    let marked = menu.cursor_line.split('▶').nth(1).unwrap_or("").trim();
    let rows = observation.screen_text.as_deref().unwrap_or_default();
    let start_menu = ["OPTION", "EXIT"]
        .iter()
        .all(|entry| rows.iter().any(|r| r.trim_end().ends_with(entry)));
    if start_menu {
        return TeachAction::Press(if marked.starts_with("PACK") { A } else { DOWN });
    }
    let cursor_row = rows.iter().position(|r| r.contains('▶'));
    if rows.iter().any(|r| r.contains("Teach which")) {
        let want_item = (party_slot + 1) as u8;
        if menu.current_item < want_item {
            return TeachAction::Press(DOWN);
        }
        if menu.current_item > want_item {
            return TeachAction::Press(UP);
        }
        let able = cursor_row
            .and_then(|idx| rows.get(idx + 1))
            .is_some_and(|r| r.contains("ABLE") && !r.contains("NOT ABLE"));
        return TeachAction::Press(if able { A } else { B });
    }
    if marked == "YES" {
        let text = rows
            .iter()
            .flat_map(|r| r.split_whitespace())
            .collect::<Vec<_>>()
            .join(" ");
        let ok = text.contains(&format!("Teach {item}"))
            || text.contains(&format!("make room for {item}?"));
        return TeachAction::Press(if ok { A } else { B });
    }
    if marked == "NO" {
        return TeachAction::Press(B);
    }
    if rows.iter().any(|r| r.contains("Which move")) {
        let Some(slot) = replaceable_move_slot(observation, party_slot) else {
            return TeachAction::Press(B);
        };
        if !selected
            || !(1..=4).contains(&menu.current_item)
            || marked.is_empty()
            || cursor_row.is_none()
        {
            return TeachAction::Press(0);
        }
        let current = usize::from(menu.current_item) - 1;
        return TeachAction::Press(match current.cmp(&slot) {
            std::cmp::Ordering::Less => DOWN,
            std::cmp::Ordering::Greater => UP,
            std::cmp::Ordering::Equal => A,
        });
    }
    if marked == item || marked.ends_with(&format!(" {item}")) || (selected && marked == "USE") {
        return TeachAction::Press(A);
    }
    let listed = rows.iter().position(|r| {
        let t = r.trim_end();
        t.ends_with(&format!(" {item}")) || t.ends_with(&format!("▶{item}"))
    });
    match (listed, cursor_row) {
        (Some(row), Some(cur)) if row < cur => TeachAction::Press(UP),
        (Some(_), _) => TeachAction::Press(DOWN),
        (None, _) if machine_rows(rows) && rising => TeachAction::Press(UP),
        (None, _) if machine_rows(rows) && marked != "CANCEL" => TeachAction::Press(DOWN),
        (None, _) => TeachAction::Press(RIGHT),
    }
}

pub(crate) fn teach_hm_to_slot(
    driver: &mut impl Driver,
    party_slot: usize,
    item: &str,
    move_id: u8,
    hm_slot: u8,
    allowed_species: &[u8],
) -> Result<Observation> {
    teach_hm(
        driver,
        party_slot,
        item,
        move_id,
        hm_slot,
        allowed_species,
        None,
    )
}

/// Supplying a prior observation restricts teaching to the same party and
/// an empty move slot. Refresh without advancing dialogue or opening menus.
pub(crate) fn teach_hm(
    driver: &mut impl Driver,
    party_slot: usize,
    item: &str,
    move_id: u8,
    hm_slot: u8,
    allowed_species: &[u8],
    open_slot: Option<&Observation>,
) -> Result<Observation> {
    let mut obs = if let Some(expected) = open_slot {
        let fresh = driver.run(&[Segment {
            keys: 0,
            frames: 14,
        }])?;
        if fresh.frame <= expected.frame
            || fresh.game_id != Game::Crystal.id()
            || fresh.schema_version != crate::observation::SCHEMA_VERSION
            || fresh.scene != Scene::Overworld
            || fresh.menu.is_some()
            || fresh.battle.is_some()
            || fresh.unknown.contains_key("battle")
            || fresh.location.is_none()
            || fresh.location != expected.location
            || fresh.party != expected.party
            || fresh.story_facts != expected.story_facts
            || fresh.travel != expected.travel
        {
            return Err("Lost HM recipient or overworld state before teaching".into());
        }
        fresh
    } else {
        clear_with_prompts(driver, "C9", BattlePlan::SMOKESCREEN, SCENE_BUDGET)?.0
    };
    let party = obs.party.as_deref().ok_or("Party unread before HM teach")?;
    if party
        .get(party_slot)
        .is_some_and(|m| m.moves.ids.contains(&move_id))
    {
        return Ok(obs);
    }
    let count = obs.pockets.as_ref().and_then(|p| p.tm_hm_count(hm_slot));
    let replace = if open_slot.is_some() {
        None
    } else {
        replaceable_move_slot(&obs, party_slot)
    };
    check_teach_tm_hm(
        party,
        party_slot,
        move_id,
        count,
        allowed_species,
        PROTECTED_HM_MOVES,
        replace,
    )?;

    let mut pockets = 0u8;
    let mut risen = 0u8;
    let mut seen_pockets = Vec::new();
    let mut selected = false;
    for _ in 0..450 {
        let action = teach_move_for_slot(&obs, party_slot, item, move_id, risen < RISE, selected);
        if let Some(expected) = open_slot
            && action != TeachAction::Done
        {
            if obs.party != expected.party {
                return Err("HM party changed before teaching".into());
            }
            if obs.menu.is_some() {
                let text = obs
                    .screen_text
                    .as_deref()
                    .ok_or("Unread HM menu")?
                    .iter()
                    .flat_map(|line| line.split_whitespace())
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_ascii_lowercase();
                if text.contains("make room") || text.contains("which move") {
                    return Err("Refusing to replace a move for an open-slot HM".into());
                }
            }
        }
        if action == TeachAction::Open || action == TeachAction::Press(RIGHT) {
            selected = false;
        } else if action == TeachAction::Press(A)
            && obs.menu.as_ref().is_some_and(|m| {
                m.cursor_line
                    .split_once('\u{25b6}')
                    .is_some_and(|(_, label)| {
                        label.trim() == item || label.trim().ends_with(&format!(" {item}"))
                    })
            })
        {
            selected = true;
        }
        if action == TeachAction::Press(UP) && risen < RISE {
            risen += 1;
        }
        obs = match action {
            TeachAction::Done => {
                for _ in 0..40 {
                    if obs.scene == Scene::Overworld && obs.menu.is_none() {
                        return Ok(obs);
                    }
                    obs = driver.run(&press(B))?;
                }
                return Err(format!("Pack did not close after teaching {item}").into());
            }
            TeachAction::Open => driver.run(&[
                Segment {
                    keys: u16::from(START),
                    frames: 4,
                },
                Segment {
                    keys: 0,
                    frames: 30,
                },
            ])?,
            TeachAction::Press(keys) => {
                if keys == RIGHT {
                    seen_pockets.push(describe(&obs));
                    risen = 0;
                    pockets += 1;
                    if pockets > 12 {
                        return Err(format!(
                            "HM {item} not found in Pack: {} (seen={seen_pockets:?})",
                            describe(&obs)
                        )
                        .into());
                    }
                }
                let prev_cursor = obs.menu.as_ref().map(|m| m.cursor_line.clone());
                let mut next = driver.run(&[
                    Segment {
                        keys: u16::from(keys),
                        frames: 4,
                    },
                    Segment {
                        keys: 0,
                        frames: 20,
                    },
                ])?;
                for _ in 0..8 {
                    let opening = next.menu.is_none() && next.scene != Scene::Overworld;
                    if keys != A
                        || (next.menu.as_ref().map(|m| m.cursor_line.clone()) != prev_cursor
                            && !opening)
                    {
                        break;
                    }
                    next = driver.run(&[Segment {
                        keys: 0,
                        frames: 12,
                    }])?;
                }
                next
            }
        };
    }
    Err(format!(
        "Failed to teach {item} to slot {party_slot}: {}",
        describe(&obs)
    )
    .into())
}

fn world_dir_key(dir: WorldDir) -> u8 {
    match dir {
        WorldDir::North => UP,
        WorldDir::South => DOWN,
        WorldDir::West => LEFT,
        WorldDir::East => RIGHT,
    }
}

/// Solve and execute the Cianwood Gym boulder puzzle using
/// `crystal_puzzles::cianwood_gym_puzzle()` and `puzzle::solve_boulders`.
fn solve_cianwood_boulders(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    maps: &Maps,
    settings: &OlivineSettings,
) -> Result<(Observation, usize)> {
    let node = graph
        .map(maps.cianwood_gym)
        .ok_or("CIANWOOD_GYM missing from WorldGraph")?;
    let (puzzle_def, mut initial_state, goal) = cianwood_gym_puzzle();
    // Activate Strength on the central row boulder (4, 7) from (4, 8) facing UP.
    let approach = leg(
        driver,
        maps.cianwood_gym.to_walk_key(),
        Goal::Tile(4, 8),
        &[(4, 17), (5, 17)],
    )?;
    if approach.scene != Scene::Overworld {
        clear_with_prompts(driver, "C10", settings.battle_plan, PROMPT_BUDGET)?;
    }
    let mut obs = clear_with_prompts(driver, "C10", settings.battle_plan, PROMPT_BUDGET)?.0;
    if walk::map_key(&obs) != Some(maps.cianwood_gym.to_walk_key()) {
        return Ok((obs, 0));
    }
    if at(&obs) != Some((4, 8)) {
        obs = leg(
            driver,
            maps.cianwood_gym.to_walk_key(),
            Goal::Tile(4, 8),
            &[(4, 17), (5, 17)],
        )?;
        if obs.scene != Scene::Overworld {
            obs = clear_with_prompts(driver, "C10", settings.battle_plan, PROMPT_BUDGET)?.0;
        }
    }
    if let Some((x, y)) = at(&obs) {
        initial_state.player = (x as u8, y as u8);
    }
    let steps = puzzle::solve_boulders(
        node,
        &puzzle_def,
        &initial_state,
        &goal,
        &Capabilities {
            strength: true,
            ..Capabilities::none()
        },
    )
    .ok_or("puzzle::solve_boulders found no solution for CIANWOOD_GYM")?;

    if at(&obs) == Some((4, 8)) {
        walk::tap(driver, UP)?;
        driver.run(&press(A))?;
        let _ = answer_field_move_prompt(driver, "STRENGTH", PROMPT_BUDGET);
    }

    let mut count = 0usize;
    for step in steps.iter().take(MAX_BOULDER_STEPS) {
        obs = clear_with_prompts(driver, "C10", settings.battle_plan, PROMPT_BUDGET)?.0;
        if walk::map_key(&obs) != Some(maps.cianwood_gym.to_walk_key()) {
            return Ok((obs, count));
        }
        match *step {
            BoulderStep::Walk { direction, to } => {
                if at(&obs) != Some((i32::from(to.0), i32::from(to.1))) {
                    let moved = walk::tap(driver, world_dir_key(direction))?;
                    if moved.scene != Scene::Overworld {
                        clear_with_prompts(driver, "C10", settings.battle_plan, PROMPT_BUDGET)?;
                    }
                }
            }
            BoulderStep::Push {
                direction,
                boulder_from,
                ..
            } => {
                let (dx, dy) = direction.delta();
                let stand = (
                    (i32::from(boulder_from.0) - dx) as u8,
                    (i32::from(boulder_from.1) - dy) as u8,
                );
                if at(&obs) != Some((i32::from(stand.0), i32::from(stand.1))) {
                    let walked = leg(
                        driver,
                        maps.cianwood_gym.to_walk_key(),
                        Goal::Tile(stand.0, stand.1),
                        &[(4, 17), (5, 17)],
                    )?;
                    if walked.scene != Scene::Overworld {
                        clear_with_prompts(driver, "C10", settings.battle_plan, PROMPT_BUDGET)?;
                    }
                }
                let dir_key = world_dir_key(direction);
                for _ in 0..4 {
                    obs = walk::tap(driver, dir_key)?;
                    if obs.scene != Scene::Overworld {
                        obs =
                            clear_with_prompts(driver, "C10", settings.battle_plan, PROMPT_BUDGET)?
                                .0;
                    }
                    if at(&obs) == Some((i32::from(boulder_from.0), i32::from(boulder_from.1))) {
                        break;
                    }
                }
                count += 1;
            }
        }
    }

    obs = leg(
        driver,
        maps.cianwood_gym.to_walk_key(),
        Goal::Tile(CIANWOOD_GYM_CHUCK_TILE.0, CIANWOOD_GYM_CHUCK_TILE.1),
        &[(4, 17), (5, 17)],
    )?;
    if obs.scene != Scene::Overworld {
        obs = clear_with_prompts(driver, "C10", settings.battle_plan, PROMPT_BUDGET)?.0;
    }
    Ok((obs, count))
}

fn find_npc(area: &[String], keep: impl Fn(i32, i32) -> bool) -> Option<(i32, i32)> {
    for (row_idx, row) in area.iter().enumerate() {
        for (col_idx, &cell) in row.as_bytes().iter().enumerate() {
            if cell != b'o' {
                continue;
            }
            let x = col_idx as i32 - AREA_BORDER;
            let y = row_idx as i32 - AREA_BORDER;
            if keep(x, y) {
                return Some((x, y));
            }
        }
    }
    None
}

fn talk_to_chucks_wife(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    maps: &Maps,
    settings: &OlivineSettings,
) -> Result<Observation> {
    let mut obs = graph.follow_route(driver, maps.cianwood, &Capabilities::none(), &[], 24)?;
    if has_hm02_fly(&obs) == Some(true) {
        return Ok(obs);
    }
    // Walk near Chuck's wife (obj 10, spawns at (10, 46), mv=WALK_LEFT_RIGHT).
    let _ = leg(driver, maps.cianwood.to_walk_key(), Goal::Tile(10, 45), &[]);
    obs = driver.run(&[Segment { keys: 0, frames: 4 }])?;
    for _ in 0..5 {
        if has_hm02_fly(&obs) == Some(true) {
            return Ok(obs);
        }
        let Some(npc) = obs.area.as_deref().and_then(|area| {
            find_npc(area, |x, y| (6..=15).contains(&x) && (44..=48).contains(&y))
        }) else {
            break;
        };
        let mut talked = false;
        for (dx, dy, toward) in [(0, -1, DOWN), (0, 1, UP), (-1, 0, RIGHT), (1, 0, LEFT)] {
            let (tx, ty) = (npc.0 + dx, npc.1 + dy);
            if !(0..=255).contains(&tx) || !(0..=255).contains(&ty) {
                continue;
            }
            if obs.area.as_deref().is_some_and(|a| cell(a, tx, ty) == b'.') {
                let standing = leg(
                    driver,
                    maps.cianwood.to_walk_key(),
                    Goal::Tile(tx as u8, ty as u8),
                    &[(8, 43)],
                )?;
                if walk::map_key(&standing) == Some(maps.cianwood.to_walk_key())
                    && at(&standing) == Some((tx, ty))
                {
                    walk::tap(driver, toward)?;
                    driver.run(&press(A))?;
                    obs = clear_with_prompts(driver, "C11", settings.battle_plan, PROMPT_BUDGET)?.0;
                    talked = true;
                    break;
                }
            }
        }
        if !talked {
            obs = driver.run(&[Segment {
                keys: 0,
                frames: 24,
            }])?;
        }
    }
    Ok(obs)
}

/// Check the Crystal build and grouped map ID for the C7 and C8 routes.
/// The caller must also verify the scene and campaign prerequisites.
pub fn supported_start(obs: &Observation) -> bool {
    let Some(here) = walk::map_key(obs).and_then(WorldMapKey::from_walk_key) else {
        return false;
    };
    obs.game_id == Game::Crystal.id()
        && [
            "ECRUTEAK_GYM",
            "ECRUTEAK_CITY",
            "ECRUTEAK_POKECENTER_1F",
            "ROUTE_38_ECRUTEAK_GATE",
            "ROUTE_38",
            "ROUTE_39",
            "OLIVINE_CITY",
            "OLIVINE_POKECENTER_1F",
            "OLIVINE_CAFE",
            "OLIVINE_LIGHTHOUSE_1F",
            "OLIVINE_LIGHTHOUSE_2F",
            "OLIVINE_LIGHTHOUSE_3F",
            "OLIVINE_LIGHTHOUSE_4F",
            "OLIVINE_LIGHTHOUSE_5F",
            "OLIVINE_LIGHTHOUSE_6F",
        ]
        .iter()
        .any(|name| key(name).is_ok_and(|map| map == here.to_walk_key()))
}

fn ecruteak_exit_capabilities(graph: &WorldGraph) -> Capabilities {
    let mut caps = Capabilities::none();
    if let Ok(gym) = key("ECRUTEAK_GYM")
        .and_then(|k| WorldMapKey::from_walk_key(k).ok_or_else(|| "ungrouped map".into()))
        && let Some(node) = graph.map(gym)
    {
        for warp in &node.warps {
            // Skip Crystal's solid-floor leftover warp 8 at (6, 7) (0x00)
            // and every pit warp so we walk straight out the gym door.
            if warp.dest_map == gym && warp.dest_warp_id == 3 && warp.warp_id != 3 {
                caps.blocked_warps.insert((gym, (warp.x, warp.y)));
            }
        }
    }
    caps
}

/// Travel west from Ecruteak and collect HM04 from the Olivine Cafe sailor (C7).
pub fn collect_strength(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    settings: &OlivineSettings,
) -> Result<Observation> {
    let first = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    if first.game_id != Game::Crystal.id() {
        return Err("Episode 4 Olivine/Cianwood play is English Crystal 1.1 only".into());
    }
    let maps = Maps::new()?;
    let obs = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    if let Ok(gym) = key("ECRUTEAK_GYM")
        && walk::map_key(&obs) == Some(gym)
    {
        graph.follow_route(
            driver,
            maps.olivine_center,
            &ecruteak_exit_capabilities(graph),
            &[],
            24,
        )?;
    }
    // C7: Route 38 -> Route 39 -> Olivine City -> Olivine Cafe sailor (HM04 Strength).
    graph.follow_route(driver, maps.olivine_center, &Capabilities::none(), &[], 24)?;
    let mut obs = heal(driver, maps.olivine_center.to_walk_key())?;
    if has_hm04_strength(&obs) != Some(true) {
        graph.follow_route(driver, maps.olivine_cafe, &Capabilities::none(), &[], 24)?;
        let _ = talk_adjacent_with_prompts(
            driver,
            maps.olivine_cafe.to_walk_key(),
            &[((4, 4), UP), ((5, 3), LEFT)],
            &[(2, 7), (3, 7)],
            "C7",
            settings.battle_plan,
        )?;
        obs = driver.run(&[Segment {
            keys: 0,
            frames: 16,
        }])?;
    }
    Ok(obs)
}

/// Ask Jasmine about the sick Ampharos (C8) and return the observation
/// from Olivine City after descending the lighthouse.
pub fn lighthouse_request(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    settings: &OlivineSettings,
) -> Result<Observation> {
    let maps = Maps::new()?;
    // C8: Olivine Lighthouse 1F -> 6F -> Jasmine asks for SecretPotion.
    graph.follow_route(
        driver,
        maps.olivine_center,
        &ecruteak_exit_capabilities(graph),
        &[],
        24,
    )?;
    let obs = heal(driver, maps.olivine_center.to_walk_key())?;
    if has_jasmine_asked(&obs) != Some(true) {
        climb_lighthouse_to_6f(driver, graph, &maps, settings, "C8")?;
        let _ = talk_adjacent_with_prompts(
            driver,
            maps.lh_6f.to_walk_key(),
            &[((8, 9), UP), ((7, 8), RIGHT)],
            &[(9, 15), (16, 5), (17, 5)],
            "C8",
            settings.battle_plan,
        )?;
        driver.run(&[Segment {
            keys: 0,
            frames: 16,
        }])?;
        return descend_lighthouse_to_olivine(driver, graph, &maps, settings, "C8");
    }
    Ok(obs)
}

/// Start a report with no inferred progress or actions.
pub fn new_report() -> Episode4Report {
    Episode4Report {
        final_map: None,
        lead_level: None,
        got_hm04_strength: false,
        jasmine_asked_for_medicine: false,
        caught_helper_species: None,
        fish_casts: 0,
        taught_surf_slot: None,
        taught_strength_slot: None,
        got_secretpotion: false,
        gave_secretpotion_to_jasmine: false,
        storm_badge: false,
        got_hm02_fly: false,
        mineral_badge: false,
        c7_status: MilestoneStatus::Unknown,
        c8_status: MilestoneStatus::Unknown,
        c9_status: MilestoneStatus::Unknown,
        c10_status: MilestoneStatus::Unknown,
        c11_status: MilestoneStatus::Unknown,
        c12_status: MilestoneStatus::Unknown,
        c9_prompt_rules: Vec::new(),
        c12_prompt_rules: Vec::new(),
        chuck_attempts: 0,
        jasmine_attempts: 0,
        chuck_checkpoint_id: None,
        jasmine_checkpoint_id: None,
        boulder_pushes: 0,
        mart_spent: 0,
        blocker_note: None,
    }
}

/// Refresh progress from the latest observation while retaining action evidence.
pub fn update_report(report: &mut Episode4Report, obs: &Observation) {
    let statuses = evaluate_episode4(obs).unwrap_or([MilestoneStatus::Unknown; 6]);
    [
        report.c7_status,
        report.c8_status,
        report.c9_status,
        report.c10_status,
        report.c11_status,
        report.c12_status,
    ] = statuses;
    report.got_hm04_strength = report.c7_status == MilestoneStatus::Done;
    report.jasmine_asked_for_medicine = report.c8_status == MilestoneStatus::Done;
    report.got_secretpotion = report.c9_status == MilestoneStatus::Done;
    report.storm_badge = report.c10_status == MilestoneStatus::Done;
    report.got_hm02_fly = report.c11_status == MilestoneStatus::Done;
    report.gave_secretpotion_to_jasmine = has_delivered_secretpotion(obs) == Some(true);
    report.mineral_badge = report.c12_status == MilestoneStatus::Done;
    report.final_map = obs.location.as_ref().and_then(|l| l.map.clone());
    report.lead_level = lead_level(obs);
}

/// Check the grouped map at each sea leg boundary, including the landing
/// checkpoint when the requested goal is already complete.
pub fn supported_sea_start(obs: &Observation, id: &str) -> bool {
    if obs.game_id != Game::Crystal.id() {
        return false;
    }
    let Some(here) = walk::map_key(obs).and_then(WorldMapKey::from_walk_key) else {
        return false;
    };
    let Ok(maps) = Maps::new() else {
        return false;
    };
    match id {
        "C9" => {
            [maps.olivine, maps.olivine_center].contains(&here)
                || (here == maps.cianwood_pharmacy && has_secretpotion(obs) == Some(true))
        }
        "C10" => {
            [maps.cianwood_pharmacy, maps.cianwood, maps.cianwood_center].contains(&here)
                || (here == maps.cianwood_gym && has_storm_badge(obs) == Some(true))
        }
        "C11" => [maps.cianwood_gym, maps.cianwood].contains(&here),
        "C12" => {
            [
                maps.cianwood_pharmacy,
                maps.cianwood_center,
                maps.cianwood_gym,
                maps.cianwood,
            ]
            .contains(&here)
                || (here == maps.olivine_gym && has_mineral_badge(obs) == Some(true))
        }
        _ => false,
    }
}

pub(crate) fn machine_learners(habitats: &Habitats, move_id: u8, slot: u8) -> Result<Vec<u8>> {
    if habitats.hm_slot(move_id) != Some(slot) {
        return Err("Unverified Crystal HM slot".into());
    }
    Ok((1..=251)
        .filter(|&sp| habitats.can_learn(sp, move_id) == Some(true))
        .collect())
}

fn require_sea_moves(obs: &Observation) -> Result<()> {
    if find_move_knower(obs, MOVE_SURF).is_none() || find_move_knower(obs, MOVE_STRENGTH).is_none()
    {
        return Err("Surf and Strength must both be confirmed in the party before sailing".into());
    }
    Ok(())
}

fn fetch_secretpotion(
    driver: &mut impl SearchDriver,
    graph: &WorldGraph,
    settings: &OlivineSettings,
    report: &mut Episode4Report,
    planner: Option<&Planner>,
) -> Result<Observation> {
    let maps = Maps::new()?;
    let (surf_species, strength_species) = match planner {
        Some(planner) => (
            machine_learners(planner.habitats(), MOVE_SURF, HM03_SLOT)?,
            machine_learners(planner.habitats(), MOVE_STRENGTH, HM04_SLOT)?,
        ),
        None => (
            SURF_COMPATIBLE_SPECIES.to_vec(),
            STRENGTH_COMPATIBLE_SPECIES.to_vec(),
        ),
    };
    let surf_learner = |sp| surf_species.contains(&sp);
    let strength_learner = |sp| strength_species.contains(&sp);
    // Buy Great Balls + catch a Surf-capable Water helper via Old Rod + teach HM03/HM04.
    graph.follow_route(driver, maps.olivine_center, &Capabilities::none(), &[], 24)?;
    let mut obs = heal(driver, maps.olivine_center.to_walk_key())?;
    if obs.party.as_ref().is_none_or(Vec::is_empty) {
        return Err("Unread or empty party before preparing to sail".into());
    }
    if find_party_slot(&obs, surf_learner).is_none() && find_move_knower(&obs, MOVE_SURF).is_none()
    {
        if obs.party.as_ref().is_some_and(|party| party.len() >= 6) {
            return Err("Need an open party slot before fishing for a Surf user".into());
        }
        let (_, spent) = buy_balls_olivine(
            driver,
            graph,
            &maps,
            settings.target_poke_balls,
            planner.map(Planner::shops),
        )?;
        report.mart_spent = spent;
        let (after_fish, caught_sp, casts) =
            fish_for_water_helper(driver, graph, &maps, settings, spent, &surf_species)?;
        obs = after_fish;
        report.caught_helper_species = caught_sp;
        report.fish_casts = casts;
    }

    if find_move_knower(&obs, MOVE_SURF).is_none() {
        let slot = find_party_slot(&obs, surf_learner)
            .ok_or("No Surf learner confirmed in the party after fishing")?;
        obs = teach_hm_to_slot(driver, slot, "SURF", MOVE_SURF, HM03_SLOT, &surf_species)?;
        report.taught_surf_slot = Some(slot);
    }

    if find_move_knower(&obs, MOVE_STRENGTH).is_none() {
        // Prefer teaching Strength to a non-lead helper (e.g. Krabby) so the
        // starter's combat moveset stays intact; fall back to any learner.
        let strength_slot = obs
            .party
            .as_ref()
            .and_then(|party| {
                party
                    .iter()
                    .enumerate()
                    .skip(1)
                    .find(|(_, m)| !m.egg && strength_learner(m.species_index))
                    .map(|(idx, _)| idx)
            })
            .or_else(|| find_party_slot(&obs, strength_learner));
        if let Some(slot) = strength_slot {
            obs = teach_hm_to_slot(
                driver,
                slot,
                "STRENGTH",
                MOVE_STRENGTH,
                HM04_SLOT,
                &strength_species,
            )?;
            report.taught_strength_slot = Some(slot);
        }
    }

    // C9: Surf Route 40 -> Route 41 -> Cianwood City -> Pharmacy (SecretPotion).
    if has_secretpotion(&obs) != Some(true) {
        require_sea_moves(&obs)?;
        surf_olivine_to_cianwood(driver, graph, &maps, settings, "C9")?;
        graph.follow_route(driver, maps.cianwood_center, &Capabilities::none(), &[], 24)?;
        heal(driver, maps.cianwood_center.to_walk_key())?;
        graph.follow_route(
            driver,
            maps.cianwood_pharmacy,
            &Capabilities::none(),
            &[],
            24,
        )?;
        let (_, rules) = talk_adjacent_with_prompts(
            driver,
            maps.cianwood_pharmacy.to_walk_key(),
            &[((2, 4), UP), ((1, 3), RIGHT), ((2, 2), DOWN)],
            &[(2, 7), (3, 7)],
            "C9",
            settings.battle_plan,
        )?;
        report.c9_prompt_rules = rules;
        obs = driver.run(&[Segment {
            keys: 0,
            frames: 16,
        }])?;
    }
    Ok(obs)
}

fn earn_storm_badge(
    driver: &mut impl SearchDriver,
    graph: &WorldGraph,
    settings: &OlivineSettings,
    mut obs: Observation,
    report: &mut Episode4Report,
) -> Result<Observation> {
    let maps = Maps::new()?;
    // C10: Cianwood Gym boulder puzzle -> Chuck -> Storm Badge.
    let mut attempts = 0u8;
    while has_storm_badge(&obs) != Some(true) && attempts < settings.max_gym_tries {
        attempts += 1;
        graph.follow_route(driver, maps.cianwood_center, &Capabilities::none(), &[], 24)?;
        heal(driver, maps.cianwood_center.to_walk_key())?;
        graph.follow_route(driver, maps.cianwood_gym, &Capabilities::none(), &[], 24)?;
        let (at_chuck, pushes) = solve_cianwood_boulders(driver, graph, &maps, settings)?;
        report.boulder_pushes = report.boulder_pushes.max(pushes);
        if walk::map_key(&at_chuck) == Some(maps.cianwood_gym.to_walk_key()) {
            let _ = walk::tap(driver, UP)?;
            if report.chuck_checkpoint_id.is_none() {
                report.chuck_checkpoint_id = driver.checkpoint("before-chuck").ok();
            }
            driver.run(&press(A))?;
            clear_with_prompts(driver, "C10", settings.battle_plan, PROMPT_BUDGET)?;
            obs = driver.run(&[Segment {
                keys: 0,
                frames: 16,
            }])?;
        } else {
            obs = at_chuck;
        }
    }
    report.chuck_attempts = attempts;
    Ok(obs)
}

fn earn_mineral_badge(
    driver: &mut impl SearchDriver,
    graph: &WorldGraph,
    settings: &OlivineSettings,
    report: &mut Episode4Report,
) -> Result<Observation> {
    let maps = Maps::new()?;
    graph.follow_route(driver, maps.cianwood_center, &Capabilities::none(), &[], 24)?;
    heal(driver, maps.cianwood_center.to_walk_key())?;
    surf_cianwood_to_olivine(driver, graph, &maps, settings, "C12")?;
    graph.follow_route(driver, maps.olivine_center, &Capabilities::none(), &[], 24)?;
    let mut obs = heal(driver, maps.olivine_center.to_walk_key())?;
    if has_delivered_secretpotion(&obs) != Some(true) {
        climb_lighthouse_to_6f(driver, graph, &maps, settings, "C12")?;
        let (_, rules) = talk_adjacent_with_prompts(
            driver,
            maps.lh_6f.to_walk_key(),
            &[((8, 9), UP), ((7, 8), RIGHT)],
            &[(9, 15), (16, 5), (17, 5)],
            "C12",
            settings.battle_plan,
        )?;
        report.c12_prompt_rules = rules;
        driver.run(&[Segment {
            keys: 0,
            frames: 16,
        }])?;
        obs = descend_lighthouse_to_olivine(driver, graph, &maps, settings, "C12")?;
    }
    if has_delivered_secretpotion(&obs) != Some(true) {
        return Err("Medicine delivery was not confirmed after leaving the lighthouse".into());
    }

    let mut j_attempts = 0u8;
    while has_mineral_badge(&obs) != Some(true) && j_attempts < settings.max_gym_tries {
        j_attempts += 1;
        graph.follow_route(driver, maps.olivine_center, &Capabilities::none(), &[], 24)?;
        heal(driver, maps.olivine_center.to_walk_key())?;
        graph.follow_route(driver, maps.olivine_gym, &Capabilities::none(), &[], 24)?;
        let at_j = leg(
            driver,
            maps.olivine_gym.to_walk_key(),
            Goal::Tile(5, 4),
            &[(4, 15), (5, 15)],
        )?;
        if walk::map_key(&at_j) == Some(maps.olivine_gym.to_walk_key()) {
            let _ = walk::tap(driver, UP)?;
            if report.jasmine_checkpoint_id.is_none() {
                report.jasmine_checkpoint_id = driver.checkpoint("before-jasmine").ok();
            }
            driver.run(&press(A))?;
            clear_with_prompts(driver, "C12", settings.battle_plan, PROMPT_BUDGET)?;
            obs = driver.run(&[Segment {
                keys: 0,
                frames: 16,
            }])?;
        } else {
            obs = at_j;
        }
    }
    report.jasmine_attempts = j_attempts;
    Ok(obs)
}

/// Attempt one sea leg after the caller checks the scene and campaign
/// prerequisites. Verify the returned facts before recording completion,
/// especially for the optional Fly visit and the two bounded gym fights.
pub(crate) fn sea_step<D: SearchDriver>(
    driver: &mut D,
    graph: &WorldGraph,
    settings: &OlivineSettings,
    id: &str,
    current: Observation,
    report: &mut Episode4Report,
    planner: Option<&Planner>,
) -> Result<Observation> {
    if !supported_sea_start(&current, id) {
        return Err(format!("Unsupported sea route start for {id}").into());
    }
    let facts = current
        .story_facts
        .as_ref()
        .ok_or("Missing sea route facts")?;
    let state = evaluate_campaign(CRYSTAL_CAMPAIGN, facts);
    match state.statuses[id] {
        MilestoneStatus::Done => {
            update_report(report, &current);
            return Ok(current);
        }
        MilestoneStatus::Unknown => return Err(format!("Unread proof for {id}").into()),
        MilestoneStatus::Pending => {}
    }
    if !state.unlocked_next.iter().any(|next| next == id) {
        return Err(format!("Locked sea route milestone {id}").into());
    }
    let obs = match id {
        "C9" => fetch_secretpotion(driver, graph, settings, report, planner)?,
        "C10" => earn_storm_badge(driver, graph, settings, current, report)?,
        "C11" if has_storm_badge(&current) == Some(true) => {
            talk_to_chucks_wife(driver, graph, &Maps::new()?, settings)?
        }
        "C12" if has_secretpotion(&current) == Some(true) => {
            earn_mineral_badge(driver, graph, settings, report)?
        }
        _ => return Err(format!("Missing prerequisite for {id}").into()),
    };
    update_report(report, &obs);
    Ok(obs)
}

/// Run Episode 4 (`C7` HM04 Strength -> `C8` Lighthouse 6F Jasmine -> real
/// Old Rod helper catch + HM03 Surf / HM04 Strength teaching -> `C9` Cianwood
/// SecretPotion -> `C10` Cianwood Gym Storm Badge -> `C11` HM02 Fly -> `C12`
/// Lighthouse SecretPotion delivery & Olivine Gym Mineral Badge).
pub fn run_episode4<D: SearchDriver>(
    driver: &mut D,
    graph: &WorldGraph,
    settings: &OlivineSettings,
) -> Result<(Observation, Episode4Report)> {
    let mut report = new_report();
    collect_strength(driver, graph, settings)?;
    let lighthouse = lighthouse_request(driver, graph, settings)?;
    let mut obs = sea_step(driver, graph, settings, "C9", lighthouse, &mut report, None)?;
    if !settings.stop_after_c9 {
        obs = sea_step(driver, graph, settings, "C10", obs, &mut report, None)?;
        if report.storm_badge {
            obs = sea_step(driver, graph, settings, "C11", obs, &mut report, None)?;
        }
        if report.got_secretpotion && report.storm_badge {
            obs = sea_step(driver, graph, settings, "C12", obs, &mut report, None)?;
        }
    }
    Ok((obs, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::crystal_facts::{CRYSTAL_FLAGS, JOHTO_BADGE_FOG, JOHTO_BADGE_PLAIN},
        story::StoryFacts,
        testkit::{mon, overworld},
    };
    use std::collections::BTreeMap;

    #[test]
    fn sea_machine_compatibility_requires_verified_hm_slots() {
        let tables = Habitats::synthetic(vec![], &[156]);
        assert_eq!(
            machine_learners(&tables, MOVE_SURF, HM03_SLOT).unwrap(),
            vec![156]
        );
        assert!(machine_learners(&tables, MOVE_SURF, HM04_SLOT).is_err());
        assert!(machine_learners(&tables, MOVE_STRENGTH, HM04_SLOT).is_err());
    }

    #[test]
    fn sailing_requires_both_moves_on_non_eggs() {
        let mut swimmer = mon(98, [0, 0], 20);
        swimmer.moves.ids[0] = MOVE_SURF;
        let mut helper = mon(156, [0, 0], 20);
        helper.moves.ids[0] = MOVE_STRENGTH;
        let mut obs = overworld(vec![swimmer, helper], 0);
        assert!(require_sea_moves(&obs).is_ok());
        obs.party.as_mut().unwrap()[1].egg = true;
        assert!(require_sea_moves(&obs).is_err());
        obs.party.as_mut().unwrap()[1].egg = false;
        obs.party.as_mut().unwrap()[0].moves.ids[0] = 0;
        assert!(require_sea_moves(&obs).is_err());
        obs.party = None;
        assert!(require_sea_moves(&obs).is_err());
    }

    #[test]
    fn great_ball_order_uses_olivine_clerk_price_only() {
        let obs = overworld(vec![], 0);
        let map = Maps::new().unwrap().olivine_mart;
        let mut clerk = Shop::unconditional(map, vec![(ITEM_GREAT_BALL, 550)]);
        let price = |shops: &[Shop]| great_ball_price(shops, map, &obs);
        assert_eq!(price(std::slice::from_ref(&clerk)).unwrap(), 550);
        assert!(price(&[clerk.clone(), clerk.clone()]).is_err());
        clerk.clerk = (1, 4);
        assert!(price(std::slice::from_ref(&clerk)).is_err());
        clerk.clerk = (1, 3);
        clerk.items.clear();
        assert!(price(&[clerk]).is_err());
    }

    #[test]
    fn great_ball_purchase_requires_stock_and_money_deltas_above_floor() {
        use crate::{
            observation::{ItemCount, Player},
            story::Pockets,
        };
        let stock = |money, count| {
            let mut obs = overworld(vec![], 0);
            obs.player = Some(Player {
                name: String::new(),
                trainer_id: 0,
                money,
                badges: 4,
            });
            obs.bag = None;
            obs.pockets = Some(Pockets {
                balls: Some(vec![ItemCount {
                    item: ITEM_GREAT_BALL,
                    count,
                }]),
                ..Pockets::default()
            });
            obs
        };
        let before = stock(1300, 1);
        let verify = |a: &Observation, b: &Observation| verify_ball_purchase(a, b, 550, 1100);
        assert!(verify(&before, &stock(200, 3)).is_ok());
        assert!(verify(&before, &stock(201, 3)).is_err());
        assert!(verify(&before, &stock(200, 2)).is_err());
        assert!(verify(&stock(1299, 1), &stock(199, 3)).is_err());
        let mut unread = before.clone();
        unread.pockets = None;
        assert!(verify(&unread, &stock(200, 3)).is_err());
        assert!(verify(&before, &unread).is_err());
    }

    #[test]
    fn olivine_starts_require_crystal_and_grouped_route_ids() {
        let mut obs = overworld(vec![], 0);
        obs.game_id = Game::Crystal.id().into();
        for name in [
            "ECRUTEAK_GYM",
            "ECRUTEAK_CITY",
            "ROUTE_38_ECRUTEAK_GATE",
            "ROUTE_39",
            "OLIVINE_CAFE",
            "OLIVINE_LIGHTHOUSE_6F",
            "OLIVINE_CITY",
        ] {
            let location = obs.location.as_mut().unwrap();
            location.map = None;
            (location.map_group, location.map_id) = key(name).unwrap();
            assert!(supported_start(&obs), "{name}");
        }
        obs.game_id.clear();
        assert!(!supported_start(&obs));
        obs.game_id = Game::Crystal.id().into();
        let location = obs.location.as_mut().unwrap();
        location.map = Some("OLIVINE_CITY".into());
        (location.map_group, location.map_id) = key("CIANWOOD_CITY").unwrap();
        assert!(!supported_start(&obs));
        obs.location.as_mut().unwrap().map_group = None;
        assert!(!supported_start(&obs));
    }

    #[test]
    fn sea_routes_require_grouped_boundary_maps() {
        let mut obs = overworld(vec![], 0);
        obs.game_id = Game::Crystal.id().into();
        for (map, id, other) in [
            ("OLIVINE_CITY", "C9", "C10"),
            ("CIANWOOD_PHARMACY", "C10", "C11"),
            ("CIANWOOD_GYM", "C11", "C9"),
            ("CIANWOOD_CITY", "C12", "C9"),
        ] {
            let loc = obs.location.as_mut().unwrap();
            loc.map = Some("OLIVINE_CITY".into());
            (loc.map_group, loc.map_id) = key(map).unwrap();
            assert!(supported_sea_start(&obs, id));
            assert!(!supported_sea_start(&obs, other));
            assert!(!supported_sea_start(&obs, "C8"));
        }
        obs.game_id.clear();
        assert!(!supported_sea_start(&obs, "C12"));
        obs.game_id = Game::Crystal.id().into();
        obs.location.as_mut().unwrap().map_group = None;
        assert!(!supported_sea_start(&obs, "C12"));
    }

    #[test]
    fn episode4_helpers_evaluate_c7_through_c12_from_story_facts() {
        let mut obs = overworld(vec![mon(157, [0x22, 0x22], 90)], 1);
        let mut flags = BTreeMap::new();
        for spec in CRYSTAL_FLAGS {
            let set = matches!(
                spec.name,
                "cleared_sudowoodo"
                    | "released_beasts"
                    | "got_hm03_surf"
                    | "got_hm04_strength"
                    | "jasmine_asked_for_medicine"
                    | "got_secretpotion"
                    | "gave_secretpotion_to_jasmine"
                    | "got_hm02_fly"
            );
            flags.insert(spec.name.to_owned(), set);
        }
        obs.story_facts = Some(StoryFacts {
            flags,
            johto_badges: Some(
                JOHTO_BADGE_PLAIN | JOHTO_BADGE_FOG | JOHTO_BADGE_STORM | JOHTO_BADGE_MINERAL,
            ),
            kanto_badges: Some(0),
            pokegear_flags: Some(0),
            indigo_fly_unlocked: Some(false),
            weekday: None,
        });
        assert_eq!(has_hm04_strength(&obs), Some(true));
        assert_eq!(has_jasmine_asked(&obs), Some(true));
        assert_eq!(has_secretpotion(&obs), Some(true));
        assert_eq!(has_delivered_secretpotion(&obs), Some(true));
        assert_eq!(has_storm_badge(&obs), Some(true));
        assert_eq!(has_hm02_fly(&obs), Some(true));
        assert_eq!(has_mineral_badge(&obs), Some(true));
        assert_eq!(evaluate_episode4(&obs), Some([MilestoneStatus::Done; 6]));

        obs.game_id = Game::Crystal.id().into();
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = key("OLIVINE_GYM").unwrap();
        assert!(supported_sea_start(&obs, "C12"));
        let mut report = new_report();
        report.fish_casts = 4;
        update_report(&mut report, &obs);
        assert!(report.got_secretpotion && report.storm_badge && report.got_hm02_fly);
        assert!(report.gave_secretpotion_to_jasmine && report.mineral_badge);
        obs.story_facts.as_mut().unwrap().johto_badges = Some(JOHTO_BADGE_STORM);
        assert!(!supported_sea_start(&obs, "C12"));
        obs.story_facts = None;
        update_report(&mut report, &obs);
        assert_eq!(report.c12_status, MilestoneStatus::Unknown);
        assert!(!report.mineral_badge);
        assert_eq!(report.fish_casts, 4);
    }

    #[test]
    fn surf_and_strength_capability_tables_match_crystal_rom_learnsets() {
        assert!(is_surf_capable(98)); // Krabby
        assert!(is_strength_capable(98)); // Krabby learns both
        assert!(is_surf_capable(72)); // Tentacool
        assert!(!is_strength_capable(72));
        assert!(!is_surf_capable(129)); // Magikarp learns no HMs
        assert!(is_strength_capable(156)); // Quilava
        assert!(!is_surf_capable(156));
    }

    #[test]
    fn plan_surf_crosses_water_and_avoids_blocked_whirlpools() {
        let b = AREA_BORDER as usize;
        let pad = "#".repeat(4 + 2 * b);
        let mut area = Vec::new();
        for _ in 0..b {
            area.push(pad.clone());
        }
        // 4x3 inner grid surrounded by AREA_BORDER walls, with open water south
        // of column 2..=3 on the first border row.
        area.push(format!("{}....{}", "#".repeat(b), "#".repeat(b)));
        area.push(format!("{}~~~~{}", "#".repeat(b), "#".repeat(b)));
        area.push(format!("{}~#~~{}", "#".repeat(b), "#".repeat(b)));
        area.push(format!("{}##~~{}", "#".repeat(b), "#".repeat(b)));
        for _ in 0..(b - 1) {
            area.push(pad.clone());
        }
        assert_eq!(
            plan_surf(&area, (1, 1), Goal::Edge(DOWN), &[(2, 3)]),
            Some(RIGHT)
        );
        assert_eq!(plan_surf(&area, (1, 1), Goal::Tile(3, 2), &[]), Some(RIGHT));
    }

    #[test]
    fn a_machine_and_a_readable_move_cursor_are_required_for_replacement() {
        let mut helper = mon(98, [0x11, 0x11], 30);
        helper.moves.ids = [145, 43, MOVE_SURF, MOVE_STRENGTH];
        let mut obs = overworld(vec![helper], 0);
        let mut choose = |label: &str, index, selected| {
            let line = format!("\u{25b6}{label}");
            obs.menu = Some(crate::observation::Menu {
                cursor_line: line.clone(),
                current_item: index,
                max_item: 4,
            });
            obs.screen_text = Some(if label == "USE" {
                vec![line]
            } else {
                vec![line, "Which move".into()]
            });
            teach_move_for_slot(&obs, 0, "WHIRLPOOL", 250, false, selected)
        };
        assert_ne!(choose("USE", 1, false), TeachAction::Press(A));
        assert_eq!(choose("USE", 1, true), TeachAction::Press(A));
        assert_ne!(choose("BUBBLE", 1, false), TeachAction::Press(A));
        for index in [0, 5] {
            assert_ne!(choose("BUBBLE", index, true), TeachAction::Press(A));
        }
        assert_eq!(choose("BUBBLE", 1, true), TeachAction::Press(A));
    }

    #[test]
    fn teach_move_for_slot_selects_helper_slot_and_refuses_not_able() {
        let mut lead = mon(157, [0x22, 0x22], 90);
        lead.moves.ids = [MOVE_SURF, 0, 0, 0];
        let mut helper = mon(98, [0x11, 0x11], 30);
        helper.moves.ids = [11, 0, 0, 0];
        let mut obs = overworld(vec![lead, helper], 1);
        obs.scene = Scene::TextOrMenu;
        obs.screen_text = Some(vec![
            "TYPHLOSION".into(),
            " NOT ABLE".into(),
            "▶KRABBY".into(),
            " ABLE".into(),
            "Teach which".into(),
        ]);
        obs.menu = Some(crate::observation::Menu {
            cursor_line: "▶KRABBY".into(),
            current_item: 2,
            max_item: 2,
        });
        assert_eq!(
            teach_move_for_slot(&obs, 1, "SURF", MOVE_SURF, false, false),
            TeachAction::Press(A)
        );
        obs.menu.as_mut().unwrap().current_item = 1;
        obs.screen_text = Some(vec![
            "▶TYPHLOSION".into(),
            " NOT ABLE".into(),
            "KRABBY".into(),
            " ABLE".into(),
            "Teach which".into(),
        ]);
        assert_eq!(
            teach_move_for_slot(&obs, 1, "SURF", MOVE_SURF, false, false),
            TeachAction::Press(DOWN)
        );
        assert_eq!(
            teach_move_for_slot(&obs, 0, "SURF", MOVE_SURF, false, false),
            TeachAction::Done
        );
        // Leading-space TM/HM rows scroll down instead of exiting the pocket.
        obs.screen_text = Some(vec![
            " 02▶HEADBUTT".into(),
            " 30 SHADOW BALL".into(),
            " 31 MUD-SLAP".into(),
            " 45 ATTRACT".into(),
            " 49 FURY CUTTER".into(),
        ]);
        obs.menu = Some(crate::observation::Menu {
            cursor_line: " 02▶HEADBUTT".into(),
            current_item: 1,
            max_item: 7,
        });
        assert_eq!(
            teach_move_for_slot(&obs, 1, "SURF", MOVE_SURF, false, false),
            TeachAction::Press(DOWN)
        );
        // Cursor directly on H3▶SURF confirms with A.
        obs.screen_text = Some(vec![
            " H1 CUT".into(),
            " H3▶SURF".into(),
            " H4 STRENGTH".into(),
        ]);
        obs.menu = Some(crate::observation::Menu {
            cursor_line: " H3▶SURF".into(),
            current_item: 2,
            max_item: 3,
        });
        assert_eq!(
            teach_move_for_slot(&obs, 1, "SURF", MOVE_SURF, false, false),
            TeachAction::Press(A)
        );
    }
}
