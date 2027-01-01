//! Opt-in native smoke test, outside session and adapter selection.
//! POKEBRUTE_PLANNED_ROMS uses the same <catalog-id>.rom files as tests/guide.rs.
//! POKEBRUTE_BACKEND must point to the trusted bridge built from this checkout.
//! All cartridge data, blank saves and sampled pixels stay in memory.
use pokebrute::game::{self, Game, Platform};
use serde::Serialize;
use std::{collections::BTreeSet, env, path::PathBuf};

// Reuse the binary's exact identification and ABI checks. Do not add an
// unqualified game to the worker protocol to make a test possible.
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

#[test]
#[ignore = "Requires six exact POKEBRUTE_PLANNED_ROMS and a trusted POKEBRUTE_BACKEND"]
fn blank_boot_advances_without_input() {
    let root = PathBuf::from(env::var_os("POKEBRUTE_PLANNED_ROMS").expect("private ROM folder"));
    let bridge = PathBuf::from(env::var_os("POKEBRUTE_BACKEND").expect("native bridge"));

    for (id, platform) in [
        ("gold-en", Platform::GameBoy),
        ("silver-en", Platform::GameBoy),
        ("firered-en-1.1", Platform::GameBoyAdvance),
        ("leafgreen-en-1.1", Platform::GameBoyAdvance),
        ("ruby-en-1.2", Platform::GameBoyAdvance),
        ("sapphire-en-1.2", Platform::GameBoyAdvance),
    ] {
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

        let boot = || {
            let mut core =
                runtime::Runtime::open(&bridge, platform, &rom, &platform.blank_save(), false)
                    .unwrap_or_else(|e| panic!("{id} failed to boot: {e}"));
            assert_eq!(
                core.title_byte(),
                rom[usize::from(platform.title_offset())],
                "{id}"
            );
            core
        };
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
    }
}
