//! Opt-in native smoke test, outside session and adapter selection.
//! POKEBRUTE_PLANNED_ROMS uses the same <catalog-id>.rom files as tests/guide.rs.
//! POKEBRUTE_BACKEND must point to the trusted bridge built from this checkout.
//! All cartridge data, blank saves and sampled pixels stay in memory.
use pokebrute::game::{self, Game, Platform};
use serde::Serialize;
use std::{collections::BTreeSet, env, path::PathBuf};

#[path = "support/hoenn_progress.rs"]
mod hoenn_progress;
#[path = "support/johto_progress.rs"]
mod johto_progress;
#[path = "support/kanto_progress.rs"]
mod kanto_progress;

// Reuse the binary's exact identification and ABI checks. Do not add an
// unqualified game to the worker protocol to make a test possible.
#[path = "support/planned_records.rs"]
mod planned_records;
#[path = "../src/runtime.rs"]
pub mod runtime;
#[path = "../src/guide/targets.rs"]
mod targets;

// Equality covers every rendered frame, including blank screens, plus the final
// work RAM and cartridge bytes. Never print snapshots on a failed comparison.
#[derive(PartialEq)]
struct Sequence {
    frames: Vec<(String, bool)>,
    ram: Vec<u8>,
    cartridge: Vec<u8>,
}

fn advance(core: &mut runtime::Runtime) -> Sequence {
    let mut frames = Vec::new();
    for _ in 0..300 {
        let pixels = core.run(&[0], true).unwrap().expect("video frame");
        assert_eq!(pixels.len(), core.platform().frame_bytes());
        let nonuniform = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[..3] != pixels[..3]);
        frames.push((game::sha256(&pixels), nonuniform));
    }
    Sequence {
        frames,
        ram: core.read_memory().unwrap(),
        cartridge: core.save().unwrap(),
    }
}

struct Fixture {
    id: &'static str,
    platform: Platform,
    bridge: PathBuf,
    rom: Vec<u8>,
}

impl Fixture {
    fn try_open(&self, save: &[u8]) -> pokebrute::Result<runtime::Runtime> {
        runtime::Runtime::open(&self.bridge, self.platform, &self.rom, save, false)
    }

    fn open(&self, save: &[u8]) -> runtime::Runtime {
        let mut core = self
            .try_open(save)
            .unwrap_or_else(|e| panic!("{} failed to boot: {e}", self.id));
        assert_eq!(
            core.title_byte(),
            self.rom[usize::from(self.platform.title_offset())],
            "{}",
            self.id
        );
        core
    }
}

type Build = (&'static str, Platform);

const JOHTO: [Build; 2] = [
    ("gold-en", Platform::GameBoy),
    ("silver-en", Platform::GameBoy),
];
const FIRERED: Build = ("firered-en-1.1", Platform::GameBoyAdvance);
const LEAFGREEN: Build = ("leafgreen-en-1.1", Platform::GameBoyAdvance);
const HOENN: [Build; 2] = [
    ("ruby-en-1.2", Platform::GameBoyAdvance),
    ("sapphire-en-1.2", Platform::GameBoyAdvance),
];

fn each_rom(check: impl Fn(&Fixture)) {
    fixtures(
        JOHTO.into_iter().chain([FIRERED, LEAFGREEN]).chain(HOENN),
        check,
    );
}

fn fixtures(builds: impl IntoIterator<Item = Build>, check: impl Fn(&Fixture)) {
    // Run the private suites serially even under a parallel test runner.
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap();
    let root = PathBuf::from(env::var_os("POKEBRUTE_PLANNED_ROMS").expect("private ROM folder"));
    let bridge = PathBuf::from(env::var_os("POKEBRUTE_BACKEND").expect("native bridge"));

    for (id, platform) in builds {
        let path = root.join(format!("{id}.rom"));
        let rom = game::read_bounded(&path, game::MAX_ROM_SIZE, id).unwrap();
        let expected = targets::by_id(id).expect("planned build");
        assert_eq!(
            targets::by_rom(&rom).map(|t| t.id),
            Some(expected.id),
            "{id}"
        );
        assert!(
            Game::identify(&rom).is_err(),
            "{id} now needs adapter tests"
        );

        check(&Fixture {
            id,
            platform,
            rom,
            bridge: bridge.clone(),
        });
    }
}

#[test]
#[ignore = "Requires six exact POKEBRUTE_PLANNED_ROMS and a trusted POKEBRUTE_BACKEND"]
fn blank_boot_advances_without_input() {
    each_rom(|fixture| {
        let id = fixture.id;
        let boot = || fixture.open(&fixture.platform.blank_save());
        let mut core = boot();
        let first = advance(&mut core);
        let checkpoint = core.save_state().unwrap();
        let second = advance(&mut core);
        drop(core);

        // Blank screens and a frozen logo cannot satisfy progression.
        let distinct = first
            .frames
            .iter()
            .chain(&second.frames)
            .skip(29)
            .step_by(30)
            .filter_map(|(digest, visible)| visible.then_some(digest))
            .collect::<BTreeSet<_>>()
            .len();
        assert!(distinct >= 3, "{id} insufficient visible boot progression");

        let mut cold = boot();
        assert!(
            advance(&mut cold) == first,
            "{id} cold restart diverged before frame 300"
        );
        assert!(
            advance(&mut cold) == second,
            "{id} cold restart diverged after frame 300"
        );

        // Rewind the independent core with the first core's frame 300 pair.
        cold.load_state(&checkpoint, &first.cartridge)
            .unwrap_or_else(|e| panic!("{id} checkpoint restore failed: {e}"));
        assert!(
            cold.read_memory().unwrap() == first.ram,
            "{id} restored RAM differs"
        );
        assert!(
            cold.save().unwrap() == first.cartridge,
            "{id} restored cartridge differs"
        );
        assert!(
            advance(&mut cold) == second,
            "{id} checkpoint replay diverged"
        );
        eprintln!(
            "{id}: {distinct} distinct nonuniform frames in 20 samples, 600 cold restart frames and 300 checkpoint replay frames matched"
        );
    });
}

const A: u16 = 1;
const B: u16 = 2;
const START: u16 = 8;
const RIGHT: u16 = 16;
const LEFT: u16 = 32;
const UP: u16 = 64;
const DOWN: u16 = 128;

fn walk(core: &mut runtime::Runtime, key: u16, held: usize, rest: usize) {
    let mut schedule = vec![0; held + rest];
    schedule[..held].fill(key);
    core.run(&schedule, false).unwrap();
}

fn presses(core: &mut runtime::Runtime, key: u16, count: usize, period: usize) -> Vec<u8> {
    let mut schedule = vec![0; count * period];
    for interval in schedule.chunks_exact_mut(period) {
        interval[..4].fill(key);
    }
    core.run(&schedule, true).unwrap().expect("rendered frame")
}

// The bedroom or moving truck, the cursor on SAVE and the confirmation
// prompt are checked in sequence. No reference images leave the process.
#[derive(PartialEq)]
struct SaveScreens {
    room: Vec<u8>,
    menu: Vec<u8>,
    prompt: Vec<u8>,
}

fn save_screens(core: &mut runtime::Runtime, cancel: usize) -> SaveScreens {
    let room = presses(core, B, cancel, 20);
    select_save(core, room)
}

fn select_save(core: &mut runtime::Runtime, room: Vec<u8>) -> SaveScreens {
    presses(core, START, 1, 60);
    let menu = presses(core, DOWN, 2, 20);
    let prompt = presses(core, A, 1, 120);
    SaveScreens { room, menu, prompt }
}

fn confirm(core: &mut runtime::Runtime) -> Vec<u8> {
    presses(core, A, 24, 20);
    core.run(&[0; 240], false).unwrap();
    core.save().unwrap()
}

fn continue_to_room(core: &mut runtime::Runtime) -> Vec<u8> {
    core.run(&[0; 300], false).unwrap();
    presses(core, A, 40, 20);
    presses(core, B, 12, 20)
}

fn resume(fixture: &Fixture, cartridge: &[u8]) -> SaveScreens {
    let mut core = fixture.open(cartridge);
    let room = continue_to_room(&mut core);
    select_save(&mut core, room)
}

// Sample the game's own overwrite in progress. The sampled export goes into
// a fresh core, never back into the writer. This checks one cut per build,
// not every possible interruption or any physical cartridge.
fn overwrite(fixture: &Fixture, first: &[u8], initial: &SaveScreens) {
    let id = fixture.id;
    let mut core = fixture.open(first);
    assert!(
        continue_to_room(&mut core) == initial.room,
        "{id} unexpected start"
    );
    let moved = presses(&mut core, LEFT, 2, 40);
    assert!(moved != initial.room, "{id} no visible movement");
    let second = select_save(&mut core, moved);
    let before = core.save().unwrap();
    presses(&mut core, A, 16, 20);
    // Frame 1964 on GB or 2000 on GBA, during the saving message.
    match fixture.platform {
        Platform::GameBoy => presses(&mut core, A, 1, 4),
        Platform::GameBoyAdvance => presses(&mut core, A, 2, 20),
    };
    let interrupted = core.save().unwrap();
    assert!(
        interrupted != before && interrupted != first,
        "{id} no intermediate write"
    );
    if fixture.platform == Platform::GameBoy {
        // Finish the 20-frame press interval split by the SRAM sample.
        core.run(&[0; 16], false).unwrap();
    }
    let complete = confirm(&mut core);
    drop(core);
    assert!(
        complete != first && complete != interrupted,
        "{id} no second save"
    );

    // Elapsed minutes can change on the second save prompt. Compare the
    // location and selected menu, which remain fixed on these builds.
    let mut recovery = fixture.open(&interrupted);
    let room = continue_to_room(&mut recovery);
    match fixture.platform {
        Platform::GameBoy => planned_records::johto::cold(
            id,
            first,
            &interrupted,
            &recovery.save().unwrap(),
            &complete,
        ),
        Platform::GameBoyAdvance => {
            planned_records::advance::cold(id, first, &interrupted, &complete)
        }
    }
    let prior = select_save(&mut recovery, room);
    drop(recovery);
    assert!(
        prior.room == initial.room && prior.menu == initial.menu,
        "{id} interrupted overwrite did not recover prior position"
    );
    let latest = resume(fixture, &complete);
    assert!(
        latest.room == second.room && latest.menu == second.menu,
        "{id} completed overwrite did not resume at new position"
    );
    assert!(
        fixture.try_open(&complete[..complete.len() - 1]).is_err(),
        "{id} accepted truncated cartridge"
    );
}

#[test]
#[ignore = "Requires six exact POKEBRUTE_PLANNED_ROMS and a trusted POKEBRUTE_BACKEND"]
fn buttons_replay_the_intro_and_cold_resume_a_new_game_save() {
    each_rom(|fixture| {
        let id = fixture.id;
        let blank = fixture.platform.blank_save();
        let mut original = fixture.open(&blank);
        original.run(&[0; 300], false).unwrap();
        let intro = presses(&mut original, A, 80, 20);
        let state = original.save_state().unwrap();
        let cartridge = original.save().unwrap();

        // Frame 1900 is in the professor's introduction. Advance through
        // repeated A presses at name entry, close incidental text, then use START.
        presses(&mut original, A, 180, 20);
        let reference = save_screens(&mut original, 15);
        assert!(
            reference.room != reference.menu && reference.menu != reference.prompt,
            "{id} inactive menu"
        );
        let before = original.save().unwrap();
        let saved = confirm(&mut original);
        assert!(
            saved != before,
            "{id} cartridge did not change on confirmation"
        );
        if fixture.platform == Platform::GameBoy {
            // Without rebooting, the menu cursor still points at Save.
            // Keep this clock control separate from the cold restart.
            original.run(&[0; 600], false).unwrap();
            presses(&mut original, LEFT, 2, 40);
            presses(&mut original, START, 1, 60);
            presses(&mut original, A, 1, 120);
            presses(&mut original, A, 18, 20);
            planned_records::johto::same_core(&saved, &confirm(&mut original));
        }
        drop(original);

        let mut replay = fixture.open(&blank);
        let idle = replay.run(&[0; 1900], true).unwrap().unwrap();
        assert!(intro != idle, "{id} no visible response to A");
        replay.load_state(&state, &cartridge).unwrap();
        presses(&mut replay, A, 180, 20);
        assert!(
            save_screens(&mut replay, 15) == reference,
            "{id} introduction replay diverged"
        );
        assert!(
            confirm(&mut replay) == saved,
            "{id} replay cartridge differs"
        );
        drop(replay);

        // No emulator state is supplied here. The same early Continue
        // sequence must fail to reproduce these screens before saving.
        assert!(
            resume(fixture, &before) != reference,
            "{id} unsaved control matched"
        );
        assert!(
            resume(fixture, &saved) == reference,
            "{id} cartridge-only resume failed"
        );
        overwrite(fixture, &saved, &reference);
        eprintln!(
            "{id}: introduction replay, two cold resumes, interrupted overwrite and truncated length checks passed"
        );
    });
}
