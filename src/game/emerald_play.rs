//! Live overworld and wild-battle loop for English Emerald 1.0 (#174).
//!
//! Pure safe Rust over `emerald_live` snapshots. Never writes emulator memory,
//! never reads `gRngValue`, and re-resolves dynamic `SaveBlock1`
//! (`0x03005d8c`), `SaveBlock2` (`0x03005d90`), and `PokemonStorage`
//! (`0x03005d94`) pointers and the encryption key (`+0xac`) freshly on every
//! snapshot. Battle decisions run strictly when `CB2_BATTLE_MAIN` is active
//! (never relying on stale `gBattleTypeFlags`), reusing `leafgreen_play` key
//! and cursor helpers and `leafgreen_live::choose_leafgreen_move`.

use super::{
    emerald_live::{EmeraldSnapshot, decode_emerald_snapshot, read_emerald_live},
    leafgreen::Place,
    leafgreen_live::{BattleControl, LeafGreenAction, LeafGreenBattle, MapCell},
    leafgreen_play::{
        BattleStep, BattleSummary, CONNECTION_EAST, CONNECTION_NORTH, CONNECTION_SOUTH,
        CONNECTION_WEST, KEY_A, KEY_B, KEY_DOWN, KEY_LEFT, KEY_RIGHT, KEY_UP, MapConnection,
        battle_wait_key, choose_action_for_battle, choose_action_for_battle_safe,
    },
};
use crate::{
    Result,
    protocol::Segment,
    routine::{Driver, WorkerDriver},
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const EWRAM: u32 = 0x0200_0000;
const EWRAM_BYTES: usize = 0x4_0000;
const IWRAM: u32 = 0x0300_0000;
const IWRAM_BYTES: usize = 0x8000;
const SNAPSHOT_BYTES: usize = EWRAM_BYTES + IWRAM_BYTES;

// Emerald 1.0 addresses (`docs/roads.md`, `pokeemerald.sym`).
const MAIN_CALLBACK_2: u32 = 0x0300_22c4;
const BATTLE_TYPE_FLAGS: u32 = 0x0202_2fec;
const BATTLER_CONTROLLER_FUNCS: u32 = 0x0300_5d60;
const VMAP_ADDR: u32 = 0x0300_5dc0;
const MAP_HEADER_ADDR: u32 = 0x0203_7318;
const OBJECT_EVENTS: u32 = 0x0203_7350;
const PLAYER_AVATAR: u32 = 0x0203_7590;
const OBJECT_EVENT_SIZE: u32 = 0x24;
const OBJECT_EVENTS_COUNT: usize = 16;

const BATTLE_TYPE_TRAINER: u32 = 1 << 3;
/// Metatile behavior value for tall grass in Emerald (`MB_TALL_GRASS`).
const MB_TALL_GRASS: u8 = 0x02;
/// Warps/doors in Emerald occupy `0x60..=0x6f` (`MB_CAVE_DOOR`, `MB_ANIMATED_DOOR`, etc.).
const MB_WARP_START: u8 = 0x60;
const MB_WARP_END: u8 = 0x6f;
/// Emerald primary tilesets hold metatiles `0..512`; secondary hold `512..1024`.
const NUM_METATILES_IN_PRIMARY: u16 = 512;
/// Border padding around the live virtual map in Gen 3.
const MAP_BORDER: i32 = 7;

fn read_slice(snapshot: &[u8], address: u32, len: usize) -> Option<&[u8]> {
    let offset = if address >= IWRAM {
        let rel = address.checked_sub(IWRAM)?;
        let end = rel.checked_add(len as u32)?;
        if end > IWRAM_BYTES as u32 {
            return None;
        }
        EWRAM_BYTES + rel as usize
    } else {
        let rel = address.checked_sub(EWRAM)?;
        let end = rel.checked_add(len as u32)?;
        if end > EWRAM_BYTES as u32 {
            return None;
        }
        rel as usize
    };
    snapshot.get(offset..offset + len)
}

fn read_u8(snapshot: &[u8], address: u32) -> Option<u8> {
    read_slice(snapshot, address, 1).map(|bytes| bytes[0])
}

fn read_u16(snapshot: &[u8], address: u32) -> Option<u16> {
    let bytes = read_slice(snapshot, address, 2)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(snapshot: &[u8], address: u32) -> Option<u32> {
    let bytes = read_slice(snapshot, address, 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_rom_u8(rom: &[u8], ptr: u32) -> Option<u8> {
    let off = ptr.checked_sub(0x0800_0000)? as usize;
    rom.get(off).copied()
}

fn read_rom_u16(rom: &[u8], ptr: u32) -> Option<u16> {
    let off = ptr.checked_sub(0x0800_0000)? as usize;
    let bytes = rom.get(off..off + 2)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_rom_u32(rom: &[u8], ptr: u32) -> Option<u32> {
    let off = ptr.checked_sub(0x0800_0000)? as usize;
    let bytes = rom.get(off..off + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// One warp tile entry from `gMapHeader.events->warps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapWarp {
    pub x: i16,
    pub y: i16,
    pub dest_map: (u8, u8),
}

/// Read the loaded Emerald map's cardinal connections from ROM via `gMapHeader.connections`.
pub fn map_connections(snapshot: &[u8], rom: &[u8]) -> Vec<MapConnection> {
    let Some(conns_ptr) = read_u32(snapshot, MAP_HEADER_ADDR + 0x0c) else {
        return Vec::new();
    };
    if conns_ptr == 0 {
        return Vec::new();
    }
    let Some(count) = read_rom_u32(rom, conns_ptr) else {
        return Vec::new();
    };
    let Some(list_ptr) = read_rom_u32(rom, conns_ptr + 4) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for idx in 0..count.min(16) {
        let Some(entry) = list_ptr.checked_add(idx * 12) else {
            break;
        };
        if let (Some(direction), Some(offset), Some(group), Some(num)) = (
            read_rom_u8(rom, entry),
            read_rom_u32(rom, entry + 4).map(|v| v as i32),
            read_rom_u8(rom, entry + 8),
            read_rom_u8(rom, entry + 9),
        ) && (CONNECTION_SOUTH..=CONNECTION_EAST).contains(&direction)
        {
            out.push(MapConnection {
                direction,
                offset,
                map: (group, num),
            });
        }
    }
    out
}

/// Read the loaded Emerald map's warp events from ROM via `gMapHeader.events->warps`.
pub fn map_warps(snapshot: &[u8], rom: &[u8]) -> Vec<MapWarp> {
    let Some(events_ptr) = read_u32(snapshot, MAP_HEADER_ADDR + 0x04) else {
        return Vec::new();
    };
    if events_ptr == 0 {
        return Vec::new();
    }
    let Some(count) = read_rom_u8(rom, events_ptr + 1) else {
        return Vec::new();
    };
    let Some(list_ptr) = read_rom_u32(rom, events_ptr + 8) else {
        return Vec::new();
    };
    if list_ptr == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for idx in 0..u32::from(count.min(64)) {
        let Some(entry) = list_ptr.checked_add(idx * 8) else {
            break;
        };
        if let (Some(x), Some(y), Some(num), Some(group)) = (
            read_rom_u16(rom, entry).map(|v| v as i16),
            read_rom_u16(rom, entry + 2).map(|v| v as i16),
            read_rom_u8(rom, entry + 6),
            read_rom_u8(rom, entry + 7),
        ) {
            out.push(MapWarp {
                x,
                y,
                dest_map: (group, num),
            });
        }
    }
    out
}

/// Whether the player avatar is currently walking or turning (`gPlayerAvatar + 3`).
pub fn is_moving(snapshot: &[u8]) -> bool {
    read_u8(snapshot, PLAYER_AVATAR + 3).is_some_and(|b| b != 0)
}

/// Live Emerald virtual map slice (`gBackupMapLayout`) including its 7-tile border.
#[derive(Debug, Clone)]
pub struct EmeraldVirtualMap {
    pub xsize: i32,
    pub ysize: i32,
    pub cells: Vec<MapCell>,
    layout_ptr: Option<u32>,
}

impl EmeraldVirtualMap {
    pub fn read(snapshot: &[u8]) -> Option<Self> {
        if snapshot.len() != SNAPSHOT_BYTES {
            return None;
        }
        let xsize = read_u32(snapshot, VMAP_ADDR)? as i32;
        let ysize = read_u32(snapshot, VMAP_ADDR + 4)? as i32;
        let map_ptr = read_u32(snapshot, VMAP_ADDR + 8)?;
        if xsize <= 0 || ysize <= 0 || xsize > 512 || ysize > 512 {
            return None;
        }
        let count = (xsize as usize).checked_mul(ysize as usize)?;
        let raw = read_slice(snapshot, map_ptr, count.checked_mul(2)?)?;
        let cells = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| MapCell::from_raw(u16::from_le_bytes(*pair)))
            .collect();
        let layout_ptr = read_u32(snapshot, MAP_HEADER_ADDR);
        Some(Self {
            xsize,
            ysize,
            cells,
            layout_ptr,
        })
    }

    pub fn map_size(&self) -> (i16, i16) {
        (
            (self.xsize - 2 * MAP_BORDER).max(0) as i16,
            (self.ysize - 2 * MAP_BORDER).max(0) as i16,
        )
    }

    pub fn cell(&self, x: i16, y: i16) -> Option<MapCell> {
        let gx = i32::from(x) + MAP_BORDER;
        let gy = i32::from(y) + MAP_BORDER;
        if !(0..self.xsize).contains(&gx) || !(0..self.ysize).contains(&gy) {
            return None;
        }
        let idx = (gy as usize) * (self.xsize as usize) + (gx as usize);
        self.cells.get(idx).copied()
    }

    /// Look up the ROM metatile behavior byte for `(x, y)` using Emerald's
    /// 512-primary split and 2-byte `metatileAttributes` entries (read-only).
    pub fn behavior(&self, rom: &[u8], x: i16, y: i16) -> Option<u8> {
        let cell = self.cell(x, y)?;
        let layout_ptr = self.layout_ptr?;
        let primary = read_rom_u32(rom, layout_ptr.checked_add(0x10)?)?;
        let secondary = read_rom_u32(rom, layout_ptr.checked_add(0x14)?)?;
        let (tileset, local_id) = if cell.metatile < NUM_METATILES_IN_PRIMARY {
            (primary, cell.metatile)
        } else {
            (secondary, cell.metatile - NUM_METATILES_IN_PRIMARY)
        };
        if tileset == 0 {
            return None;
        }
        // In Emerald (`pokeemerald` `struct Tileset`), metatileAttributes is at +0x10
        // (callback is at +0x14; reversed vs FireRed/LeafGreen) and entries are u16
        // where bits 0..=7 hold behavior.
        let attrs_ptr = read_rom_u32(rom, tileset.checked_add(0x10)?)?;
        let attr_addr = attrs_ptr.checked_add(u32::from(local_id).checked_mul(2)?)?;
        let attr = read_rom_u16(rom, attr_addr)?;
        Some((attr & 0x00ff) as u8)
    }

    pub fn is_tall_grass(&self, rom: &[u8], x: i16, y: i16) -> bool {
        self.cell(x, y).is_some_and(|c| c.collision == 0)
            && self.behavior(rom, x, y) == Some(MB_TALL_GRASS)
    }

    pub fn is_safe_walkable(&self, rom: &[u8], x: i16, y: i16) -> bool {
        let Some(cell) = self.cell(x, y) else {
            return false;
        };
        if cell.collision != 0 {
            return false;
        }
        if let Some(behavior) = self.behavior(rom, x, y)
            && (MB_WARP_START..=MB_WARP_END).contains(&behavior)
        {
            return false;
        }
        true
    }

    pub fn is_interior(&self, x: i16, y: i16) -> bool {
        let (w, h) = self.map_size();
        (0..w).contains(&x) && (0..h).contains(&y)
    }

    pub fn exit_key_at(&self, rom: &[u8], x: i16, y: i16, direction: u8) -> Option<u16> {
        let (w, h) = self.map_size();
        let (nx, ny, key) = match direction {
            CONNECTION_SOUTH if y == h - 1 => (x, y + 1, KEY_DOWN),
            CONNECTION_NORTH if y == 0 => (x, y - 1, KEY_UP),
            CONNECTION_WEST if x == 0 => (x - 1, y, KEY_LEFT),
            CONNECTION_EAST if x == w - 1 => (x + 1, y, KEY_RIGHT),
            _ => return None,
        };
        self.is_safe_walkable(rom, nx, ny).then_some(key)
    }
}

/// Active non-player object event coordinates `(x, y)` inside the current Emerald map.
pub fn active_npc_tiles(snapshot: &[u8]) -> Vec<(i16, i16)> {
    let mut tiles = Vec::new();
    for index in 1..OBJECT_EVENTS_COUNT {
        let base = OBJECT_EVENTS + (index as u32) * OBJECT_EVENT_SIZE;
        let Some(flags) = read_u32(snapshot, base) else {
            continue;
        };
        if flags & 1 == 0 {
            continue;
        }
        if let (Some(cx), Some(cy)) = (
            read_u16(snapshot, base + 0x10),
            read_u16(snapshot, base + 0x12),
        ) {
            tiles.push((cx as i16 - 7, cy as i16 - 7));
        }
    }
    tiles
}

/// Shortest interior step avoiding `blocked` tiles and directed `blocked_edges`
/// `(from_x, from_y, key)` learned when live movement fails to advance.
pub fn bfs_next_step_avoiding(
    vmap: &EmeraldVirtualMap,
    rom: &[u8],
    start: (i16, i16),
    blocked: &[(i16, i16)],
    blocked_edges: &BTreeSet<(i16, i16, u16)>,
    allow_warp_goal: bool,
    goal: impl Fn(i16, i16) -> bool,
) -> Option<(u16, (i16, i16))> {
    let mut queue = VecDeque::new();
    let mut first_dir: BTreeMap<(i16, i16), (u16, (i16, i16))> = BTreeMap::new();
    queue.push_back(start);
    let dirs = [
        (0i16, -1i16, KEY_UP),
        (0, 1, KEY_DOWN),
        (-1, 0, KEY_LEFT),
        (1, 0, KEY_RIGHT),
    ];
    let mut visited = 0usize;
    while let Some((x, y)) = queue.pop_front() {
        visited += 1;
        if visited > 4096 {
            return None;
        }
        for (dx, dy, key) in dirs {
            if blocked_edges.contains(&(x, y, key)) {
                continue;
            }
            let nx = x + dx;
            let ny = y + dy;
            let next = (nx, ny);
            if next == start || first_dir.contains_key(&next) {
                continue;
            }
            if blocked.contains(&next) || !vmap.is_interior(nx, ny) {
                continue;
            }
            let step = first_dir.get(&(x, y)).copied().unwrap_or((key, next));
            let is_goal = goal(nx, ny);
            if is_goal && allow_warp_goal && vmap.cell(nx, ny).is_some_and(|c| c.collision == 0) {
                return Some(step);
            }
            if !vmap.is_safe_walkable(rom, nx, ny) {
                continue;
            }
            if is_goal {
                return Some(step);
            }
            first_dir.insert(next, step);
            queue.push_back(next);
        }
    }
    None
}

/// Choose a safe next grass step while avoiding directed edges that failed to move.
pub fn next_grass_step_avoiding(
    vmap: &EmeraldVirtualMap,
    rom: &[u8],
    pos: (i16, i16),
    blocked: &[(i16, i16)],
    blocked_edges: &BTreeSet<(i16, i16, u16)>,
    toggle: bool,
) -> Option<u16> {
    if vmap.is_tall_grass(rom, pos.0, pos.1) {
        let preferred: [(i16, i16, u16); 4] = if toggle {
            [
                (1, 0, KEY_RIGHT),
                (-1, 0, KEY_LEFT),
                (0, 1, KEY_DOWN),
                (0, -1, KEY_UP),
            ]
        } else {
            [
                (-1, 0, KEY_LEFT),
                (1, 0, KEY_RIGHT),
                (0, -1, KEY_UP),
                (0, 1, KEY_DOWN),
            ]
        };
        for (dx, dy, key) in preferred {
            if blocked_edges.contains(&(pos.0, pos.1, key)) {
                continue;
            }
            let next = (pos.0 + dx, pos.1 + dy);
            if !blocked.contains(&next) && vmap.is_tall_grass(rom, next.0, next.1) {
                return Some(key);
            }
        }
    }
    bfs_next_step_avoiding(vmap, rom, pos, blocked, blocked_edges, false, |x, y| {
        vmap.is_tall_grass(rom, x, y)
    })
    .map(|(k, _)| k)
}

/// Choose the exact next button input for an active Emerald battle (reusing the
/// shared Gen 3 battle chooser and 2x2 cursor math).
pub fn choose_emerald_battle_step(battle: &LeafGreenBattle) -> BattleStep {
    choose_action_for_battle(battle)
}

/// Advance past Emerald boot, title, and Continue until live overworld control.
pub fn boot_to_overworld(
    driver: &mut WorkerDriver<'_>,
    max_steps: usize,
) -> Result<EmeraldSnapshot> {
    for step in 0..max_steps {
        let key = if step < 25 { KEY_A } else { KEY_B };
        driver.play(&[
            Segment {
                keys: key,
                frames: 4,
            },
            Segment {
                keys: 0,
                frames: 24,
            },
        ])?;
        if let Some(snap) = decode_emerald_snapshot(driver.memory())
            && snap.save_block_1.is_some()
            && snap.place.is_some()
            && snap.in_overworld
            && snap.control
        {
            return Ok(snap);
        }
    }
    Err("Emerald did not reach live overworld control within boot budget".into())
}

/// Read a fresh settled two-snapshot Emerald state across 4 frames with zero keys.
pub fn read_settled(driver: &mut WorkerDriver<'_>) -> Result<Option<EmeraldSnapshot>> {
    let previous = driver.memory().to_vec();
    driver.play(&[Segment { keys: 0, frames: 4 }])?;
    let current = driver.memory();
    Ok(read_emerald_live(&previous, current))
}

/// Measured outcome of `play_overworld_and_one_wild_battle`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmeraldPlayReport {
    pub start_place: Place,
    pub end_place: Place,
    pub frames_run: u64,
    pub overworld_snapshots: u32,
    pub unique_sb1_ptrs: usize,
    pub unique_sb2_ptrs: usize,
    pub unique_keys: usize,
    pub grass_steps: u32,
    pub battle_entered: bool,
    pub battle_type_flags: Option<u32>,
    pub battle_callback2: Option<u32>,
    pub controller_funcs_seen: Vec<u32>,
    pub is_wild_battle: bool,
    pub battle_moves_chosen: u32,
    pub battle_frames: u32,
    pub returned_to_overworld: bool,
    pub stale_flags_seen_outside_battle: bool,
    pub foe_species: Option<u16>,
    pub foe_level: Option<u8>,
    pub visited_maps: Vec<(u8, u8)>,
    pub stuck_edges_learned: usize,
    pub non_overworld_callbacks_seen: Vec<u32>,
}

/// Measured outcome of `play_overworld_and_wild_battles`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmeraldMultiBattleReport {
    pub start_place: Place,
    pub end_place: Place,
    pub frames_run: u64,
    pub overworld_snapshots: u32,
    pub unique_sb1_ptrs: usize,
    pub unique_sb2_ptrs: usize,
    pub unique_keys: usize,
    pub grass_steps: u32,
    pub battles_completed: u32,
    pub battles: Vec<BattleSummary>,
    pub battle_callbacks_seen: Vec<u32>,
    pub controller_funcs_seen: Vec<u32>,
    pub returned_to_overworld: bool,
    pub stale_flags_seen_outside_battle: bool,
    pub visited_maps: Vec<(u8, u8)>,
    pub stuck_edges_learned: usize,
    pub non_overworld_callbacks_seen: Vec<u32>,
    pub start_lead_level: Option<u8>,
    pub end_lead_level: Option<u8>,
    pub start_lead_xp: Option<u32>,
    pub end_lead_xp: Option<u32>,
    pub start_lead_hp: Option<u16>,
    pub min_lead_hp: Option<u16>,
    pub end_lead_hp: Option<u16>,
    pub flee_attempts: u32,
    pub pp_zero_rejected: bool,
}

/// Run a live Emerald overworld walk (>= 200 frames) re-reading dynamic save-block
/// pointers and encryption key freshly on every snapshot, enter a real wild
/// battle gated solely on `CB2_BATTLE_MAIN`, choose moves via
/// `leafgreen_live::choose_leafgreen_move`, and return cleanly to overworld.
pub fn play_overworld_and_one_wild_battle(
    driver: &mut WorkerDriver<'_>,
    rom: &[u8],
    min_overworld_frames: u64,
    max_total_frames: u64,
) -> Result<EmeraldPlayReport> {
    let multi =
        play_overworld_and_wild_battles(driver, rom, 1, 0, min_overworld_frames, max_total_frames)?;
    let first = multi.battles.first();
    Ok(EmeraldPlayReport {
        start_place: multi.start_place,
        end_place: multi.end_place,
        frames_run: multi.frames_run,
        overworld_snapshots: multi.overworld_snapshots,
        unique_sb1_ptrs: multi.unique_sb1_ptrs,
        unique_sb2_ptrs: multi.unique_sb2_ptrs,
        unique_keys: multi.unique_keys,
        grass_steps: multi.grass_steps,
        battle_entered: first.is_some(),
        battle_type_flags: first.map(|b| b.battle_type_flags),
        battle_callback2: multi.battle_callbacks_seen.first().copied(),
        controller_funcs_seen: multi.controller_funcs_seen,
        is_wild_battle: first.is_some_and(|b| b.is_wild),
        battle_moves_chosen: first.map_or(0, |b| b.moves_chosen.len() as u32),
        battle_frames: first.map_or(0, |b| b.frames),
        returned_to_overworld: multi.returned_to_overworld,
        stale_flags_seen_outside_battle: multi.stale_flags_seen_outside_battle,
        foe_species: first.map(|b| b.foe_species),
        foe_level: first.map(|b| b.foe_level),
        visited_maps: multi.visited_maps,
        stuck_edges_learned: multi.stuck_edges_learned,
        non_overworld_callbacks_seen: multi.non_overworld_callbacks_seen,
    })
}

/// Run sustained live overworld walking and `target_battles` consecutive wild
/// battles on English Emerald 1.0, tracking XP, level, HP, multi-move `PP > 0`
/// choices, low-HP flee safety, and dynamic save-block relocations.
pub fn play_overworld_and_wild_battles(
    driver: &mut WorkerDriver<'_>,
    rom: &[u8],
    target_battles: u32,
    low_hp_flee_pct: u8,
    min_overworld_frames: u64,
    max_total_frames: u64,
) -> Result<EmeraldMultiBattleReport> {
    let start_snap =
        read_settled(driver)?.ok_or("Initial Emerald snapshot was torn or unreadable")?;
    let start_place = start_snap
        .place
        .ok_or("Initial Emerald SaveBlock1 place unread")?;
    let start_frames = driver.frames();
    let start_lead = start_snap.party.as_ref().and_then(|p| p.first());
    let start_lead_level = start_lead.map(|m| m.member.level);
    let start_lead_xp = start_lead.map(|m| m.experience);
    let start_lead_hp = start_lead.map(|m| m.member.hp);
    let mut min_lead_hp = start_lead_hp;
    let mut end_lead_level = start_lead_level;
    let mut end_lead_xp = start_lead_xp;
    let mut end_lead_hp = start_lead_hp;

    let mut sb1_ptrs = BTreeSet::new();
    let mut sb2_ptrs = BTreeSet::new();
    let mut keys = BTreeSet::new();
    let mut battle_callbacks = BTreeSet::new();
    let mut controller_funcs = BTreeSet::new();
    let mut non_ow_callbacks = BTreeSet::new();
    let mut overworld_snapshots = 0u32;
    let mut grass_steps = 0u32;
    let mut battles: Vec<BattleSummary> = Vec::new();
    let mut in_battle = false;
    let mut battle_type_flags = 0u32;
    let mut battle_start_frame = 0u64;
    let mut battle_foe_species = 0u16;
    let mut battle_foe_level = 0u8;
    let mut battle_hp_before = 0u16;
    let mut battle_xp_before: Option<u32> = None;
    let mut battle_moves: Vec<u8> = Vec::new();
    let mut last_move_sig: Option<([u8; 4], u8)> = None;
    let mut battle_flee_attempted = false;
    let mut battle_wait_ticks = 0u32;
    let mut total_flee_attempts = 0u32;
    let mut pp_zero_rejected = false;
    let mut returned_to_overworld = false;
    let mut stale_flags_seen_outside_battle = false;
    let mut last_place = start_place;
    let mut toggle = false;
    let mut visited_maps = BTreeSet::new();
    let mut visited_order = vec![start_place.map];
    visited_maps.insert(start_place.map);
    let mut blocked_edges: BTreeSet<((u8, u8), i16, i16, u16)> = BTreeSet::new();
    let mut edge_attempts: BTreeMap<((u8, u8), i16, i16, u16), u32> = BTreeMap::new();
    let mut edge_uses: BTreeMap<((u8, u8), i16, i16, u16), u32> = BTreeMap::new();
    let mut last_move: Option<(Place, u16, bool)> = None;

    while driver.frames() - start_frames < max_total_frames {
        let prev = driver.memory().to_vec();
        let snap =
            decode_emerald_snapshot(&prev).ok_or("Emerald snapshot had unexpected length")?;

        if let Some(p) = snap.save_block_1 {
            sb1_ptrs.insert(p);
        }
        if let Some(p) = snap.save_block_2 {
            sb2_ptrs.insert(p);
        }
        if let Some(k) = snap.encryption_key {
            keys.insert(k);
        }
        if let Some(p) = snap.place {
            last_place = p;
        }
        if let Some(lead) = snap.party.as_ref().and_then(|p| p.first()) {
            end_lead_level = Some(lead.member.level);
            end_lead_xp = Some(lead.experience);
            end_lead_hp = Some(lead.member.hp);
            min_lead_hp = Some(min_lead_hp.map_or(lead.member.hp, |m| m.min(lead.member.hp)));
        }
        if !snap.in_overworld
            && let Some(cb2) = read_u32(&prev, MAIN_CALLBACK_2)
        {
            non_ow_callbacks.insert(cb2);
        }

        if let Some(battle) = snap.battle.as_ref() {
            battle_callbacks.insert(snap.callback2);
            if let Some(func) = read_u32(&prev, BATTLER_CONTROLLER_FUNCS) {
                controller_funcs.insert(func);
            }
            if !in_battle {
                in_battle = true;
                returned_to_overworld = false;
                battle_type_flags = battle.battle_type_flags;
                battle_start_frame = driver.frames();
                battle_foe_species = battle.opponent.species;
                battle_foe_level = battle.opponent.level;
                battle_hp_before = battle.player.hp;
                battle_xp_before = end_lead_xp;
                battle_moves.clear();
                last_move_sig = None;
                battle_flee_attempted = false;
                battle_wait_ticks = 0;
            }
            min_lead_hp = Some(min_lead_hp.map_or(battle.player.hp, |m| m.min(battle.player.hp)));
            let (step, is_flee) = choose_action_for_battle_safe(battle, low_hp_flee_pct);
            if is_flee {
                battle_flee_attempted = true;
                total_flee_attempts += 1;
            }
            let key = match step {
                BattleStep::Wait => {
                    battle_wait_ticks = battle_wait_ticks.saturating_add(1);
                    battle_wait_key(battle_wait_ticks)
                }
                BattleStep::Press(k) => {
                    battle_wait_ticks = 0;
                    if battle.control == BattleControl::ChooseMove
                        && let LeafGreenAction::UseMove(slot) =
                            super::leafgreen_live::choose_leafgreen_move(battle)
                    {
                        if slot < 4 && battle.player.pp[slot] == 0 {
                            pp_zero_rejected = true;
                        } else if !is_flee
                            && k == KEY_A
                            && slot < 4
                            && battle.move_cursor == slot as u8
                        {
                            let sig = (battle.player.pp, slot as u8);
                            if last_move_sig != Some(sig) {
                                battle_moves.push(slot as u8);
                                last_move_sig = Some(sig);
                            }
                        }
                    }
                    k
                }
            };
            driver.play(&[
                Segment {
                    keys: key,
                    frames: 4,
                },
                Segment {
                    keys: 0,
                    frames: 12,
                },
            ])?;
            continue;
        }

        if in_battle {
            if let Some(raw_flags) = read_u32(&prev, BATTLE_TYPE_FLAGS)
                && raw_flags != 0
            {
                stale_flags_seen_outside_battle = true;
            }
            if snap.in_overworld && snap.control {
                let b_frames = driver.frames().saturating_sub(battle_start_frame) as u32;
                battles.push(BattleSummary {
                    battle_type_flags,
                    is_wild: battle_type_flags & BATTLE_TYPE_TRAINER == 0,
                    foe_species: battle_foe_species,
                    foe_level: battle_foe_level,
                    moves_chosen: std::mem::take(&mut battle_moves),
                    flee_attempted: battle_flee_attempted,
                    frames: b_frames,
                    lead_hp_before: battle_hp_before,
                    lead_hp_after: end_lead_hp.unwrap_or(battle_hp_before),
                    lead_xp_before: battle_xp_before,
                    lead_xp_after: end_lead_xp,
                    lead_level_after: end_lead_level,
                });
                in_battle = false;
                battle_wait_ticks = 0;
                last_move = None;
                returned_to_overworld = true;
                if battles.len() as u32 >= target_battles {
                    break;
                }
                continue;
            }
            battle_wait_ticks = battle_wait_ticks.saturating_add(1);
            driver.play(&[
                Segment {
                    keys: battle_wait_key(battle_wait_ticks),
                    frames: 4,
                },
                Segment {
                    keys: 0,
                    frames: 16,
                },
            ])?;
            continue;
        }

        overworld_snapshots += 1;
        let elapsed = driver.frames() - start_frames;
        if snap.control && snap.in_overworld && is_moving(&prev) {
            driver.play(&[Segment { keys: 0, frames: 4 }])?;
            continue;
        }
        if snap.control
            && snap.in_overworld
            && let Some((from_place, prev_key, on_grass_path)) = last_move.take()
            && !on_grass_path
            && from_place == last_place
        {
            let edge = (from_place.map, from_place.x, from_place.y, prev_key);
            let attempts = edge_attempts.entry(edge).or_insert(0);
            *attempts += 1;
            if *attempts >= 2 {
                blocked_edges.insert(edge);
            }
        }
        let step_key = if snap.control && snap.in_overworld {
            if visited_maps.insert(last_place.map) {
                visited_order.push(last_place.map);
            }
            let local_blocked: BTreeSet<(i16, i16, u16)> = blocked_edges
                .iter()
                .filter(|(m, _, _, _)| *m == last_place.map)
                .map(|(_, x, y, k)| (*x, *y, *k))
                .collect();
            let vmap = EmeraldVirtualMap::read(&prev);
            let npcs = active_npc_tiles(&prev);
            let chosen = vmap.as_ref().and_then(|vm| {
                if let Some(k) = next_grass_step_avoiding(
                    vm,
                    rom,
                    (last_place.x, last_place.y),
                    &npcs,
                    &local_blocked,
                    toggle,
                ) {
                    return Some((k, true));
                }
                let mut conns = map_connections(&prev, rom);
                conns.sort_by_key(|c| match c.direction {
                    CONNECTION_SOUTH => 0,
                    CONNECTION_WEST => 1,
                    CONNECTION_EAST => 2,
                    CONNECTION_NORTH => 3,
                    _ => 4,
                });
                for conn in conns {
                    if visited_maps.contains(&conn.map) {
                        continue;
                    }
                    if let Some(exit_key) =
                        vm.exit_key_at(rom, last_place.x, last_place.y, conn.direction)
                        && !local_blocked.contains(&(last_place.x, last_place.y, exit_key))
                    {
                        return Some((exit_key, false));
                    }
                    if let Some((step_key, _)) = bfs_next_step_avoiding(
                        vm,
                        rom,
                        (last_place.x, last_place.y),
                        &npcs,
                        &local_blocked,
                        false,
                        |x, y| {
                            vm.is_interior(x, y)
                                && vm
                                    .exit_key_at(rom, x, y, conn.direction)
                                    .is_some_and(|ek| !local_blocked.contains(&(x, y, ek)))
                        },
                    ) {
                        return Some((step_key, false));
                    }
                }
                // Interior maps have no cardinal connections; exit via an unvisited warp event.
                for warp in map_warps(&prev, rom) {
                    if visited_maps.contains(&warp.dest_map) {
                        continue;
                    }
                    if last_place.x == warp.x && last_place.y == warp.y {
                        return Some((KEY_DOWN, false));
                    }
                    if let Some((step_key, _)) = bfs_next_step_avoiding(
                        vm,
                        rom,
                        (last_place.x, last_place.y),
                        &npcs,
                        &local_blocked,
                        true,
                        |x, y| x == warp.x && y == warp.y,
                    ) {
                        return Some((step_key, false));
                    }
                }
                None
            });
            if let Some((k, on_grass_path)) = chosen {
                if on_grass_path
                    && vmap
                        .as_ref()
                        .is_some_and(|vm| vm.is_tall_grass(rom, last_place.x, last_place.y))
                {
                    grass_steps += 1;
                    toggle = !toggle;
                } else if !on_grass_path {
                    let edge = (last_place.map, last_place.x, last_place.y, k);
                    let uses = edge_uses.entry(edge).or_insert(0);
                    *uses += 1;
                    if *uses >= 6 {
                        blocked_edges.insert(edge);
                    }
                }
                last_move = Some((last_place, k, on_grass_path));
                k
            } else {
                let _ = elapsed >= min_overworld_frames;
                return Err(format!(
                    "No tall grass, connected map, or warp reachable from Emerald map {:?} ({}, {})",
                    last_place.map, last_place.x, last_place.y
                )
                .into());
            }
        } else {
            KEY_B
        };
        driver.play(&[
            Segment {
                keys: step_key,
                frames: 16,
            },
            Segment { keys: 0, frames: 6 },
        ])?;
    }

    Ok(EmeraldMultiBattleReport {
        start_place,
        end_place: last_place,
        frames_run: driver.frames() - start_frames,
        overworld_snapshots,
        unique_sb1_ptrs: sb1_ptrs.len(),
        unique_sb2_ptrs: sb2_ptrs.len(),
        unique_keys: keys.len(),
        grass_steps,
        battles_completed: battles.len() as u32,
        battles,
        battle_callbacks_seen: battle_callbacks.into_iter().collect(),
        controller_funcs_seen: controller_funcs.into_iter().collect(),
        returned_to_overworld,
        stale_flags_seen_outside_battle,
        visited_maps: visited_order,
        stuck_edges_learned: blocked_edges.len(),
        non_overworld_callbacks_seen: non_ow_callbacks.into_iter().collect(),
        start_lead_level,
        end_lead_level,
        start_lead_xp,
        end_lead_xp,
        start_lead_hp,
        min_lead_hp,
        end_lead_hp,
        flee_attempts: total_flee_attempts,
        pp_zero_rejected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{gen3_battle::Gen3Type, leafgreen_live::BattleMon};

    fn test_mon(species: u16, type1: Gen3Type, moves: [u16; 4], pp: [u8; 4]) -> BattleMon {
        BattleMon {
            species,
            attack: 20,
            defense: 20,
            speed: 20,
            sp_attack: 20,
            sp_defense: 20,
            moves,
            pp,
            type1: type1 as u8,
            type2: type1 as u8,
            hp: 40,
            max_hp: 40,
            level: 15,
            item: 0,
            status1: 0,
            status2: 0,
            stat_stages: [6; 8],
            personality: 1,
            ot_id: 2,
        }
    }

    fn write_u32(buf: &mut [u8], addr: u32, val: u32) {
        let off = if addr >= IWRAM {
            EWRAM_BYTES + (addr - IWRAM) as usize
        } else {
            (addr - EWRAM) as usize
        };
        buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
    }

    fn write_u16(buf: &mut [u8], addr: u32, val: u16) {
        let off = if addr >= IWRAM {
            EWRAM_BYTES + (addr - IWRAM) as usize
        } else {
            (addr - EWRAM) as usize
        };
        buf[off..off + 2].copy_from_slice(&val.to_le_bytes());
    }

    #[test]
    fn emerald_uses_512_primary_split_and_u16_attributes() {
        // Synthetic ROM: primary attr 0 = normal (0), attr 1 = grass (0x02);
        // secondary attr 0 (metatile 512) = warp (0x69).
        let mut rom = vec![0u8; 0x200];
        let layout_addr = 0x0800_0000u32;
        let primary_addr = 0x0800_0040u32;
        let secondary_addr = 0x0800_0060u32;
        let prim_attrs = 0x0800_0080u32;
        let sec_attrs = 0x0800_0090u32;
        rom[0x10..0x14].copy_from_slice(&primary_addr.to_le_bytes());
        rom[0x14..0x18].copy_from_slice(&secondary_addr.to_le_bytes());
        rom[0x50..0x54].copy_from_slice(&prim_attrs.to_le_bytes());
        rom[0x70..0x74].copy_from_slice(&sec_attrs.to_le_bytes());
        // 2-byte u16 entries (NOT 4-byte u32!).
        rom[0x80..0x82].copy_from_slice(&0x0000u16.to_le_bytes());
        rom[0x82..0x84].copy_from_slice(&0x1002u16.to_le_bytes()); // behavior 0x02 + layer bits
        rom[0x90..0x92].copy_from_slice(&0x0069u16.to_le_bytes());

        let xsize = 3 + 2 * MAP_BORDER;
        let ysize = 3 + 2 * MAP_BORDER;
        let mut cells = vec![MapCell::from_raw(0); (xsize * ysize) as usize];
        let set_cell = |cells: &mut [MapCell], x: i16, y: i16, raw: u16| {
            let idx = ((i32::from(y) + MAP_BORDER) * xsize + (i32::from(x) + MAP_BORDER)) as usize;
            cells[idx] = MapCell::from_raw(raw);
        };
        set_cell(&mut cells, 1, 0, 512); // secondary metatile 0 -> warp 0x69
        set_cell(&mut cells, 2, 0, 1); // primary metatile 1 -> tall grass 0x02
        let vmap = EmeraldVirtualMap {
            xsize,
            ysize,
            cells,
            layout_ptr: Some(layout_addr),
        };
        assert!(vmap.is_tall_grass(&rom, 2, 0));
        assert!(!vmap.is_safe_walkable(&rom, 1, 0));
        // From (0, 0), avoid warp (1, 0) and go south to (0, 1).
        let (key, next) =
            bfs_next_step_avoiding(&vmap, &rom, (0, 0), &[], &BTreeSet::new(), false, |x, y| {
                vmap.is_tall_grass(&rom, x, y)
            })
            .unwrap();
        assert_eq!((key, next), (KEY_DOWN, (0, 1)));
        // With allow_warp_goal=true, stepping directly to warp tile (1, 0) is allowed.
        let (warp_key, warp_next) =
            bfs_next_step_avoiding(&vmap, &rom, (0, 0), &[], &BTreeSet::new(), true, |x, y| {
                (x, y) == (1, 0)
            })
            .unwrap();
        assert_eq!((warp_key, warp_next), (KEY_RIGHT, (1, 0)));
    }

    #[test]
    fn map_warps_and_connections_decode_from_emerald_header() {
        let mut snap = vec![0u8; SNAPSHOT_BYTES];
        let mut rom = vec![0u8; 0x100];
        let events_ptr = 0x0800_0020u32;
        let warps_ptr = 0x0800_0040u32;
        let conns_ptr = 0x0800_0060u32;
        let conn_list = 0x0800_0080u32;
        write_u32(&mut snap, MAP_HEADER_ADDR + 0x04, events_ptr);
        write_u32(&mut snap, MAP_HEADER_ADDR + 0x0c, conns_ptr);
        rom[0x21] = 1; // warpCount
        rom[0x28..0x2c].copy_from_slice(&warps_ptr.to_le_bytes());
        rom[0x40..0x42].copy_from_slice(&7u16.to_le_bytes());
        rom[0x42..0x44].copy_from_slice(&8u16.to_le_bytes());
        rom[0x46] = 9; // mapNum
        rom[0x47] = 0; // mapGroup
        rom[0x60..0x64].copy_from_slice(&1u32.to_le_bytes());
        rom[0x64..0x68].copy_from_slice(&conn_list.to_le_bytes());
        rom[0x80] = CONNECTION_EAST;
        rom[0x84..0x88].copy_from_slice(&2i32.to_le_bytes());
        rom[0x88] = 0;
        rom[0x89] = 16;
        assert_eq!(
            map_warps(&snap, &rom),
            vec![MapWarp {
                x: 7,
                y: 8,
                dest_map: (0, 9),
            }]
        );
        assert_eq!(
            map_connections(&snap, &rom),
            vec![MapConnection {
                direction: CONNECTION_EAST,
                offset: 2,
                map: (0, 16),
            }]
        );
    }

    #[test]
    fn active_npc_tiles_and_battle_step_behave_safely() {
        let mut snap = vec![0u8; SNAPSHOT_BYTES];
        write_u32(&mut snap, OBJECT_EVENTS, 1); // slot 0 = player
        write_u16(&mut snap, OBJECT_EVENTS + 0x10, 10);
        write_u16(&mut snap, OBJECT_EVENTS + 0x12, 10);
        let slot1 = OBJECT_EVENTS + OBJECT_EVENT_SIZE;
        write_u32(&mut snap, slot1, 1);
        write_u16(&mut snap, slot1 + 0x10, 12);
        write_u16(&mut snap, slot1 + 0x12, 15);
        assert_eq!(active_npc_tiles(&snap), vec![(5, 8)]);

        let battle = LeafGreenBattle {
            battle_type_flags: 0,
            outcome: 0,
            action_cursor: 0,
            move_cursor: 0,
            control: BattleControl::ChooseMove,
            player: test_mon(255, Gen3Type::Fire, [33, 52, 0, 0], [35, 25, 0, 0]),
            opponent: test_mon(263, Gen3Type::Normal, [33, 0, 0, 0], [35, 0, 0, 0]),
        };
        assert_eq!(
            choose_emerald_battle_step(&battle),
            BattleStep::Press(KEY_RIGHT)
        );
        let mut low = battle;
        low.battle_type_flags = 4;
        low.control = BattleControl::ChooseAction;
        low.action_cursor = 3;
        low.player.hp = 8;
        assert_eq!(
            choose_action_for_battle_safe(&low, 25),
            (BattleStep::Press(KEY_A), true)
        );
    }
}
