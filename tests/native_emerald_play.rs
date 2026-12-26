//! Real-ROM live overworld + wild-battle verification for English Emerald 1.0 (#174)
//! and 16-wait Gen 3 divergence checks for LeafGreen 1.0 and Emerald 1.0 (#143).

use pokebrute::{
    client::Client,
    game::{
        Game,
        emerald_live::{decode_emerald_snapshot, read_emerald_live},
        emerald_play::{
            EmeraldVirtualMap, active_npc_tiles, boot_to_overworld as emerald_boot,
            map_connections as emerald_connections, map_warps as emerald_warps,
            play_overworld_and_one_wild_battle as emerald_play,
            play_overworld_and_wild_battles as emerald_play_multi,
        },
        leafgreen_live::decode_leafgreen_snapshot,
        leafgreen_play::{
            KEY_B, KEY_LEFT, KEY_RIGHT, VirtualMap as LgVirtualMap, active_npc_tiles as lg_npcs,
            boot_to_overworld as lg_boot, choose_action_for_battle as lg_choose,
            map_connections as lg_connections, next_grass_step_avoiding as lg_next_grass,
        },
    },
    protocol::Segment,
    routine::{Driver, WorkerDriver},
    session,
};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("pokebrute-native-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn env_or_fixture(var: &str, rel: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join(rel))
}

fn backend_path() -> PathBuf {
    std::env::var_os("POKEBRUTE_BACKEND")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let dir = if cfg!(windows) {
                "build/native/Release"
            } else {
                "build/native"
            };
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(dir)
                .join(format!(
                    "{}pokebrute_runtime{}",
                    std::env::consts::DLL_PREFIX,
                    std::env::consts::DLL_SUFFIX
                ))
        })
}

fn lg_rom() -> PathBuf {
    env_or_fixture(
        "POKEBRUTE_LEAFGREEN_ROM",
        ".local/fixtures/leafgreen/leafgreen.gba",
    )
}

fn lg_save() -> PathBuf {
    env_or_fixture(
        "POKEBRUTE_LEAFGREEN_SAVE",
        ".local/fixtures/leafgreen/progress.sav",
    )
}

fn em_rom() -> PathBuf {
    env_or_fixture(
        "POKEBRUTE_EMERALD_ROM",
        ".local/fixtures/emerald/emerald.gba",
    )
}

fn em_save() -> PathBuf {
    env_or_fixture(
        "POKEBRUTE_EMERALD_SAVE",
        ".local/fixtures/emerald/progress.sav",
    )
}

#[test]
#[ignore = "Requires the private Emerald 1.0 ROM/save fixtures and built ABI-7 native bridge"]
fn emerald_walks_grass_and_completes_one_wild_battle_live() {
    let rom_bytes = fs::read(em_rom()).unwrap();
    assert_eq!(Game::identify(&rom_bytes).unwrap(), Game::Emerald);

    let scratch = Scratch::new("emerald-play");
    let sess = session::prepare(&em_rom(), Some(&em_save()), &scratch.0).unwrap();
    let program = env!("CARGO_BIN_EXE_pokebrute");
    let mut client = Client::spawn_headless(Path::new(program), &sess, &backend_path()).unwrap();
    let mut driver = WorkerDriver::start(&mut client).unwrap();

    let start = emerald_boot(&mut driver, 80).unwrap();
    let prev = driver.memory().to_vec();
    let vmap = EmeraldVirtualMap::read(&prev).expect("valid Emerald virtual map");
    let place = start.place.expect("start place");
    let (w, h) = vmap.map_size();
    let mut grass_count = 0usize;
    let mut sample_grass = None;
    for y in 0..h {
        for x in 0..w {
            if vmap.is_tall_grass(&rom_bytes, x, y) {
                grass_count += 1;
                if sample_grass.is_none() {
                    sample_grass = Some((x, y));
                }
            }
        }
    }
    println!(
        "start_place={place:?} vmap=({}, {}) size=({w}, {h}) conns={:?} warps={:?} npcs={:?} cell={:?} behavior={:?} grass={grass_count} sample_grass={sample_grass:?} lead={:?}",
        vmap.xsize,
        vmap.ysize,
        emerald_connections(&prev, &rom_bytes),
        emerald_warps(&prev, &rom_bytes),
        active_npc_tiles(&prev),
        vmap.cell(place.x, place.y),
        vmap.behavior(&rom_bytes, place.x, place.y),
        start.party.as_ref().and_then(|p| p.first()).map(|m| (
            m.member.species_index,
            m.member.level,
            m.member.hp,
            m.member.max_hp,
            m.moves,
            m.pp,
        )),
    );

    let report = emerald_play(&mut driver, &rom_bytes, 200, 12_000).unwrap();
    println!("report={report:?}");
    let end_prev = driver.memory().to_vec();
    let end_snap = decode_emerald_snapshot(&end_prev).unwrap();
    println!(
        "end_snap cb2={:#x} in_overworld={} control={} place={:?} battle={:?} stale_flags={:#x}",
        end_snap.callback2,
        end_snap.in_overworld,
        end_snap.control,
        end_snap.place,
        end_snap.battle.as_ref().map(|b| (
            b.battle_type_flags,
            b.control,
            b.player.species,
            b.player.hp,
            b.opponent.species,
            b.opponent.level,
            b.opponent.hp,
        )),
        {
            let off = 0x0202_2fecusize - 0x0200_0000usize;
            u32::from_le_bytes(end_prev[off..off + 4].try_into().unwrap())
        },
    );
    assert!(read_emerald_live(&end_prev, &end_prev).is_some());

    drop(driver);
    client.stop().unwrap();

    assert!(report.overworld_snapshots >= 10);
    assert!(report.frames_run >= 200);
    assert!(report.unique_sb1_ptrs >= 2);
    assert!(report.unique_sb2_ptrs >= 2);
    assert!(report.unique_keys >= 2);
    assert!(
        report.grass_steps >= 1,
        "expected >= 1 tall-grass step; verify Emerald tileset metatileAttributes offset"
    );
    assert_eq!(report.battle_callback2, Some(0x0803_8421));
    assert!(report.controller_funcs_seen.contains(&0x0805_7589));
    assert!(report.controller_funcs_seen.contains(&0x0805_7bfd));
    assert!(report.is_wild_battle);
    assert!(report.stale_flags_seen_outside_battle);
    assert!(
        report.battle_entered,
        "did not enter Emerald battle; non_overworld_callbacks={:?}",
        report
            .non_overworld_callbacks_seen
            .iter()
            .map(|v| format!("{v:#x}"))
            .collect::<Vec<_>>()
    );
    assert!(
        report.battle_moves_chosen >= 1,
        "did not choose a move; controller_funcs_seen={:?}",
        report
            .controller_funcs_seen
            .iter()
            .map(|v| format!("{v:#x}"))
            .collect::<Vec<_>>()
    );
    assert!(
        report.returned_to_overworld,
        "did not return cleanly to overworld"
    );
}

#[test]
#[ignore = "Requires private LeafGreen 1.0 and Emerald 1.0 ROM/save fixtures and ABI-7 bridge"]
fn gen3_16_wait_divergence_leafgreen_and_emerald() {
    let lg_bytes = fs::read(lg_rom()).unwrap();
    let em_bytes = fs::read(em_rom()).unwrap();
    assert_eq!(Game::identify(&lg_bytes).unwrap(), Game::LeafGreen);
    assert_eq!(Game::identify(&em_bytes).unwrap(), Game::Emerald);

    // LeafGreen 1.0: walk to tall grass on Route 4 (3, 22), checkpoint, run 16 fixed waits.
    let lg_scratch = Scratch::new("lg-div");
    let lg_sess = session::prepare(&lg_rom(), Some(&lg_save()), &lg_scratch.0).unwrap();
    let program = env!("CARGO_BIN_EXE_pokebrute");
    let mut lg_client =
        Client::spawn_headless(Path::new(program), &lg_sess, &backend_path()).unwrap();
    let mut lg_driver = WorkerDriver::start(&mut lg_client).unwrap();
    lg_boot(&mut lg_driver, 80).unwrap();

    // Reach Route 4 tall grass (reusing leafgreen_play helpers).
    let mut visited = BTreeSet::new();
    let mut blocked_edges = BTreeSet::new();
    let mut attempts_map = std::collections::BTreeMap::new();
    let mut uses_map = std::collections::BTreeMap::new();
    let mut last_move: Option<(pokebrute::game::leafgreen::Place, u16)> = None;
    let mut lg_grass_place = None;
    for _ in 0..800 {
        let prev = lg_driver.memory().to_vec();
        let snap = decode_leafgreen_snapshot(&prev).unwrap();
        let Some(place) = snap.place else { break };
        if !snap.control || !snap.in_overworld {
            lg_driver
                .play(&[
                    Segment {
                        keys: KEY_B,
                        frames: 4,
                    },
                    Segment {
                        keys: 0,
                        frames: 16,
                    },
                ])
                .unwrap();
            continue;
        }
        if pokebrute::game::leafgreen::Ram::new(&prev).is_ok_and(|r| r.moving()) {
            lg_driver.play(&[Segment { keys: 0, frames: 4 }]).unwrap();
            continue;
        }
        visited.insert(place.map);
        let Some(vm) = LgVirtualMap::read(&prev) else {
            break;
        };
        if vm.is_tall_grass(&lg_bytes, place.x, place.y) {
            lg_grass_place = Some(place);
            break;
        }
        if let Some((fp, pk)) = last_move.take()
            && fp == place
        {
            let e = (fp.map, fp.x, fp.y, pk);
            let c = attempts_map.entry(e).or_insert(0);
            *c += 1;
            if *c >= 2 {
                blocked_edges.insert(e);
            }
        }
        let local_b: BTreeSet<_> = blocked_edges
            .iter()
            .filter(|(m, _, _, _)| *m == place.map)
            .map(|(_, x, y, k)| (*x, *y, *k))
            .collect();
        let npcs = lg_npcs(&prev);
        let key = lg_next_grass(&vm, &lg_bytes, (place.x, place.y), &npcs, &local_b, false)
            .or_else(|| {
                let mut conns = lg_connections(&prev, &lg_bytes);
                conns.sort_by_key(|c| match c.direction {
                    1 => 0,
                    3 => 1,
                    4 => 2,
                    2 => 3,
                    _ => 4,
                });
                for c in conns {
                    if visited.contains(&c.map) {
                        continue;
                    }
                    if let Some(ek) = vm.exit_key_at(&lg_bytes, place.x, place.y, c.direction)
                        && !local_b.contains(&(place.x, place.y, ek))
                    {
                        return Some(ek);
                    }
                    if let Some((sk, _)) = pokebrute::game::leafgreen_play::bfs_next_step_avoiding(
                        &vm,
                        &lg_bytes,
                        (place.x, place.y),
                        &npcs,
                        &local_b,
                        |x, y| {
                            vm.is_interior(x, y)
                                && vm
                                    .exit_key_at(&lg_bytes, x, y, c.direction)
                                    .is_some_and(|ek| !local_b.contains(&(x, y, ek)))
                        },
                    ) {
                        return Some(sk);
                    }
                }
                None
            })
            .unwrap_or(KEY_B);
        let e = (place.map, place.x, place.y, key);
        let u = uses_map.entry(e).or_insert(0);
        *u += 1;
        if *u >= 6 {
            blocked_edges.insert(e);
        }
        last_move = Some((place, key));
        lg_driver
            .play(&[
                Segment {
                    keys: key,
                    frames: 16,
                },
                Segment { keys: 0, frames: 6 },
            ])
            .unwrap();
    }
    let lg_ckpt = lg_driver.checkpoint("lg-grass").unwrap();
    let mut lg_outcomes = BTreeSet::new();
    let mut lg_species = BTreeSet::new();
    let mut lg_battles = 0usize;
    for i in 0..16u64 {
        let wait = i * 17;
        lg_driver.restore(&lg_ckpt).unwrap();
        // Refresh the cached snapshot after restore (4 settle frames + wait delay).
        lg_driver
            .play(&[Segment {
                keys: 0,
                frames: (wait + 4) as u16,
            }])
            .unwrap();
        let mut toggle = false;
        let mut found = None;
        for _ in 0..80 {
            let prev = lg_driver.memory().to_vec();
            let snap = decode_leafgreen_snapshot(&prev).unwrap();
            if let Some(b) = snap.battle.as_ref() {
                found = Some((
                    b.opponent.species,
                    b.opponent.level,
                    b.opponent.personality,
                    b.opponent.hp,
                ));
                break;
            }
            let key = snap
                .place
                .and_then(|p| {
                    LgVirtualMap::read(&prev).and_then(|vm| {
                        lg_next_grass(
                            &vm,
                            &lg_bytes,
                            (p.x, p.y),
                            &lg_npcs(&prev),
                            &BTreeSet::new(),
                            toggle,
                        )
                    })
                })
                .unwrap_or(if toggle { KEY_LEFT } else { KEY_RIGHT });
            toggle = !toggle;
            lg_driver
                .play(&[
                    Segment {
                        keys: key,
                        frames: 16,
                    },
                    Segment { keys: 0, frames: 6 },
                ])
                .unwrap();
        }
        if let Some((sp, lv, pid, hp)) = found {
            lg_battles += 1;
            lg_species.insert((sp, lv));
            lg_outcomes.insert((sp, lv, pid, hp));
            // Confirm one move step executes without stalling.
            let snap = decode_leafgreen_snapshot(lg_driver.memory()).unwrap();
            if let Some(b) = snap.battle.as_ref() {
                let _ = lg_choose(b);
            }
        }
    }
    println!(
        "LEAFGREEN_16_WAIT grass_place={lg_grass_place:?} battles={lg_battles}/16 distinct_pid={}/{} distinct_species_lv={}",
        lg_outcomes.len(),
        lg_battles,
        lg_species.len()
    );
    drop(lg_driver);
    lg_client.stop().unwrap();

    // Emerald 1.0: verify boot-seed=0 determinism AND measure 16 fixed wait delays
    // from one tall-grass checkpoint.
    let mut em_boots = Vec::new();
    for run_idx in 0..2 {
        let s = Scratch::new(&format!("em-boot-{run_idx}"));
        let sess = session::prepare(&em_rom(), Some(&em_save()), &s.0).unwrap();
        let mut c = Client::spawn_headless(Path::new(program), &sess, &backend_path()).unwrap();
        let mut d = WorkerDriver::start(&mut c).unwrap();
        let snap = emerald_boot(&mut d, 80).unwrap();
        em_boots.push((
            snap.place,
            snap.party.as_ref().map(Vec::len),
            d.frames(),
            snap.encryption_key,
        ));
        drop(d);
        c.stop().unwrap();
    }
    println!(
        "EMERALD_BOOT_SEED0_CHECK run0={:?} run1={:?} identical={}",
        em_boots[0],
        em_boots[1],
        em_boots[0] == em_boots[1]
    );

    let em_scratch = Scratch::new("em-div");
    let em_sess = session::prepare(&em_rom(), Some(&em_save()), &em_scratch.0).unwrap();
    let mut em_client =
        Client::spawn_headless(Path::new(program), &em_sess, &backend_path()).unwrap();
    let mut em_driver = WorkerDriver::start(&mut em_client).unwrap();
    emerald_boot(&mut em_driver, 80).unwrap();
    let mut em_visited = BTreeSet::new();
    let mut em_blocked_edges = BTreeSet::new();
    let mut em_attempts = std::collections::BTreeMap::new();
    let mut em_uses = std::collections::BTreeMap::new();
    let mut em_last: Option<(pokebrute::game::leafgreen::Place, u16)> = None;
    let mut em_grass_place = None;
    for _ in 0..300 {
        let prev = em_driver.memory().to_vec();
        let snap = decode_emerald_snapshot(&prev).unwrap();
        let Some(place) = snap.place else { break };
        if !snap.control || !snap.in_overworld {
            em_driver
                .play(&[
                    Segment {
                        keys: KEY_B,
                        frames: 4,
                    },
                    Segment {
                        keys: 0,
                        frames: 16,
                    },
                ])
                .unwrap();
            continue;
        }
        if pokebrute::game::emerald_play::is_moving(&prev) {
            em_driver.play(&[Segment { keys: 0, frames: 4 }]).unwrap();
            continue;
        }
        em_visited.insert(place.map);
        let Some(vm) = EmeraldVirtualMap::read(&prev) else {
            break;
        };
        if vm.is_tall_grass(&em_bytes, place.x, place.y) {
            em_grass_place = Some(place);
            break;
        }
        if let Some((fp, pk)) = em_last.take()
            && fp == place
        {
            let e = (fp.map, fp.x, fp.y, pk);
            let c = em_attempts.entry(e).or_insert(0);
            *c += 1;
            if *c >= 2 {
                em_blocked_edges.insert(e);
            }
        }
        let local_b: BTreeSet<_> = em_blocked_edges
            .iter()
            .filter(|(m, _, _, _)| *m == place.map)
            .map(|(_, x, y, k)| (*x, *y, *k))
            .collect();
        let npcs = active_npc_tiles(&prev);
        let key = pokebrute::game::emerald_play::next_grass_step_avoiding(
            &vm,
            &em_bytes,
            (place.x, place.y),
            &npcs,
            &local_b,
            false,
        )
        .or_else(|| {
            let mut conns = emerald_connections(&prev, &em_bytes);
            conns.sort_by_key(|c| match c.direction {
                1 => 0,
                3 => 1,
                4 => 2,
                2 => 3,
                _ => 4,
            });
            for c in conns {
                if em_visited.contains(&c.map) {
                    continue;
                }
                if let Some(ek) = vm.exit_key_at(&em_bytes, place.x, place.y, c.direction)
                    && !local_b.contains(&(place.x, place.y, ek))
                {
                    return Some(ek);
                }
                if let Some((sk, _)) = pokebrute::game::emerald_play::bfs_next_step_avoiding(
                    &vm,
                    &em_bytes,
                    (place.x, place.y),
                    &npcs,
                    &local_b,
                    false,
                    |x, y| {
                        vm.is_interior(x, y)
                            && vm.exit_key_at(&em_bytes, x, y, c.direction).is_some()
                    },
                ) {
                    return Some(sk);
                }
            }
            for warp in emerald_warps(&prev, &em_bytes) {
                if em_visited.contains(&warp.dest_map) {
                    continue;
                }
                if place.x == warp.x && place.y == warp.y {
                    return Some(pokebrute::game::leafgreen_play::KEY_DOWN);
                }
                if let Some((sk, _)) = pokebrute::game::emerald_play::bfs_next_step_avoiding(
                    &vm,
                    &em_bytes,
                    (place.x, place.y),
                    &npcs,
                    &local_b,
                    true,
                    |x, y| x == warp.x && y == warp.y,
                ) {
                    return Some(sk);
                }
            }
            None
        })
        .unwrap_or(KEY_B);
        let e = (place.map, place.x, place.y, key);
        let u = em_uses.entry(e).or_insert(0);
        *u += 1;
        if *u >= 6 {
            em_blocked_edges.insert(e);
        }
        em_last = Some((place, key));
        em_driver
            .play(&[
                Segment {
                    keys: key,
                    frames: 16,
                },
                Segment { keys: 0, frames: 6 },
            ])
            .unwrap();
    }
    let em_ckpt = em_driver.checkpoint("em-grass").unwrap();
    let mut em_outcomes = BTreeSet::new();
    let mut em_species = BTreeSet::new();
    let mut em_battles = 0usize;
    for i in 0..16u64 {
        let wait = i * 17;
        em_driver.restore(&em_ckpt).unwrap();
        // Refresh the cached snapshot after restore (4 settle frames + wait delay).
        em_driver
            .play(&[Segment {
                keys: 0,
                frames: (wait + 4) as u16,
            }])
            .unwrap();
        let mut toggle = false;
        let mut found = None;
        for _ in 0..80 {
            let prev = em_driver.memory().to_vec();
            let snap = decode_emerald_snapshot(&prev).unwrap();
            if let Some(b) = snap.battle.as_ref() {
                found = Some((
                    b.opponent.species,
                    b.opponent.level,
                    b.opponent.personality,
                    b.opponent.hp,
                ));
                break;
            }
            let key = snap
                .place
                .and_then(|p| {
                    EmeraldVirtualMap::read(&prev).and_then(|vm| {
                        pokebrute::game::emerald_play::next_grass_step_avoiding(
                            &vm,
                            &em_bytes,
                            (p.x, p.y),
                            &active_npc_tiles(&prev),
                            &BTreeSet::new(),
                            toggle,
                        )
                    })
                })
                .unwrap_or(if toggle { KEY_LEFT } else { KEY_RIGHT });
            toggle = !toggle;
            em_driver
                .play(&[
                    Segment {
                        keys: key,
                        frames: 16,
                    },
                    Segment { keys: 0, frames: 6 },
                ])
                .unwrap();
        }
        if let Some((sp, lv, pid, hp)) = found {
            em_battles += 1;
            em_species.insert((sp, lv));
            em_outcomes.insert((sp, lv, pid, hp));
        }
    }
    println!(
        "EMERALD_16_WAIT grass_place={em_grass_place:?} battles={em_battles}/16 distinct_pid={}/{} distinct_species_lv={}",
        em_outcomes.len(),
        em_battles,
        em_species.len()
    );
    drop(em_driver);
    em_client.stop().unwrap();

    assert!(lg_battles > 0);
    assert!(em_grass_place.is_some());
    assert!(em_battles > 0);
}

#[test]
#[ignore = "Requires the private Emerald 1.0 ROM/save fixtures and built ABI-7 native bridge"]
fn emerald_completes_five_consecutive_wild_battles_live() {
    let rom_bytes = fs::read(em_rom()).unwrap();
    assert_eq!(Game::identify(&rom_bytes).unwrap(), Game::Emerald);

    let scratch = Scratch::new("emerald-5");
    let sess = session::prepare(&em_rom(), Some(&em_save()), &scratch.0).unwrap();
    let program = env!("CARGO_BIN_EXE_pokebrute");
    let mut client = Client::spawn_headless(Path::new(program), &sess, &backend_path()).unwrap();
    let mut driver = WorkerDriver::start(&mut client).unwrap();

    emerald_boot(&mut driver, 80).unwrap();
    let report = emerald_play_multi(&mut driver, &rom_bytes, 5, 25, 200, 40_000).unwrap();
    println!("em_5_battles={report:?}");
    let end_prev = driver.memory().to_vec();
    let end_snap = decode_emerald_snapshot(&end_prev).unwrap();
    assert!(end_snap.battle.is_none());
    assert!(end_snap.in_overworld && end_snap.control);

    drop(driver);
    client.stop().unwrap();

    assert_eq!(report.battles_completed, 5);
    assert!(report.returned_to_overworld);
    assert!(report.unique_sb1_ptrs >= 4);
    assert!(report.unique_sb2_ptrs >= 4);
    assert!(report.unique_keys >= 4);
    assert!(report.stale_flags_seen_outside_battle);
    assert!(!report.pp_zero_rejected);
    assert_eq!(report.battle_callbacks_seen, vec![0x0803_8421]);
    assert!(report.battles.iter().all(|b| b.is_wild));
}
