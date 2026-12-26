//! Paired battle arena on a real Crystal 1.1 checkpoint reached from a blank
//! cartridge (never an edited save). Fixed waits are chosen before any battle
//! runs, and every policy plays the exact same waits from the exact same
//! checkpoint.
//!
//! Needs the private Crystal 1.1 ROM (at `.local/fixtures/crystal/crystal.gbc`
//! or `POKEBRUTE_CRYSTAL_ROM`) and the built native bridge (`POKEBRUTE_BACKEND`
//! or `build/native`).

use pokebrute::{
    care::{ItemOrder, PocketKind, ShoppingTarget, shop_at_mart},
    client::Client,
    ecruteak::{self, EcruteakSettings},
    egg,
    game::{
        Game,
        crystal_care::{
            CRYSTAL_CURE_ITEMS, ITEM_AWAKENING, ITEM_POTION, ITEM_SUPER_POTION, PRICE_AWAKENING,
            PRICE_POTION, PRICE_SUPER_POTION, bugsy_shopping_target,
        },
    },
    goldenrod::{GoldenrodSettings, fetch_squirtbottle, reach_plain_badge},
    observation::{Observation, Scene},
    protocol::Segment,
    road::{Kept, Next, Run, Settings, Trip, Went},
    routine::{
        A, B, BattleOutcome, BattlePlan, DOWN, Driver, LEFT, RIGHT, Returns, UP, WorkerDriver,
        fight_with_plan,
    },
    search::{CrystalStarter, SearchDriver},
    session, tree,
    walk::{self, Goal},
    world::{Capabilities, MapKey, WorldGraph},
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

const COPIES: usize = 36;
const BATTLE_BUDGET: u64 = 30_000;
const WALK_BUDGET: u64 = 60_000;
/// Fixed before running any policy: 36 distinct frame waits with prime stride.
const WAIT_STRIDE: u64 = 19;
const HIVE_BADGE: u8 = 2;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "pokebrute-native-arena-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn crystal_rom() -> PathBuf {
    std::env::var_os("POKEBRUTE_CRYSTAL_ROM")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/crystal/crystal.gbc")
        })
}

fn native_backend() -> PathBuf {
    std::env::var_os("POKEBRUTE_BACKEND")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let directory = if cfg!(windows) {
                "build/native/Release"
            } else {
                "build/native"
            };
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(directory)
                .join(format!(
                    "{}pokebrute_runtime{}",
                    std::env::consts::DLL_PREFIX,
                    std::env::consts::DLL_SUFFIX
                ))
        })
}

fn worker(session: &Path) -> Client {
    let executable = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    Client::spawn_headless(executable, session, &native_backend()).unwrap()
}

fn blank_cartridge(root: &Path) -> PathBuf {
    session::prepare(&crystal_rom(), None, root).unwrap()
}

fn press(keys: u8, hold: u16, wait: u16) -> Vec<Segment> {
    vec![
        Segment {
            keys: u16::from(keys),
            frames: hold,
        },
        Segment {
            keys: 0,
            frames: wait,
        },
    ]
}

fn azalea_town_key() -> (Option<u8>, u8) {
    // Verified against `src/game/tables.rs` (`CRYSTAL_MAPS`).
    (Some(8), 7)
}

fn azalea_gym_key() -> (Option<u8>, u8) {
    // Verified against `src/game/tables.rs` (`CRYSTAL_MAPS`).
    (Some(8), 5)
}

fn map_is(obs: &Observation, name: &str) -> bool {
    obs.location.as_ref().and_then(|loc| loc.map.as_deref()) == Some(name)
}

fn lead_hurt(obs: &Observation) -> bool {
    obs.party
        .as_ref()
        .and_then(|party| party.iter().find(|mon| !mon.egg))
        .is_none_or(|mon| mon.hp < mon.max_hp)
}

fn fixed_waits() -> [u64; COPIES] {
    let mut waits = [0u64; COPIES];
    for (index, slot) in waits.iter_mut().enumerate() {
        *slot = (index as u64) * WAIT_STRIDE;
    }
    waits
}

/// Counts exact player move executions from PP decreases on the active mon.
struct MoveCounter<'a, D: Driver> {
    inner: &'a mut D,
    prev_player: Option<(u8, [u8; 4], [u8; 4])>,
    tackle: u32,
    ember: u32,
    smokescreen: u32,
    other_moves: u32,
    by_move_id: BTreeMap<u8, u32>,
    croconaw_smokescreen: u32,
    scyther_smokescreen: u32,
    miltank_smokescreen: u32,
    gengar_smokescreen: u32,
    prev_potions: Option<u8>,
    potions_used: u32,
    prev_super_potions: Option<u8>,
    super_potions_used: u32,
    prev_cures: Option<BTreeMap<u8, u8>>,
    cures_used: u32,
    saw_croconaw: Option<String>,
    saw_scyther: Option<String>,
    saw_miltank: Option<String>,
    saw_gengar: Option<String>,
    saw_lead: Option<String>,
}

impl<'a, D: Driver> MoveCounter<'a, D> {
    fn new(inner: &'a mut D) -> Self {
        Self {
            inner,
            prev_player: None,
            tackle: 0,
            ember: 0,
            smokescreen: 0,
            other_moves: 0,
            by_move_id: BTreeMap::new(),
            croconaw_smokescreen: 0,
            scyther_smokescreen: 0,
            miltank_smokescreen: 0,
            gengar_smokescreen: 0,
            prev_potions: None,
            potions_used: 0,
            prev_super_potions: None,
            super_potions_used: 0,
            prev_cures: None,
            cures_used: 0,
            saw_croconaw: None,
            saw_scyther: None,
            saw_miltank: None,
            saw_gengar: None,
            saw_lead: None,
        }
    }
}

impl<D: Driver> Driver for MoveCounter<'_, D> {
    fn run(&mut self, segments: &[Segment]) -> pokebrute::Result<Observation> {
        let obs = self.inner.run(segments)?;
        if let Some(count) = obs.pockets.as_ref().and_then(|p| p.item_count(ITEM_POTION)) {
            if let Some(prev) = self.prev_potions
                && count < prev
            {
                self.potions_used += u32::from(prev - count);
            }
            self.prev_potions = Some(count);
        }
        if let Some(count) = obs
            .pockets
            .as_ref()
            .and_then(|p| p.item_count(ITEM_SUPER_POTION))
        {
            if let Some(prev) = self.prev_super_potions
                && count < prev
            {
                self.super_potions_used += u32::from(prev - count);
            }
            self.prev_super_potions = Some(count);
        }
        if let Some(pockets) = obs.pockets.as_ref()
            && pockets.items.is_some()
        {
            let mut cur_cures = BTreeMap::new();
            for entry in CRYSTAL_CURE_ITEMS {
                if let Some(cnt) = pockets.item_count(entry.item)
                    && cnt > 0
                {
                    cur_cures.insert(entry.item, cnt);
                }
            }
            if let Some(prev) = &self.prev_cures {
                for (&item, &prev_cnt) in prev {
                    let now_cnt = cur_cures.get(&item).copied().unwrap_or(0);
                    if now_cnt < prev_cnt {
                        self.cures_used += u32::from(prev_cnt - now_cnt);
                    }
                }
            }
            self.prev_cures = Some(cur_cures);
        }
        if let Some(battle) = &obs.battle {
            if self.saw_lead.is_none() {
                self.saw_lead = Some(format!(
                    "{:?} Lv{} HP {}/{} Atk {} Def {} Spd {} SpA {} SpD {:?} moves {:?} pp {:?}",
                    battle.player.species,
                    battle.player.level,
                    battle.player.hp,
                    battle.player.max_hp,
                    battle.player.stats.attack,
                    battle.player.stats.defense,
                    battle.player.stats.speed,
                    battle.player.stats.special,
                    battle.player.stats.special_defense,
                    battle.player.moves.ids,
                    battle.player.moves.pp
                ));
            }
            if battle.opponent.species_index == 159 && self.saw_croconaw.is_none() {
                self.saw_croconaw = Some(format!(
                    "Croconaw Lv{} HP {}/{} Atk {} Def {} Spd {} SpA {} SpD {:?}",
                    battle.opponent.level,
                    battle.opponent.hp,
                    battle.opponent.max_hp,
                    battle.opponent.stats.attack,
                    battle.opponent.stats.defense,
                    battle.opponent.stats.speed,
                    battle.opponent.stats.special,
                    battle.opponent.stats.special_defense
                ));
            }
            if battle.opponent.species_index == 123 && self.saw_scyther.is_none() {
                self.saw_scyther = Some(format!(
                    "Scyther Lv{} HP {}/{} Atk {} Def {} Spd {} SpA {} SpD {:?}",
                    battle.opponent.level,
                    battle.opponent.hp,
                    battle.opponent.max_hp,
                    battle.opponent.stats.attack,
                    battle.opponent.stats.defense,
                    battle.opponent.stats.speed,
                    battle.opponent.stats.special,
                    battle.opponent.stats.special_defense
                ));
            }
            if battle.opponent.species_index == 241 && self.saw_miltank.is_none() {
                self.saw_miltank = Some(format!(
                    "Miltank Lv{} HP {}/{} Atk {} Def {} Spd {} SpA {} SpD {:?}",
                    battle.opponent.level,
                    battle.opponent.hp,
                    battle.opponent.max_hp,
                    battle.opponent.stats.attack,
                    battle.opponent.stats.defense,
                    battle.opponent.stats.speed,
                    battle.opponent.stats.special,
                    battle.opponent.stats.special_defense
                ));
            }
            if battle.opponent.species_index == 94 && self.saw_gengar.is_none() {
                self.saw_gengar = Some(format!(
                    "Gengar Lv{} HP {}/{} Atk {} Def {} Spd {} SpA {} SpD {:?}",
                    battle.opponent.level,
                    battle.opponent.hp,
                    battle.opponent.max_hp,
                    battle.opponent.stats.attack,
                    battle.opponent.stats.defense,
                    battle.opponent.stats.speed,
                    battle.opponent.stats.special,
                    battle.opponent.stats.special_defense
                ));
            }
            let cur = (
                battle.player.species_index,
                battle.player.moves.ids,
                battle.player.moves.pp,
            );
            if let Some((prev_sp, prev_ids, prev_pp)) = self.prev_player
                && prev_sp == cur.0
                && prev_ids == cur.1
            {
                for slot in 0..4 {
                    if cur.2[slot] < prev_pp[slot] {
                        let used = u32::from(prev_pp[slot] - cur.2[slot]);
                        *self.by_move_id.entry(cur.1[slot]).or_default() += used;
                        match cur.1[slot] {
                            33 => self.tackle += used,
                            52 => self.ember += used,
                            108 => {
                                self.smokescreen += used;
                                if battle.opponent.species_index == 159 {
                                    self.croconaw_smokescreen += used;
                                }
                                if battle.opponent.species_index == 123 {
                                    self.scyther_smokescreen += used;
                                }
                                if battle.opponent.species_index == 241 {
                                    self.miltank_smokescreen += used;
                                }
                                if battle.opponent.species_index == 94 {
                                    self.gengar_smokescreen += used;
                                }
                            }
                            _ => self.other_moves += used,
                        }
                    }
                }
            }
            self.prev_player = Some(cur);
        }
        Ok(obs)
    }

    fn frames(&self) -> u64 {
        self.inner.frames()
    }
}

#[derive(Debug, Clone)]
struct Trial {
    wait: u64,
    won: bool,
    outcome: BattleOutcome,
    hp_left: u16,
    frames: u64,
    tackle: u32,
    ember: u32,
    smokescreen: u32,
    croconaw_smokescreen: u32,
    scyther_smokescreen: u32,
    potions_used: u32,
    other_moves: u32,
    by_move_id: BTreeMap<u8, u32>,
    lead_note: Option<String>,
    foe_note: Option<String>,
}

fn capture_before_azalea_rival(root: &Path) -> (PathBuf, Kept) {
    let blank = blank_cartridge(root);
    let start = fs::read(blank.join("working.sav")).unwrap();
    let mut client = worker(&blank);
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    assert_eq!(driver.game, Game::Crystal);
    let mut run = Run::new(&mut driver);
    let mut trip = Trip::default().on_hop(|_: &mut Run<'_, WorkerDriver<'_>>, hop| {
        let obs = hop.observation;
        let ready = map_is(obs, "AZALEA_TOWN")
            && obs.story.is_some_and(|s| s.cleared_slowpoke_well)
            && obs
                .player
                .as_ref()
                .is_some_and(|p| p.badges & HIVE_BADGE != 0)
            && !lead_hurt(obs);
        Ok(if ready { Next::Stop } else { Next::GoOn })
    });
    let went =
        tree::reach_ilex_forest_with_headbutt_with(&mut run, CrystalStarter::Cyndaquil, &mut trip);
    assert!(
        matches!(went, Ok(Went::Stopped(_))),
        "did not stop before Azalea rival: {went:?}"
    );
    let (settings, memory) = (trip.settings, trip.memory.clone());
    drop(trip);
    let kept = run
        .keep("before-azalea-rival", &start, settings, &memory)
        .unwrap();
    (blank, kept)
}

fn trigger_azalea_rival(driver: &mut WorkerDriver<'_>, wait: u64) {
    if wait > 0 {
        driver.idle(wait).unwrap();
    }
    let mut obs = walk::walk(
        driver,
        azalea_town_key(),
        Goal::Tile(3, 10),
        &[],
        WALK_BUDGET,
    )
    .unwrap();
    let limit = driver.frames() + 8_000;
    while obs.scene != Scene::Battle {
        assert!(
            driver.frames() < limit,
            "rival battle did not trigger (scene {:?}, loc {:?})",
            obs.scene,
            obs.location
        );
        obs = if obs.scene == Scene::Overworld {
            driver.run(&press(LEFT, 12, 8)).unwrap()
        } else {
            driver.run(&press(A, 4, 12)).unwrap()
        };
    }
}

#[test]
#[ignore = "Requires the private Crystal ROM and built native bridge"]
fn azalea_rival_paired_arena() {
    let scratch = Scratch::new("rival");
    let (session_dir, kept) = capture_before_azalea_rival(&scratch.0);
    let waits = fixed_waits();
    let policies = [
        ("legacy_type_only", BattlePlan::LEGACY),
        ("expected_damage", BattlePlan::DAMAGE_ONLY),
        ("expected_damage_smokescreen_2", BattlePlan::SMOKESCREEN),
        ("search", BattlePlan::SEARCH),
    ];
    println!(
        "=== Arena: Azalea Rival (Cyndaquil) ({COPIES} fixed waits per policy, stride {WAIT_STRIDE}) ==="
    );
    let mut results: Vec<(&str, Vec<Trial>)> = Vec::new();
    for (name, plan) in policies {
        let next = AtomicUsize::new(0);
        let mut trials: Vec<Trial> = thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let idx = next.fetch_add(1, Ordering::Relaxed);
                            if idx >= COPIES {
                                return mine;
                            }
                            let wait = waits[idx];
                            let work = scratch.0.join(format!("{name}-{idx}"));
                            fs::create_dir(&work).unwrap();
                            let (branch, copy) =
                                session::branch(&session_dir, &kept.notes.checkpoint, &work)
                                    .unwrap();
                            let mut client = worker(&branch);
                            let mut driver = WorkerDriver::start(&mut client).unwrap();
                            driver.restore(&copy).unwrap();
                            trigger_azalea_rival(&mut driver, wait);
                            let start_frames = driver.frames();
                            let mut counter = MoveCounter::new(&mut driver);
                            let (_, outcome) =
                                fight_with_plan(&mut counter, BATTLE_BUDGET, Returns::NEVER, plan)
                                    .unwrap();
                            let frames = counter.frames() - start_frames;
                            let hp_left = counter
                                .run(&[Segment { keys: 0, frames: 1 }])
                                .ok()
                                .and_then(|o| o.party)
                                .and_then(|p| p.iter().find(|m| !m.egg).map(|m| m.hp))
                                .unwrap_or(0);
                            mine.push(Trial {
                                wait,
                                won: outcome == BattleOutcome::Won,
                                outcome,
                                hp_left,
                                frames,
                                tackle: counter.tackle,
                                ember: counter.ember,
                                smokescreen: counter.smokescreen,
                                croconaw_smokescreen: counter.croconaw_smokescreen,
                                scyther_smokescreen: counter.scyther_smokescreen,
                                potions_used: counter.potions_used,
                                other_moves: counter.other_moves,
                                by_move_id: counter.by_move_id,
                                lead_note: counter.saw_lead,
                                foe_note: counter.saw_croconaw,
                            });
                            let _ = fs::remove_dir_all(&work);
                        }
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
        trials.sort_by_key(|t| t.wait);
        let wins = trials.iter().filter(|t| t.won).count();
        let total_frames: u64 = trials.iter().map(|t| t.frames).sum();
        let tackle: u32 = trials.iter().map(|t| t.tackle).sum();
        let ember: u32 = trials.iter().map(|t| t.ember).sum();
        let smokescreen: u32 = trials.iter().map(|t| t.smokescreen).sum();
        let max_croconaw_smokescreen: u32 = trials
            .iter()
            .map(|t| t.croconaw_smokescreen)
            .max()
            .unwrap_or(0);
        let other_moves: u32 = trials.iter().map(|t| t.other_moves).sum();
        let lead = trials
            .iter()
            .find_map(|t| t.lead_note.as_deref())
            .unwrap_or("none");
        let foe = trials
            .iter()
            .find_map(|t| t.foe_note.as_deref())
            .unwrap_or("none");
        let non_decided = trials
            .iter()
            .filter(|t| !matches!(t.outcome, BattleOutcome::Won | BattleOutcome::Lost))
            .count();
        println!(
            "policy={name} wins={wins}/{COPIES} ({:.1}%) other={non_decided} avg_frames={} tackle={tackle} ember={ember} smokescreen={smokescreen} max_croconaw_smokescreen={max_croconaw_smokescreen} other_moves={other_moves}",
            wins as f64 * 100.0 / COPIES as f64,
            total_frames / COPIES as u64,
        );
        println!("  sample lead: {lead}");
        println!("  sample foe:  {foe}");
        assert_eq!(trials.len(), COPIES);
        assert!(
            trials.iter().any(|t| t.foe_note.is_some()),
            "policy {name} never observed Croconaw"
        );
        assert!(
            max_croconaw_smokescreen <= 2,
            "policy {name} exceeded max 2 Smokescreens on Croconaw: {max_croconaw_smokescreen}"
        );
        results.push((name, trials));
    }
    let print_pair = |base_name: &str, base: &[Trial], name: &str, other: &[Trial]| {
        let mut both_win = 0usize;
        let mut both_lose = 0usize;
        let mut base_only = 0usize;
        let mut other_only = 0usize;
        for (a, b) in base.iter().zip(other.iter()) {
            assert_eq!(a.wait, b.wait);
            match (a.won, b.won) {
                (true, true) => both_win += 1,
                (false, false) => both_lose += 1,
                (true, false) => base_only += 1,
                (false, true) => other_only += 1,
            }
        }
        println!(
            "  paired {name} vs {base_name}: both_win={both_win} other_only={other_only} base_only={base_only} both_lose={both_lose}"
        );
    };
    print_pair(results[0].0, &results[0].1, results[1].0, &results[1].1);
    print_pair(results[0].0, &results[0].1, results[2].0, &results[2].1);
    print_pair(results[1].0, &results[1].1, results[2].0, &results[2].1);
    print_pair(results[2].0, &results[2].1, results[3].0, &results[3].1);
}

fn clear_to_overworld(driver: &mut impl Driver, limit_frames: u64) -> Observation {
    let mut obs = driver.run(&[Segment { keys: 0, frames: 2 }]).unwrap();
    let deadline = driver.frames() + limit_frames;
    while obs.scene != Scene::Overworld {
        assert!(
            driver.frames() < deadline,
            "did not return to overworld (scene {:?}, loc {:?})",
            obs.scene,
            obs.location
        );
        obs = if obs.scene == Scene::Battle {
            let (after, _) =
                fight_with_plan(driver, BATTLE_BUDGET, Returns::NEVER, BattlePlan::DEFAULT)
                    .unwrap();
            after
        } else {
            driver.run(&press(B, 4, 10)).unwrap()
        };
    }
    obs
}

fn capture_before_bugsy(root: &Path, starter: CrystalStarter) -> (PathBuf, Kept) {
    let blank = blank_cartridge(root);
    let start = fs::read(blank.join("working.sav")).unwrap();
    let mut client = worker(&blank);
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    assert_eq!(driver.game, Game::Crystal);
    let mut run = Run::new(&mut driver);
    let mut trip =
        Trip::new(Settings::default()).on_hop(|_: &mut Run<'_, WorkerDriver<'_>>, hop| {
            let obs = hop.observation;
            let has_hive = obs
                .player
                .as_ref()
                .is_some_and(|p| p.badges & HIVE_BADGE != 0);
            if map_is(obs, "AZALEA_GYM") && !has_hive {
                Ok(Next::Stop)
            } else {
                Ok(Next::GoOn)
            }
        });
    let went = tree::reach_ilex_forest_with_headbutt_with(&mut run, starter, &mut trip).unwrap();
    assert!(
        matches!(went, Went::Stopped(_)),
        "did not reach AZALEA_GYM for {starter:?}: {went:?}"
    );
    let (settings, mut memory) = (trip.settings, trip.memory.clone());
    drop(trip);

    // Clear intercepting Azalea Gym trainers once, heal if hurt, and stand
    // right beside Bugsy at (5, 7) with full HP before checkpointing.
    let gym = azalea_gym_key();
    let targets = [
        ((5, 8), UP),
        ((4, 7), RIGHT),
        ((6, 7), LEFT),
        ((5, 6), DOWN),
    ];
    let mut chosen_facing = UP;
    let mut stood_by_bugsy = false;
    for _attempt in 0..8 {
        let mut obs = clear_to_overworld(&mut run, 8_000);
        if !map_is(&obs, "AZALEA_GYM") {
            let mut trip = Trip::resume(settings, memory.clone()).on_hop(
                |_: &mut Run<'_, WorkerDriver<'_>>, hop| {
                    let has_hive = hop
                        .observation
                        .player
                        .as_ref()
                        .is_some_and(|p| p.badges & HIVE_BADGE != 0);
                    if map_is(hop.observation, "AZALEA_GYM") && !has_hive {
                        Ok(Next::Stop)
                    } else {
                        Ok(Next::GoOn)
                    }
                },
            );
            let went = tree::learn_headbutt_with(&mut run, &mut trip).unwrap();
            assert!(
                matches!(went, Went::Stopped(_)),
                "did not re-enter AZALEA_GYM: {went:?}"
            );
            memory = trip.memory.clone();
            drop(trip);
            obs = clear_to_overworld(&mut run, 8_000);
        }
        assert!(
            obs.player
                .as_ref()
                .is_none_or(|p| p.badges & HIVE_BADGE == 0),
            "unexpectedly already beat Bugsy while staging arena"
        );
        // Walk to Bugsy's adjacent tile (5, 8) first; if a trainer intercepts,
        // defeat them and heal before taking the checkpoint.
        let mut reached = false;
        for &((tx, ty), facing) in &targets {
            match walk::walk(&mut run, gym, Goal::Tile(tx, ty), &[], WALK_BUDGET) {
                Ok(after) if after.scene == Scene::Overworld && map_is(&after, "AZALEA_GYM") => {
                    chosen_facing = facing;
                    reached = true;
                    break;
                }
                Ok(after) if after.scene == Scene::Battle => {
                    let (_, _) = fight_with_plan(
                        &mut run,
                        BATTLE_BUDGET,
                        Returns::NEVER,
                        BattlePlan::DEFAULT,
                    )
                    .unwrap();
                    let _ = clear_to_overworld(&mut run, 8_000);
                }
                Ok(_) | Err(_) => {
                    let _ = clear_to_overworld(&mut run, 8_000);
                }
            }
        }
        if !reached {
            continue;
        }
        obs = run.run(&[Segment { keys: 0, frames: 2 }]).unwrap();
        if lead_hurt(&obs) {
            // Exit gym to heal via road helper, then re-enter cleanly.
            let _ = walk::walk(&mut run, gym, Goal::Tile(4, 15), &[], WALK_BUDGET);
            let _ = run.run(&press(DOWN, 12, 20));
            let _ = clear_to_overworld(&mut run, 8_000);
            let mut trip = Trip::resume(settings, memory.clone()).on_hop(
                |_: &mut Run<'_, WorkerDriver<'_>>, hop| {
                    let has_hive = hop
                        .observation
                        .player
                        .as_ref()
                        .is_some_and(|p| p.badges & HIVE_BADGE != 0);
                    if map_is(hop.observation, "AZALEA_GYM")
                        && !has_hive
                        && !lead_hurt(hop.observation)
                    {
                        Ok(Next::Stop)
                    } else {
                        Ok(Next::GoOn)
                    }
                },
            );
            let went = tree::learn_headbutt_with(&mut run, &mut trip).unwrap();
            assert!(
                matches!(went, Went::Stopped(_)),
                "failed healing trip before Bugsy"
            );
            memory = trip.memory.clone();
            drop(trip);
            continue;
        }
        // Face Bugsy cleanly without stepping.
        let _ = run.run(&press(chosen_facing, 2, 6)).unwrap();
        stood_by_bugsy = true;
        break;
    }
    assert!(stood_by_bugsy, "could not reach Bugsy cleanly with full HP");
    let kept = run.keep("before-bugsy", &start, settings, &memory).unwrap();
    (blank, kept)
}

fn trigger_bugsy(driver: &mut WorkerDriver<'_>, wait: u64) {
    if wait > 0 {
        driver.idle(wait).unwrap();
    }
    let mut obs = driver.run(&[Segment { keys: 0, frames: 2 }]).unwrap();
    let deadline = driver.frames() + 8_000;
    let mut attempts = 0u32;
    while obs.scene != Scene::Battle {
        assert!(
            driver.frames() < deadline,
            "Bugsy battle did not trigger (scene {:?}, loc {:?})",
            obs.scene,
            obs.location
        );
        obs = if obs.scene == Scene::Overworld {
            if attempts == 0 {
                attempts += 1;
                driver.run(&press(A, 4, 12)).unwrap()
            } else {
                // In case the player wasn't facing Bugsy yet, try each cardinal facing.
                let dir = [UP, RIGHT, LEFT, DOWN][(attempts as usize) % 4];
                attempts += 1;
                let _ = driver.run(&press(dir, 2, 6)).unwrap();
                driver.run(&press(A, 4, 12)).unwrap()
            }
        } else {
            driver.run(&press(A, 4, 12)).unwrap()
        };
    }
}

fn run_bugsy_arena(label: &str, starter: CrystalStarter) {
    let scratch = Scratch::new(&format!("bugsy-{label}"));
    let (session_dir, kept) = capture_before_bugsy(&scratch.0, starter);
    let waits = fixed_waits();
    let policies = [
        ("legacy_type_only", BattlePlan::LEGACY),
        ("expected_damage", BattlePlan::DAMAGE_ONLY),
        ("expected_damage_smokescreen_2", BattlePlan::SMOKESCREEN),
        ("search", BattlePlan::SEARCH),
    ];
    println!(
        "=== Arena: Azalea Bugsy ({starter:?}, frame {}) ({COPIES} fixed waits per policy, stride {WAIT_STRIDE}) ===",
        kept.notes.frames
    );
    let mut results: Vec<(&str, Vec<Trial>)> = Vec::new();
    for (name, plan) in policies {
        let next = AtomicUsize::new(0);
        let mut trials: Vec<Trial> = thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let idx = next.fetch_add(1, Ordering::Relaxed);
                            if idx >= COPIES {
                                return mine;
                            }
                            let wait = waits[idx];
                            let work = scratch.0.join(format!("{name}-{idx}"));
                            fs::create_dir(&work).unwrap();
                            let (branch, copy) =
                                session::branch(&session_dir, &kept.notes.checkpoint, &work)
                                    .unwrap();
                            let mut client = worker(&branch);
                            let mut driver = WorkerDriver::start(&mut client).unwrap();
                            driver.restore(&copy).unwrap();
                            trigger_bugsy(&mut driver, wait);
                            let start_frames = driver.frames();
                            let mut counter = MoveCounter::new(&mut driver);
                            let (_, outcome) =
                                fight_with_plan(&mut counter, BATTLE_BUDGET, Returns::NEVER, plan)
                                    .unwrap();
                            let frames = counter.frames() - start_frames;
                            let hp_left = counter
                                .run(&[Segment { keys: 0, frames: 1 }])
                                .ok()
                                .and_then(|o| o.party)
                                .and_then(|p| p.iter().find(|m| !m.egg).map(|m| m.hp))
                                .unwrap_or(0);
                            mine.push(Trial {
                                wait,
                                won: outcome == BattleOutcome::Won,
                                outcome,
                                hp_left,
                                frames,
                                tackle: counter.tackle,
                                ember: counter.ember,
                                smokescreen: counter.smokescreen,
                                croconaw_smokescreen: counter.croconaw_smokescreen,
                                scyther_smokescreen: counter.scyther_smokescreen,
                                potions_used: counter.potions_used,
                                other_moves: counter.other_moves,
                                by_move_id: counter.by_move_id,
                                lead_note: counter.saw_lead,
                                foe_note: counter.saw_scyther,
                            });
                            let _ = fs::remove_dir_all(&work);
                        }
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
        trials.sort_by_key(|t| t.wait);
        let wins = trials.iter().filter(|t| t.won).count();
        let total_frames: u64 = trials.iter().map(|t| t.frames).sum();
        let mut winning_hp: Vec<u16> = trials.iter().filter(|t| t.won).map(|t| t.hp_left).collect();
        winning_hp.sort_unstable();
        let hp_summary = if winning_hp.is_empty() {
            "none".to_owned()
        } else {
            format!(
                "{}/{}/{}",
                winning_hp[0],
                winning_hp[winning_hp.len() / 2],
                winning_hp[winning_hp.len() - 1]
            )
        };
        let mut total_moves: BTreeMap<u8, u32> = BTreeMap::new();
        for t in &trials {
            for (&id, &cnt) in &t.by_move_id {
                *total_moves.entry(id).or_default() += cnt;
            }
        }
        let max_scyther_smokescreen: u32 = trials
            .iter()
            .map(|t| t.scyther_smokescreen)
            .max()
            .unwrap_or(0);
        let lead = trials
            .iter()
            .find_map(|t| t.lead_note.as_deref())
            .unwrap_or("none");
        let foe = trials
            .iter()
            .find_map(|t| t.foe_note.as_deref())
            .unwrap_or("none");
        let non_decided = trials
            .iter()
            .filter(|t| !matches!(t.outcome, BattleOutcome::Won | BattleOutcome::Lost))
            .count();
        println!(
            "policy={name} wins={wins}/{COPIES} ({:.1}%) other={non_decided} hp_min_med_max={hp_summary} avg_frames={} max_scyther_smokescreen={max_scyther_smokescreen} moves={total_moves:?}",
            wins as f64 * 100.0 / COPIES as f64,
            total_frames / COPIES as u64,
        );
        println!("  sample lead: {lead}");
        println!("  sample foe:  {foe}");
        assert_eq!(trials.len(), COPIES);
        assert!(
            trials.iter().any(|t| t.foe_note.is_some()),
            "policy {name} never observed Scyther"
        );
        assert!(
            max_scyther_smokescreen <= 2,
            "policy {name} exceeded max 2 Smokescreens on Scyther: {max_scyther_smokescreen}"
        );
        results.push((name, trials));
    }
    let print_pair = |base_name: &str, base: &[Trial], name: &str, other: &[Trial]| {
        let mut both_win = 0usize;
        let mut both_lose = 0usize;
        let mut base_only = 0usize;
        let mut other_only = 0usize;
        for (a, b) in base.iter().zip(other.iter()) {
            assert_eq!(a.wait, b.wait);
            match (a.won, b.won) {
                (true, true) => both_win += 1,
                (false, false) => both_lose += 1,
                (true, false) => base_only += 1,
                (false, true) => other_only += 1,
            }
        }
        println!(
            "  paired {name} vs {base_name}: both_win={both_win} other_only={other_only} base_only={base_only} both_lose={both_lose}"
        );
    };
    print_pair(results[0].0, &results[0].1, results[1].0, &results[1].1);
    print_pair(results[0].0, &results[0].1, results[2].0, &results[2].1);
    print_pair(results[1].0, &results[1].1, results[2].0, &results[2].1);
    print_pair(results[2].0, &results[2].1, results[3].0, &results[3].1);
}

#[test]
#[ignore = "Requires the private Crystal ROM and built native bridge"]
fn azalea_bugsy_paired_arena() {
    run_bugsy_arena("cyndaquil", CrystalStarter::Cyndaquil);
}

#[test]
#[ignore = "Requires the private Crystal ROM and built native bridge"]
fn azalea_bugsy_chikorita_paired_arena() {
    run_bugsy_arena("chikorita", CrystalStarter::Chikorita);
}

#[test]
#[ignore = "Requires the private Crystal ROM and built native bridge"]
fn azalea_bugsy_totodile_paired_arena() {
    run_bugsy_arena("totodile", CrystalStarter::Totodile);
}

fn heal_at_center(driver: &mut impl Driver, center: (Option<u8>, u8)) -> Observation {
    let _ = walk::walk(driver, center, Goal::Tile(3, 3), &[], WALK_BUDGET)
        .expect("walk to Pokemon Center counter");
    let _ = walk::tap(driver, UP).unwrap();
    let mut obs = driver.run(&press(A, 4, 20)).unwrap();
    let deadline = driver.frames() + 12_000;
    while obs.scene != Scene::Overworld {
        assert!(
            driver.frames() < deadline,
            "nurse heal did not finish (scene {:?}, text {:?})",
            obs.scene,
            obs.screen_text
        );
        let key = if obs
            .menu
            .as_ref()
            .is_some_and(|m| m.cursor_line.contains("YES"))
        {
            A
        } else {
            B
        };
        obs = driver.run(&press(key, 4, 14)).unwrap();
    }
    assert!(!lead_hurt(&obs), "nurse did not heal lead: {:?}", obs.party);
    obs
}

fn capture_before_bugsy_with_potions(root: &Path, starter: CrystalStarter) -> (PathBuf, Kept, u8) {
    let blank = blank_cartridge(root);
    let start = fs::read(blank.join("working.sav")).unwrap();
    let rom = fs::read(crystal_rom()).unwrap();
    let graph = WorldGraph::from_crystal_rom(&rom).expect("parse Crystal 1.1 WorldGraph");
    let azalea_mart = MapKey {
        group: 8,
        map_id: 3,
    };
    let mut client = worker(&blank);
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    assert_eq!(driver.game, Game::Crystal);
    let mut run = Run::new(&mut driver);
    let mut trip =
        Trip::new(Settings::default()).on_hop(|_: &mut Run<'_, WorkerDriver<'_>>, hop| {
            let obs = hop.observation;
            let has_hive = obs
                .player
                .as_ref()
                .is_some_and(|p| p.badges & HIVE_BADGE != 0);
            let cleared_well = obs.story.is_some_and(|s| s.cleared_slowpoke_well);
            if map_is(obs, "AZALEA_TOWN") && cleared_well && !has_hive && !lead_hurt(obs) {
                Ok(Next::Stop)
            } else {
                Ok(Next::GoOn)
            }
        });
    let went = tree::reach_ilex_forest_with_headbutt_with(&mut run, starter, &mut trip).unwrap();
    assert!(
        matches!(went, Went::Stopped(_)),
        "did not reach AZALEA_TOWN healed before Bugsy for {starter:?}: {went:?}"
    );
    let (settings, mut memory) = (trip.settings, trip.memory.clone());
    drop(trip);

    // Shop at AZALEA_MART via WorldGraph BEFORE entering AZALEA_GYM so we never
    // have to backtrack past the gym's one-way path.
    let outside = clear_to_overworld(&mut run, 8_000);
    let start_map = MapKey {
        group: outside
            .location
            .as_ref()
            .and_then(|l| l.map_group)
            .expect("group in AZALEA_TOWN"),
        map_id: outside
            .location
            .as_ref()
            .map(|l| l.map_id)
            .expect("map in AZALEA_TOWN"),
    };
    let route = graph
        .plan_route(start_map, azalea_mart, Capabilities::none())
        .expect("WorldGraph route to AZALEA_MART");
    let _ = graph
        .follow_route(&mut run, azalea_mart, &Capabilities::none(), &[], 6)
        .expect("follow WorldGraph route into AZALEA_MART");
    println!("azalea_mart_route={route:?}");

    let mart_obs = walk::walk(
        &mut run,
        azalea_mart.to_walk_key(),
        Goal::Tile(3, 3),
        &[],
        WALK_BUDGET,
    )
    .expect("walk to Azalea Mart counter");
    let _ = walk::tap(&mut run, LEFT).unwrap();
    let mut clerk_obs = run
        .run(&[
            Segment {
                keys: u16::from(A),
                frames: 4,
            },
            Segment {
                keys: 0,
                frames: 24,
            },
        ])
        .unwrap();
    for _ in 0..20 {
        if clerk_obs.menu.is_some() {
            break;
        }
        clerk_obs = run
            .run(&[
                Segment {
                    keys: u16::from(A),
                    frames: 4,
                },
                Segment {
                    keys: 0,
                    frames: 20,
                },
            ])
            .unwrap();
    }
    assert!(
        clerk_obs.menu.is_some(),
        "expected Azalea Mart clerk menu at {:?} (from {:?})",
        clerk_obs.location,
        mart_obs.location
    );
    let target = bugsy_shopping_target(0);
    let (after_shop, plan) =
        shop_at_mart(&mut run, &clerk_obs, &target, 120_000).expect("buy Potions at Azalea Mart");
    let potions_bought: u8 = plan
        .buys
        .iter()
        .filter(|b| b.item == ITEM_POTION)
        .map(|b| b.buy)
        .sum();
    let potions_after = after_shop
        .pockets
        .as_ref()
        .and_then(|p| p.item_count(ITEM_POTION))
        .unwrap_or(0);
    println!(
        "azalea_shop: plan={plan:?} potions_bought={potions_bought} potions_after={potions_after} money_after={}",
        after_shop.player.as_ref().map_or(0, |p| p.money)
    );
    assert!(
        potions_after > 0,
        "expected at least 1 Potion before Bugsy (got {potions_after}, plan {plan:?})"
    );

    // Exit Mart, heal at PokeCenter via road helper, re-enter gym, and stand beside Bugsy.
    let _ = walk::walk(
        &mut run,
        azalea_mart.to_walk_key(),
        Goal::Tile(3, 7),
        &[],
        WALK_BUDGET,
    );
    let _ = run.run(&press(DOWN, 12, 20));
    let _ = clear_to_overworld(&mut run, 8_000);
    let mut trip =
        Trip::resume(settings, memory.clone()).on_hop(|_: &mut Run<'_, WorkerDriver<'_>>, hop| {
            let has_hive = hop
                .observation
                .player
                .as_ref()
                .is_some_and(|p| p.badges & HIVE_BADGE != 0);
            if map_is(hop.observation, "AZALEA_GYM") && !has_hive && !lead_hurt(hop.observation) {
                Ok(Next::Stop)
            } else {
                Ok(Next::GoOn)
            }
        });
    let went = tree::learn_headbutt_with(&mut run, &mut trip).unwrap();
    assert!(
        matches!(went, Went::Stopped(_)),
        "did not re-enter AZALEA_GYM healed after shopping: {went:?}"
    );
    memory = trip.memory.clone();
    drop(trip);
    let _ = clear_to_overworld(&mut run, 8_000);

    let gym = azalea_gym_key();
    let targets = [
        ((5, 8), UP),
        ((4, 7), RIGHT),
        ((6, 7), LEFT),
        ((5, 6), DOWN),
    ];
    let mut chosen_facing = UP;
    let mut stood = false;
    for _ in 0..8 {
        let obs = clear_to_overworld(&mut run, 8_000);
        if !map_is(&obs, "AZALEA_GYM") {
            let mut trip = Trip::resume(settings, memory.clone()).on_hop(
                |_: &mut Run<'_, WorkerDriver<'_>>, hop| {
                    let has_hive = hop
                        .observation
                        .player
                        .as_ref()
                        .is_some_and(|p| p.badges & HIVE_BADGE != 0);
                    if map_is(hop.observation, "AZALEA_GYM") && !has_hive {
                        Ok(Next::Stop)
                    } else {
                        Ok(Next::GoOn)
                    }
                },
            );
            let _ = tree::learn_headbutt_with(&mut run, &mut trip).unwrap();
            memory = trip.memory.clone();
            drop(trip);
            continue;
        }
        for &((tx, ty), facing) in &targets {
            match walk::walk(&mut run, gym, Goal::Tile(tx, ty), &[], WALK_BUDGET) {
                Ok(after) if after.scene == Scene::Overworld && map_is(&after, "AZALEA_GYM") => {
                    chosen_facing = facing;
                    stood = true;
                    break;
                }
                Ok(after) if after.scene == Scene::Battle => {
                    let _ = fight_with_plan(
                        &mut run,
                        BATTLE_BUDGET,
                        Returns::NEVER,
                        BattlePlan::DEFAULT,
                    )
                    .unwrap();
                    let _ = clear_to_overworld(&mut run, 8_000);
                }
                Ok(_) | Err(_) => {
                    let _ = clear_to_overworld(&mut run, 8_000);
                }
            }
        }
        if stood {
            break;
        }
    }
    assert!(stood, "could not stand beside Bugsy after shopping");
    let mut ready_obs = run.run(&[Segment { keys: 0, frames: 2 }]).unwrap();
    if lead_hurt(&ready_obs) {
        // Exit gym, heal at Azalea Pokecenter, and walk back beside Bugsy
        // (all intercepting trainers are already defeated) for a full-HP start.
        let mut exited = false;
        for goal in [Goal::Tile(4, 15), Goal::Tile(5, 15), Goal::Edge(DOWN)] {
            if let Ok(after) = walk::walk(&mut run, gym, goal, &[], WALK_BUDGET)
                && map_is(&after, "AZALEA_GYM")
            {
                let _ = run.run(&press(DOWN, 12, 20));
                let out = clear_to_overworld(&mut run, 8_000);
                if !map_is(&out, "AZALEA_GYM") {
                    exited = true;
                    break;
                }
            }
        }
        if exited {
            let azalea_center = MapKey {
                group: 8,
                map_id: 1,
            };
            let _ = graph
                .follow_route(&mut run, azalea_center, &Capabilities::none(), &[], 8)
                .expect("WorldGraph route to AZALEA_POKECENTER_1F");
            let _ = heal_at_center(&mut run, azalea_center.to_walk_key());
            let azalea_gym = MapKey {
                group: 8,
                map_id: 5,
            };
            let _ = graph
                .follow_route(&mut run, azalea_gym, &Capabilities::none(), &[], 8)
                .expect("WorldGraph route back to AZALEA_GYM");
            let mut re_stood = false;
            for &((tx, ty), facing) in &targets {
                if let Ok(after) = walk::walk(&mut run, gym, Goal::Tile(tx, ty), &[], WALK_BUDGET)
                    && after.scene == Scene::Overworld
                    && map_is(&after, "AZALEA_GYM")
                {
                    chosen_facing = facing;
                    re_stood = true;
                    break;
                }
            }
            assert!(re_stood, "could not walk back beside Bugsy after healing");
            ready_obs = run.run(&[Segment { keys: 0, frames: 2 }]).unwrap();
        }
    }
    if let Some(lead) = ready_obs
        .party
        .as_ref()
        .and_then(|p| p.iter().find(|m| !m.egg))
    {
        println!(
            "before_bugsy_potions_lead: Lv{} HP {}/{} potions={potions_after} loc={:?}",
            lead.level, lead.hp, lead.max_hp, ready_obs.location
        );
    }
    assert!(
        !lead_hurt(&ready_obs),
        "expected full-HP lead before Bugsy after Azalea Pokecenter heal, got {:?}",
        ready_obs.party
    );
    let _ = run.run(&press(chosen_facing, 2, 6)).unwrap();
    let kept = run
        .keep("before-bugsy-potions", &start, settings, &memory)
        .unwrap();
    (blank, kept, potions_after)
}

#[test]
#[ignore = "Requires the private Crystal ROM and built native bridge"]
fn azalea_bugsy_chikorita_potions_paired_arena() {
    let scratch = Scratch::new("bugsy-chikorita-potions");
    let (session_dir, kept, potions_start) =
        capture_before_bugsy_with_potions(&scratch.0, CrystalStarter::Chikorita);
    let waits = fixed_waits();
    let policies = [
        ("legacy_type_only", BattlePlan::LEGACY),
        ("expected_damage_smokescreen_2", BattlePlan::SMOKESCREEN),
        ("with_heals", BattlePlan::WITH_HEALS),
    ];
    println!(
        "=== Arena: Azalea Bugsy + Potions (Chikorita, potions={potions_start}, frame {}) ({COPIES} fixed waits per policy, stride {WAIT_STRIDE}) ===",
        kept.notes.frames
    );
    let mut results: Vec<(&str, Vec<Trial>)> = Vec::new();
    for (name, plan) in policies {
        let next = AtomicUsize::new(0);
        let mut trials: Vec<Trial> = thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let idx = next.fetch_add(1, Ordering::Relaxed);
                            if idx >= COPIES {
                                return mine;
                            }
                            let wait = waits[idx];
                            let work = scratch.0.join(format!("{name}-{idx}"));
                            fs::create_dir(&work).unwrap();
                            let (branch, copy) =
                                session::branch(&session_dir, &kept.notes.checkpoint, &work)
                                    .unwrap();
                            let mut client = worker(&branch);
                            let mut driver = WorkerDriver::start(&mut client).unwrap();
                            driver.restore(&copy).unwrap();
                            trigger_bugsy(&mut driver, wait);
                            let start_frames = driver.frames();
                            let mut counter = MoveCounter::new(&mut driver);
                            let (_, outcome) =
                                fight_with_plan(&mut counter, BATTLE_BUDGET, Returns::NEVER, plan)
                                    .unwrap();
                            let frames = counter.frames() - start_frames;
                            let hp_left = counter
                                .run(&[Segment { keys: 0, frames: 1 }])
                                .ok()
                                .and_then(|o| o.party)
                                .and_then(|p| p.iter().find(|m| !m.egg).map(|m| m.hp))
                                .unwrap_or(0);
                            mine.push(Trial {
                                wait,
                                won: outcome == BattleOutcome::Won,
                                outcome,
                                hp_left,
                                frames,
                                tackle: counter.tackle,
                                ember: counter.ember,
                                smokescreen: counter.smokescreen,
                                croconaw_smokescreen: counter.croconaw_smokescreen,
                                scyther_smokescreen: counter.scyther_smokescreen,
                                potions_used: counter.potions_used,
                                other_moves: counter.other_moves,
                                by_move_id: counter.by_move_id,
                                lead_note: counter.saw_lead,
                                foe_note: counter.saw_scyther,
                            });
                            let _ = fs::remove_dir_all(&work);
                        }
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
        trials.sort_by_key(|t| t.wait);
        let wins = trials.iter().filter(|t| t.won).count();
        let total_frames: u64 = trials.iter().map(|t| t.frames).sum();
        let total_potions: u32 = trials.iter().map(|t| t.potions_used).sum();
        let mut winning_hp: Vec<u16> = trials.iter().filter(|t| t.won).map(|t| t.hp_left).collect();
        winning_hp.sort_unstable();
        let hp_summary = if winning_hp.is_empty() {
            "none".to_owned()
        } else {
            format!(
                "{}/{}/{}",
                winning_hp[0],
                winning_hp[winning_hp.len() / 2],
                winning_hp[winning_hp.len() - 1]
            )
        };
        let mut total_moves: BTreeMap<u8, u32> = BTreeMap::new();
        for t in &trials {
            for (&id, &cnt) in &t.by_move_id {
                *total_moves.entry(id).or_default() += cnt;
            }
        }
        let lead = trials
            .iter()
            .find_map(|t| t.lead_note.as_deref())
            .unwrap_or("none");
        let foe = trials
            .iter()
            .find_map(|t| t.foe_note.as_deref())
            .unwrap_or("none");
        let non_decided = trials
            .iter()
            .filter(|t| !matches!(t.outcome, BattleOutcome::Won | BattleOutcome::Lost))
            .count();
        println!(
            "policy={name} wins={wins}/{COPIES} ({:.1}%) other={non_decided} hp_min_med_max={hp_summary} avg_frames={} potions_used={total_potions} moves={total_moves:?}",
            wins as f64 * 100.0 / COPIES as f64,
            total_frames / COPIES as u64,
        );
        println!("  sample lead: {lead}");
        println!("  sample foe:  {foe}");
        assert_eq!(trials.len(), COPIES);
        assert!(
            trials.iter().any(|t| t.foe_note.is_some()),
            "policy {name} never observed Scyther"
        );
        results.push((name, trials));
    }
    let print_pair = |base_name: &str, base: &[Trial], name: &str, other: &[Trial]| {
        let mut both_win = 0usize;
        let mut both_lose = 0usize;
        let mut base_only = 0usize;
        let mut other_only = 0usize;
        for (a, b) in base.iter().zip(other.iter()) {
            assert_eq!(a.wait, b.wait);
            match (a.won, b.won) {
                (true, true) => both_win += 1,
                (false, false) => both_lose += 1,
                (true, false) => base_only += 1,
                (false, true) => other_only += 1,
            }
        }
        println!(
            "  paired {name} vs {base_name}: both_win={both_win} other_only={other_only} base_only={base_only} both_lose={both_lose}"
        );
    };
    print_pair(results[0].0, &results[0].1, results[1].0, &results[1].1);
    print_pair(results[0].0, &results[0].1, results[2].0, &results[2].1);
    print_pair(results[1].0, &results[1].1, results[2].0, &results[2].1);
}

fn run_ilex_30_waits(label: &str, starter: CrystalStarter) {
    let mut waits = Vec::with_capacity(30);
    waits.push(211u64);
    for i in 0..29u64 {
        waits.push(i * 19);
    }
    let scratch = Scratch::new(&format!("ilex-30-{label}"));
    let next = AtomicUsize::new(0);
    let outcomes: Vec<(u64, ResultKind, u64, u32)> = thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        if idx >= waits.len() {
                            return mine;
                        }
                        let wait = waits[idx];
                        let work = scratch.0.join(format!("run-{idx}-{wait}"));
                        fs::create_dir(&work).unwrap();
                        let session_dir = blank_cartridge(&work);
                        let mut client = worker(&session_dir);
                        let mut driver = WorkerDriver::start(&mut client).unwrap();
                        let mut run = Run::new(&mut driver);
                        run.idle(wait).unwrap();
                        let mut trip = Trip::default();
                        let went = tree::reach_ilex_forest_with_headbutt_with(
                            &mut run, starter, &mut trip,
                        );
                        let frames = run.frames();
                        let blackouts = run.losses().map_or(0, |l| l.blackouts);
                        let kind = match went {
                            Ok(Went::Arrived(obs))
                                if tree::knows(&obs, tree::HEADBUTT) == Some(true) =>
                            {
                                ResultKind::Arrived
                            }
                            Ok(other) => ResultKind::Other(format!("{other:?}")),
                            Err(err) if err.to_string().to_ascii_lowercase().contains("shiny") => {
                                ResultKind::ShinyStop
                            }
                            Err(err) => ResultKind::Err(err.to_string()),
                        };
                        mine.push((wait, kind, frames, blackouts));
                        let _ = fs::remove_dir_all(&work);
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    let mut arrived = 0usize;
    let mut shiny_stops = 0usize;
    let mut errors = Vec::new();
    let mut frames_ok = Vec::new();
    let mut blackouts_ok = Vec::new();
    for (wait, kind, frames, blackouts) in outcomes {
        match kind {
            ResultKind::Arrived => {
                arrived += 1;
                frames_ok.push(frames);
                blackouts_ok.push(blackouts);
            }
            ResultKind::ShinyStop => shiny_stops += 1,
            ResultKind::Other(msg) | ResultKind::Err(msg) => {
                errors.push(format!(
                    "wait={wait} frames={frames} blackouts={blackouts}: {msg}"
                ));
            }
        }
    }
    frames_ok.sort_unstable();
    blackouts_ok.sort_unstable();
    let f_summary = if frames_ok.is_empty() {
        "none".to_owned()
    } else {
        format!(
            "{}/{}/{}",
            frames_ok[0],
            frames_ok[frames_ok.len() / 2],
            frames_ok[frames_ok.len() - 1]
        )
    };
    let b_summary = if blackouts_ok.is_empty() {
        "none".to_owned()
    } else {
        format!(
            "{}/{}/{}",
            blackouts_ok[0],
            blackouts_ok[blackouts_ok.len() / 2],
            blackouts_ok[blackouts_ok.len() - 1]
        )
    };
    println!(
        "=== Ilex 30 waits ({starter:?}, #183) === arrived={arrived} shiny_stops={shiny_stops} errors={} frames_min_med_max={f_summary} blackouts_min_med_max={b_summary}",
        errors.len()
    );
    assert!(errors.is_empty(), "stuck or errored runs: {errors:#?}");
    assert_eq!(arrived + shiny_stops, 30);
}

#[test]
#[ignore = "Requires the private Crystal ROM and built native bridge"]
fn worn_chikorita_ilex_30_waits() {
    run_ilex_30_waits("chikorita", CrystalStarter::Chikorita);
}

#[test]
#[ignore = "Requires the private Crystal ROM and built native bridge"]
fn cyndaquil_ilex_30_waits() {
    run_ilex_30_waits("cyndaquil", CrystalStarter::Cyndaquil);
}

#[test]
#[ignore = "Requires the private Crystal ROM and built native bridge"]
fn totodile_ilex_30_waits() {
    run_ilex_30_waits("totodile", CrystalStarter::Totodile);
}

enum ResultKind {
    Arrived,
    ShinyStop,
    Other(String),
    Err(String),
}

fn stock_goldenrod(run: &mut impl Driver, graph: &WorldGraph) -> (u8, u8) {
    let dept_2f = MapKey {
        group: 11,
        map_id: 12,
    };
    let _ = graph
        .follow_route(run, dept_2f, &Capabilities::none(), &[], 16)
        .expect("route to GOLDENROD_DEPT_STORE_2F");
    let _ = walk::walk(
        run,
        dept_2f.to_walk_key(),
        Goal::Tile(11, 5),
        &[],
        WALK_BUDGET,
    )
    .expect("walk to Dept. Store 2F clerk");
    let _ = walk::tap(run, RIGHT).unwrap();
    let mut clerk = run.run(&press(A, 4, 24)).unwrap();
    for _ in 0..20 {
        if clerk.menu.is_some() {
            break;
        }
        clerk = run.run(&press(A, 4, 20)).unwrap();
    }
    assert!(
        clerk.menu.is_some(),
        "Dept. Store 2F clerk menu did not open"
    );
    let target = ShoppingTarget {
        money_floor: 0,
        orders: vec![
            ItemOrder {
                item: ITEM_SUPER_POTION,
                name: "SUPER POTION",
                target_count: 5,
                unit_price: PRICE_SUPER_POTION,
                pocket: PocketKind::Items,
            },
            ItemOrder {
                item: ITEM_POTION,
                name: "POTION",
                target_count: 2,
                unit_price: PRICE_POTION,
                pocket: PocketKind::Items,
            },
        ],
    };
    let (after_shop, plan) =
        shop_at_mart(run, &clerk, &target, 120_000).expect("buy Super Potions at Dept 2F");
    let supers = after_shop
        .pockets
        .as_ref()
        .and_then(|p| p.item_count(ITEM_SUPER_POTION))
        .unwrap_or(0);
    let potions = after_shop
        .pockets
        .as_ref()
        .and_then(|p| p.item_count(ITEM_POTION))
        .unwrap_or(0);
    println!(
        "goldenrod_shop: spent={} supers={supers} potions={potions} money_after={}",
        plan.spent,
        after_shop.player.as_ref().map_or(0, |p| p.money)
    );

    (supers, potions)
}

fn capture_before_whitney(root: &Path, starter: CrystalStarter) -> (PathBuf, Kept, u8, u8) {
    let blank = blank_cartridge(root);
    let start = fs::read(blank.join("working.sav")).unwrap();
    let rom = fs::read(crystal_rom()).unwrap();
    let graph = WorldGraph::from_crystal_rom(&rom).expect("parse Crystal 1.1 WorldGraph");
    let center = MapKey {
        group: 11,
        map_id: 20,
    };
    let gym = MapKey {
        group: 11,
        map_id: 3,
    };
    let mut client = worker(&blank);
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    assert_eq!(driver.game, Game::Crystal);
    let mut run = Run::new(&mut driver);
    let mut trip = Trip::new(Settings::default());
    let went = egg::reach_day_care_with(&mut run, starter, &mut trip).unwrap();
    assert!(
        matches!(went, Went::Arrived(_)),
        "did not reach DAY_CARE for {starter:?}: {went:?}"
    );
    let (settings, memory) = (trip.settings, trip.memory.clone());
    drop(trip);

    // Heal at Goldenrod Pokecenter and buy Super Potions + Potions at Dept. Store 2F.
    let _ = graph
        .follow_route(&mut run, center, &Capabilities::none(), &[], 16)
        .expect("route to GOLDENROD_POKECENTER_1F");
    let _ = heal_at_center(&mut run, center.to_walk_key());

    let (supers, potions) = stock_goldenrod(&mut run, &graph);

    // Clear intercepting Goldenrod Gym trainers, heal to full HP, and stand at (8, 4) facing UP.
    let mut stood = false;
    for _ in 0..8 {
        let obs = clear_to_overworld(&mut run, 8_000);
        if lead_hurt(&obs) {
            let _ = graph
                .follow_route(&mut run, center, &Capabilities::none(), &[], 16)
                .expect("route to center to heal");
            let _ = heal_at_center(&mut run, center.to_walk_key());
        }
        let _ = graph
            .follow_route(&mut run, gym, &Capabilities::none(), &[], 16)
            .expect("route to GOLDENROD_GYM");
        match walk::walk(
            &mut run,
            gym.to_walk_key(),
            Goal::Tile(8, 4),
            &[],
            WALK_BUDGET,
        ) {
            Ok(after) if after.scene == Scene::Overworld && map_is(&after, "GOLDENROD_GYM") => {
                if !lead_hurt(&after) {
                    stood = true;
                    break;
                }
            }
            Ok(after) if after.scene == Scene::Battle => {
                let _ =
                    fight_with_plan(&mut run, BATTLE_BUDGET, Returns::NEVER, BattlePlan::DEFAULT)
                        .unwrap();
                let _ = clear_to_overworld(&mut run, 8_000);
            }
            Ok(_) | Err(_) => {
                let _ = clear_to_overworld(&mut run, 8_000);
            }
        }
    }
    assert!(stood, "could not reach Whitney (8, 4) at full HP");
    let _ = run.run(&press(UP, 2, 6)).unwrap();
    let kept = run
        .keep("before-whitney", &start, settings, &memory)
        .unwrap();
    (blank, kept, supers, potions)
}

#[derive(Debug, Clone)]
struct WhitneyTrial {
    wait: u64,
    won: bool,
    hp_left: u16,
    frames: u64,
    potions_used: u32,
    super_potions_used: u32,
    cures_used: u32,
    miltank_smokescreen: u32,
    by_move_id: BTreeMap<u8, u32>,
    lead_note: Option<String>,
    foe_note: Option<String>,
}

#[test]
#[ignore = "Requires the private Crystal ROM and built native bridge"]
fn goldenrod_whitney_paired_arena() {
    let scratch = Scratch::new("whitney");
    let (session_dir, kept, supers, potions) =
        capture_before_whitney(&scratch.0, CrystalStarter::Cyndaquil);
    let waits = fixed_waits();
    let policies = [
        ("smokescreen_default", BattlePlan::DEFAULT),
        ("with_cures", BattlePlan::WITH_CURES),
        ("with_heals", BattlePlan::WITH_HEALS),
        ("tactical", BattlePlan::TACTICAL),
        ("search", BattlePlan::SEARCH),
    ];
    println!(
        "=== Arena: Goldenrod Whitney (Cyndaquil, supers={supers}, potions={potions}, frame {}) ({COPIES} fixed waits per policy, stride {WAIT_STRIDE}) ===",
        kept.notes.frames
    );
    let mut results: Vec<(&str, Vec<WhitneyTrial>)> = Vec::new();
    for (name, plan) in policies {
        let next = AtomicUsize::new(0);
        let mut trials: Vec<WhitneyTrial> = thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let idx = next.fetch_add(1, Ordering::Relaxed);
                            if idx >= COPIES {
                                return mine;
                            }
                            let wait = waits[idx];
                            let work = scratch.0.join(format!("{name}-{idx}"));
                            fs::create_dir(&work).unwrap();
                            let (branch, copy) =
                                session::branch(&session_dir, &kept.notes.checkpoint, &work)
                                    .unwrap();
                            let mut client = worker(&branch);
                            let mut driver = WorkerDriver::start(&mut client).unwrap();
                            driver.restore(&copy).unwrap();
                            if wait > 0 {
                                driver.idle(wait).unwrap();
                            }
                            let _ = driver.run(&press(UP, 2, 6)).unwrap();
                            let mut obs = driver.run(&press(A, 4, 12)).unwrap();
                            let deadline = driver.frames() + 8_000;
                            while obs.scene != Scene::Battle {
                                assert!(
                                    driver.frames() < deadline,
                                    "Whitney battle did not start (scene {:?}, loc {:?})",
                                    obs.scene,
                                    obs.location
                                );
                                obs = driver.run(&press(A, 4, 12)).unwrap();
                            }
                            let start_frames = driver.frames();
                            let mut counter = MoveCounter::new(&mut driver);
                            let (_, outcome) =
                                fight_with_plan(&mut counter, BATTLE_BUDGET, Returns::NEVER, plan)
                                    .unwrap();
                            let frames = counter.frames() - start_frames;
                            let hp_left = counter
                                .run(&[Segment { keys: 0, frames: 1 }])
                                .ok()
                                .and_then(|o| o.party)
                                .and_then(|p| p.iter().find(|m| !m.egg).map(|m| m.hp))
                                .unwrap_or(0);
                            mine.push(WhitneyTrial {
                                wait,
                                won: outcome == BattleOutcome::Won,
                                hp_left,
                                frames,
                                potions_used: counter.potions_used,
                                super_potions_used: counter.super_potions_used,
                                cures_used: counter.cures_used,
                                miltank_smokescreen: counter.miltank_smokescreen,
                                by_move_id: counter.by_move_id,
                                lead_note: counter.saw_lead,
                                foe_note: counter.saw_miltank,
                            });
                            let _ = fs::remove_dir_all(&work);
                        }
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
        trials.sort_by_key(|t| t.wait);
        let wins = trials.iter().filter(|t| t.won).count();
        let total_frames: u64 = trials.iter().map(|t| t.frames).sum();
        let potions_used: u32 = trials.iter().map(|t| t.potions_used).sum();
        let supers_used: u32 = trials.iter().map(|t| t.super_potions_used).sum();
        let cures_used: u32 = trials.iter().map(|t| t.cures_used).sum();
        let max_miltank_smoke = trials
            .iter()
            .map(|t| t.miltank_smokescreen)
            .max()
            .unwrap_or(0);
        let mut winning_hp: Vec<u16> = trials.iter().filter(|t| t.won).map(|t| t.hp_left).collect();
        winning_hp.sort_unstable();
        let hp_summary = if winning_hp.is_empty() {
            "none".to_owned()
        } else {
            format!(
                "{}/{}/{}",
                winning_hp[0],
                winning_hp[winning_hp.len() / 2],
                winning_hp[winning_hp.len() - 1]
            )
        };
        let mut total_moves: BTreeMap<u8, u32> = BTreeMap::new();
        for t in &trials {
            for (&id, &cnt) in &t.by_move_id {
                *total_moves.entry(id).or_default() += cnt;
            }
        }
        let lead = trials
            .iter()
            .find_map(|t| t.lead_note.as_deref())
            .unwrap_or("none");
        let foe = trials
            .iter()
            .find_map(|t| t.foe_note.as_deref())
            .unwrap_or("none");
        println!(
            "policy={name} wins={wins}/{COPIES} ({:.1}%) hp_min_med_max={hp_summary} avg_frames={} supers_used={supers_used} potions_used={potions_used} cures_used={cures_used} max_miltank_smoke={max_miltank_smoke} moves={total_moves:?}",
            wins as f64 * 100.0 / COPIES as f64,
            total_frames / COPIES as u64,
        );
        println!("  sample lead: {lead}");
        println!("  sample foe:  {foe}");
        assert_eq!(trials.len(), COPIES);
        assert!(
            trials.iter().any(|t| t.foe_note.is_some()),
            "policy {name} never observed Miltank"
        );
        assert!(
            max_miltank_smoke <= 2,
            "policy {name} exceeded max 2 Smokescreens on Miltank: {max_miltank_smoke}"
        );
        results.push((name, trials));
    }
    for i in 1..results.len() {
        let mut both_win = 0usize;
        let mut both_lose = 0usize;
        let mut base_only = 0usize;
        let mut other_only = 0usize;
        for (a, b) in results[0].1.iter().zip(results[i].1.iter()) {
            assert_eq!(a.wait, b.wait);
            match (a.won, b.won) {
                (true, true) => both_win += 1,
                (false, false) => both_lose += 1,
                (true, false) => base_only += 1,
                (false, true) => other_only += 1,
            }
        }
        println!(
            "  paired {} vs {}: both_win={both_win} other_only={other_only} base_only={base_only} both_lose={both_lose}",
            results[i].0, results[0].0
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MortyRoute {
    EpisodeThree,
    Level28,
}

// Take the shorter walk around two optional trainers and heal before
// challenging Whitney. This fixture setup is independent of the policy under
// test. Both policies start much later from the same Morty-door checkpoint.
fn early_plain_badge(driver: &mut WorkerDriver<'_>, graph: &WorldGraph, plan: BattlePlan) {
    let center = graph.map_by_name("GOLDENROD_POKECENTER_1F").unwrap().key;
    let gym = graph.map_by_name("GOLDENROD_GYM").unwrap().key;
    let route = graph.map_by_name("ROUTE_34").unwrap().key;
    let avoid: Vec<_> = (8..=12).map(|x| (route, (x, 7))).collect();
    graph
        .follow_route(driver, center, &Capabilities::none(), &avoid, 16)
        .unwrap();
    heal_at_center(driver, center.to_walk_key());
    stock_goldenrod(driver, graph);

    let clear = |driver: &mut WorkerDriver<'_>| {
        pokebrute::goldenrod::clear_with_prompts(driver, "C1", plan, 80_000)
            .unwrap()
            .0
    };
    for pass in 0..2 {
        graph
            .follow_route(driver, gym, &Capabilities::none(), &[], 16)
            .unwrap();
        let mut ready = false;
        for _ in 0..8 {
            let obs = walk::walk(
                driver,
                gym.to_walk_key(),
                Goal::Tile(8, 4),
                &[(8, 6)],
                WALK_BUDGET,
            )
            .unwrap();
            if obs.scene == Scene::Overworld && map_is(&obs, "GOLDENROD_GYM") {
                ready = obs.location.is_some_and(|l| (l.x, l.y) == (8, 4));
                break;
            }
            clear(driver);
        }
        assert!(ready, "could not reach Whitney on the short route");
        if pass == 0 {
            graph
                .follow_route(driver, center, &Capabilities::none(), &[(gym, (8, 6))], 16)
                .unwrap();
            heal_at_center(driver, center.to_walk_key());
        }
    }
    // Fixed preparation delays precede every scored trial.
    driver.idle(19).unwrap();
    // Win, trigger the post-battle scene, then talk again for the badge.
    for talk in 0..2 {
        if talk == 1 {
            walk::walk(
                driver,
                gym.to_walk_key(),
                Goal::Tile(8, 5),
                &[],
                WALK_BUDGET,
            )
            .unwrap();
            clear(driver);
            walk::walk(
                driver,
                gym.to_walk_key(),
                Goal::Tile(8, 4),
                &[],
                WALK_BUDGET,
            )
            .unwrap();
        }
        walk::tap(driver, UP).unwrap();
        driver.run(&press(A, 4, 24)).unwrap();
        assert!(map_is(&clear(driver), "GOLDENROD_GYM"));
    }
    let obs = driver.run(&[Segment { keys: 0, frames: 2 }]).unwrap();
    assert!(obs.player.is_some_and(|p| p.badges & 4 != 0));
}

// Finish C4 without grinding or retrying a lost fight for extra experience.
// Use the existing tactical policy to spend the medicine bought in Goldenrod.
fn early_burned_tower(driver: &mut WorkerDriver<'_>, graph: &WorldGraph) {
    driver.idle(76).unwrap();
    let tower = graph.map_by_name("BURNED_TOWER_1F").unwrap();
    let center = graph.map_by_name("ECRUTEAK_POKECENTER_1F").unwrap().key;
    graph
        .follow_route(driver, center, &Capabilities::none(), &[], 24)
        .unwrap();
    heal_at_center(driver, center.to_walk_key());
    graph
        .follow_route(driver, tower.key, &Capabilities::none(), &[], 24)
        .unwrap();
    let avoid: Vec<_> = tower
        .warps
        .iter()
        .map(|w| (w.x, w.y))
        .filter(|t| *t != (10, 9))
        .collect();
    let clear = |driver: &mut WorkerDriver<'_>| {
        pokebrute::goldenrod::clear_with_prompts(driver, "C4", BattlePlan::TACTICAL, 80_000)
            .unwrap()
            .0
    };
    for _ in 0..12 {
        let obs = walk::walk(
            driver,
            tower.key.to_walk_key(),
            Goal::Tile(11, 9),
            &avoid,
            WALK_BUDGET,
        )
        .unwrap();
        if !map_is(&obs, "BURNED_TOWER_1F")
            || obs.scene == Scene::Overworld
            || !map_is(&clear(driver), "BURNED_TOWER_1F")
        {
            break;
        }
    }

    // The drop into B1F is one way. Trigger the cutscene and speak to
    // Eusine so the return path to the stairs is open.
    let basement = graph.map_by_name("BURNED_TOWER_B1F").unwrap();
    let mut caps = Capabilities::none();
    for warp in &basement.warps {
        if warp.warp_id != 6 {
            caps.blocked_warps.insert((basement.key, (warp.x, warp.y)));
        }
    }
    for y in [6, 11] {
        for _ in 0..8 {
            let obs = walk::walk(
                driver,
                basement.key.to_walk_key(),
                Goal::Tile(10, y),
                &[(7, 15), (17, 7)],
                WALK_BUDGET,
            )
            .unwrap();
            assert!(map_is(&obs, "BURNED_TOWER_B1F"));
            if obs.scene == Scene::Overworld {
                break;
            }
            clear(driver);
        }
        if y == 6 {
            let released = driver
                .run(&[Segment {
                    keys: 0,
                    frames: 16,
                }])
                .unwrap();
            assert_eq!(ecruteak::has_released_beasts(&released), Some(true));
        }
    }
    walk::tap(driver, DOWN).unwrap();
    driver.run(&press(A, 4, 24)).unwrap();
    clear(driver);
    graph
        .follow_route(
            driver,
            graph.map_by_name("ECRUTEAK_CITY").unwrap().key,
            &caps,
            &[],
            24,
        )
        .unwrap();
}

fn capture_before_morty(root: &Path, route: MortyRoute) -> (PathBuf, String, u8, u8, u8) {
    let blank = blank_cartridge(root);
    let rom = fs::read(crystal_rom()).unwrap();
    let graph = WorldGraph::from_crystal_rom(&rom).expect("parse Crystal 1.1 WorldGraph");
    let ecruteak_mart = MapKey {
        group: 4,
        map_id: 6,
    };
    let mut client = worker(&blank);
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    assert_eq!(driver.game, Game::Crystal);

    egg::reach_day_care(&mut driver, CrystalStarter::Cyndaquil).expect("reach Day Care");
    let mut ep2 = GoldenrodSettings::default();
    let mut ep3 = EcruteakSettings::default();
    if route == MortyRoute::Level28 {
        ep2.target_level = 21;
        ep3.target_level = 25;
        early_plain_badge(&mut driver, &graph, ep2.battle_plan);
    }
    let (_, c1_report) =
        reach_plain_badge(&mut driver, &graph, &ep2).expect("win Plain Badge (C1)");
    if route == MortyRoute::Level28 {
        driver.idle(76).unwrap();
    }
    fetch_squirtbottle(&mut driver, &graph, &ep2, c1_report).expect("get Squirtbottle (C2)");
    ecruteak::clear_sudowoodo(&mut driver, &graph, &ep3).expect("clear Sudowoodo (C3)");
    if route == MortyRoute::Level28 {
        early_burned_tower(&mut driver, &graph);
    } else {
        ecruteak::release_beasts(&mut driver, &graph, &ep3).expect("release beasts (C4)");
        ecruteak::fetch_hm03_surf(&mut driver, &graph, &ep3).expect("get HM03 Surf (C5)");
    }

    // Stock Super Potions, Awakenings (for Hypnosis), and Potions at ECRUTEAK_MART.
    let _ = graph
        .follow_route(&mut driver, ecruteak_mart, &Capabilities::none(), &[], 16)
        .expect("route to ECRUTEAK_MART");
    let _ = walk::walk(
        &mut driver,
        ecruteak_mart.to_walk_key(),
        Goal::Tile(3, 3),
        &[],
        WALK_BUDGET,
    )
    .expect("walk to Ecruteak Mart counter");
    let _ = walk::tap(&mut driver, LEFT).unwrap();
    let mut clerk = driver.run(&press(A, 4, 24)).unwrap();
    for _ in 0..20 {
        if clerk.menu.is_some() {
            break;
        }
        clerk = driver.run(&press(A, 4, 20)).unwrap();
    }
    assert!(
        clerk.menu.is_some(),
        "Ecruteak Mart clerk menu did not open"
    );
    let target = ShoppingTarget {
        money_floor: 0,
        orders: vec![
            ItemOrder {
                item: ITEM_SUPER_POTION,
                name: "SUPER POTION",
                target_count: 5,
                unit_price: PRICE_SUPER_POTION,
                pocket: PocketKind::Items,
            },
            ItemOrder {
                item: ITEM_AWAKENING,
                name: "AWAKENING",
                target_count: 5,
                unit_price: PRICE_AWAKENING,
                pocket: PocketKind::Items,
            },
            ItemOrder {
                item: ITEM_POTION,
                name: "POTION",
                target_count: 3,
                unit_price: PRICE_POTION,
                pocket: PocketKind::Items,
            },
        ],
    };
    let (after_shop, plan) =
        shop_at_mart(&mut driver, &clerk, &target, 120_000).expect("shop at Ecruteak Mart");
    let supers = after_shop
        .pockets
        .as_ref()
        .and_then(|p| p.item_count(ITEM_SUPER_POTION))
        .unwrap_or(0);
    let awakenings = after_shop
        .pockets
        .as_ref()
        .and_then(|p| p.item_count(ITEM_AWAKENING))
        .unwrap_or(0);
    let potions = after_shop
        .pockets
        .as_ref()
        .and_then(|p| p.item_count(ITEM_POTION))
        .unwrap_or(0);
    println!(
        "ecruteak_shop: spent={} supers={supers} awakenings={awakenings} potions={potions} money_after={}",
        plan.spent,
        after_shop.player.as_ref().map_or(0, |p| p.money)
    );

    let mut checkpoint =
        ecruteak::reach_morty_checkpoint(&mut driver, &graph, &ep3).expect("reach Morty");
    if route == MortyRoute::Level28 {
        // Walk back over the safe floor for a full heal after the gym trainers.
        let gym = graph.map_by_name("ECRUTEAK_GYM").unwrap().key;
        let pits = ecruteak::ecruteak_gym_pit_tiles(&graph).unwrap();
        walk::walk(
            &mut driver,
            gym.to_walk_key(),
            Goal::Tile(5, 15),
            &pits,
            WALK_BUDGET,
        )
        .unwrap();
        checkpoint = ecruteak::reach_morty_checkpoint(&mut driver, &graph, &ep3).unwrap();
        let lead = &checkpoint.0.party.as_ref().unwrap()[0];
        assert_eq!(lead.level, 28);
        assert_eq!(lead.hp, lead.max_hp);
        assert!(awakenings > 0 && supers > 0);
    }
    let (ready, cp, pit_count) = checkpoint;
    println!(
        "morty_checkpoint: frame={} pit_tiles_avoided={pit_count} loc={:?}",
        ready.frame, ready.location
    );
    (blank, cp, supers, awakenings, potions)
}

#[derive(Debug, Clone)]
struct MortyTrial {
    wait: u64,
    won: bool,
    errored: bool,
    hp_left: u16,
    frames: u64,
    potions_used: u32,
    super_potions_used: u32,
    cures_used: u32,
    gengar_smokescreen: u32,
    by_move_id: BTreeMap<u8, u32>,
    lead_level: Option<u8>,
    lead_note: Option<String>,
    gengar_note: Option<String>,
}

fn run_morty_paired_arena(
    scratch_name: &str,
    route: MortyRoute,
    copies: usize,
    policies: &[(&str, BattlePlan)],
) {
    let scratch = Scratch::new(scratch_name);
    let (session_dir, cp, supers, awakenings, potions) = capture_before_morty(&scratch.0, route);
    let workers = if route == MortyRoute::Level28 { 8 } else { 4 };
    let waits: Vec<u64> = (0..copies as u64).map(|i| i * WAIT_STRIDE).collect();
    println!(
        "=== Arena: Ecruteak Morty (Cyndaquil, supers={supers}, awakenings={awakenings}, potions={potions}) ({copies} fixed waits per policy, stride {WAIT_STRIDE}) ==="
    );
    let mut results: Vec<(&str, Vec<MortyTrial>)> = Vec::new();
    for &(name, plan) in policies {
        let next = AtomicUsize::new(0);
        let mut trials: Vec<MortyTrial> = thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    scope.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let idx = next.fetch_add(1, Ordering::Relaxed);
                            if idx >= copies {
                                return mine;
                            }
                            let wait = waits[idx];
                            let work = scratch.0.join(format!("{name}-{idx}"));
                            fs::create_dir(&work).unwrap();
                            let (branch, copy) = session::branch(&session_dir, &cp, &work).unwrap();
                            let mut client = worker(&branch);
                            let mut driver = WorkerDriver::start(&mut client).unwrap();
                            driver.restore(&copy).unwrap();
                            if wait > 0 {
                                driver.idle(wait).unwrap();
                            }
                            let _ = driver.run(&press(UP, 2, 6)).unwrap();
                            let mut obs = driver.run(&press(A, 4, 12)).unwrap();
                            let deadline = driver.frames() + 8_000;
                            while obs.scene != Scene::Battle {
                                assert!(
                                    driver.frames() < deadline,
                                    "Morty battle did not start (scene {:?}, loc {:?})",
                                    obs.scene,
                                    obs.location
                                );
                                obs = driver.run(&press(A, 4, 12)).unwrap();
                            }
                            let lead_level = obs
                                .party
                                .as_ref()
                                .and_then(|p| p.iter().find(|m| !m.egg).map(|m| m.level));
                            let start_frames = driver.frames();
                            let mut counter = MoveCounter::new(&mut driver);
                            let (won, errored) = match fight_with_plan(
                                &mut counter,
                                80_000,
                                Returns::NEVER,
                                plan,
                            ) {
                                Ok((_, outcome)) => (
                                    outcome == BattleOutcome::Won,
                                    !matches!(outcome, BattleOutcome::Won | BattleOutcome::Lost),
                                ),
                                Err(err) => {
                                    println!(
                                        "  morty err policy={name} wait={wait} frames={}: {err}",
                                        counter.frames() - start_frames
                                    );
                                    (false, true)
                                }
                            };
                            let frames = counter.frames() - start_frames;
                            let hp_left = counter
                                .run(&[Segment { keys: 0, frames: 1 }])
                                .ok()
                                .and_then(|o| o.party)
                                .and_then(|p| p.iter().find(|m| !m.egg).map(|m| m.hp))
                                .unwrap_or(0);
                            mine.push(MortyTrial {
                                wait,
                                won,
                                errored,
                                hp_left,
                                frames,
                                potions_used: counter.potions_used,
                                super_potions_used: counter.super_potions_used,
                                cures_used: counter.cures_used,
                                gengar_smokescreen: counter.gengar_smokescreen,
                                by_move_id: counter.by_move_id,
                                lead_level,
                                lead_note: counter.saw_lead,
                                gengar_note: counter.saw_gengar,
                            });
                            let _ = fs::remove_dir_all(&work);
                        }
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
        trials.sort_by_key(|t| t.wait);
        let wins = trials.iter().filter(|t| t.won).count();
        let errors = trials.iter().filter(|t| t.errored).count();
        let total_frames: u64 = trials.iter().map(|t| t.frames).sum();
        let potions_used: u32 = trials.iter().map(|t| t.potions_used).sum();
        let supers_used: u32 = trials.iter().map(|t| t.super_potions_used).sum();
        let cures_used: u32 = trials.iter().map(|t| t.cures_used).sum();
        let max_gengar_smoke = trials
            .iter()
            .map(|t| t.gengar_smokescreen)
            .max()
            .unwrap_or(0);
        let mut winning_hp: Vec<u16> = trials.iter().filter(|t| t.won).map(|t| t.hp_left).collect();
        winning_hp.sort_unstable();
        let hp_summary = if winning_hp.is_empty() {
            "none".to_owned()
        } else {
            format!(
                "{}/{}/{}",
                winning_hp[0],
                winning_hp[winning_hp.len() / 2],
                winning_hp[winning_hp.len() - 1]
            )
        };
        let mut total_moves: BTreeMap<u8, u32> = BTreeMap::new();
        for t in &trials {
            for (&id, &cnt) in &t.by_move_id {
                *total_moves.entry(id).or_default() += cnt;
            }
        }
        let lead_level = trials.iter().find_map(|t| t.lead_level);
        let lead = trials
            .iter()
            .find_map(|t| t.lead_note.as_deref())
            .unwrap_or("none");
        let gengar = trials
            .iter()
            .find_map(|t| t.gengar_note.as_deref())
            .unwrap_or("none");
        println!(
            "policy={name} lead_level={lead_level:?} wins={wins}/{copies} ({:.1}%) errors={errors} hp_min_med_max={hp_summary} avg_frames={} supers_used={supers_used} potions_used={potions_used} cures_used={cures_used} max_gengar_smoke={max_gengar_smoke} moves={total_moves:?}",
            wins as f64 * 100.0 / copies as f64,
            total_frames / copies as u64,
        );
        println!("  sample lead:   {lead}");
        println!("  sample gengar: {gengar}");
        assert_eq!(trials.len(), copies);
        if route == MortyRoute::Level28 {
            assert!(trials.iter().all(|t| t.lead_level == Some(28)));
            assert_eq!(errors, 0, "incomplete Morty fights for {name}");
        }
        assert!(
            max_gengar_smoke <= 2,
            "policy {name} exceeded max 2 Smokescreens on Gengar: {max_gengar_smoke}"
        );
        results.push((name, trials));
    }
    for i in 1..results.len() {
        let mut both_win = 0usize;
        let mut both_lose = 0usize;
        let mut base_only = 0usize;
        let mut other_only = 0usize;
        for (a, b) in results[0].1.iter().zip(results[i].1.iter()) {
            assert_eq!(a.wait, b.wait);
            match (a.won, b.won) {
                (true, true) => both_win += 1,
                (false, false) => both_lose += 1,
                (true, false) => base_only += 1,
                (false, true) => other_only += 1,
            }
        }
        let delta_pp = (other_only as f64 - base_only as f64) * 100.0 / copies as f64;
        println!(
            "  paired {} vs {}: both_win={both_win} other_only={other_only} base_only={base_only} both_lose={both_lose} delta_pp={delta_pp:+.1}",
            results[i].0, results[0].0
        );
    }
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM and built ABI-7 native bridge"]
fn ecruteak_morty_paired_arena() {
    let policies = [
        ("smokescreen_default", BattlePlan::DEFAULT),
        ("with_cures", BattlePlan::WITH_CURES),
        ("with_heals", BattlePlan::WITH_HEALS),
        ("tactical", BattlePlan::TACTICAL),
    ];
    run_morty_paired_arena("morty", MortyRoute::EpisodeThree, COPIES, &policies);
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM and built ABI-7 native bridge"]
fn ecruteak_morty_200_paired_arena() {
    let policies = [
        ("smokescreen_default", BattlePlan::DEFAULT),
        ("with_cures", BattlePlan::WITH_CURES),
        ("tactical", BattlePlan::TACTICAL),
    ];
    run_morty_paired_arena("morty200", MortyRoute::EpisodeThree, 200, &policies);
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM and built ABI-7 native bridge"]
fn ecruteak_morty_level28_paired_arena() {
    let policies = [
        ("smokescreen_default", BattlePlan::DEFAULT),
        ("search", BattlePlan::SEARCH),
    ];
    run_morty_paired_arena("morty28", MortyRoute::Level28, 200, &policies);
}
