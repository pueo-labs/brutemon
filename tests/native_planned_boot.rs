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

        let mut core =
            runtime::Runtime::open(&bridge, platform, &rom, &platform.blank_save(), false)
                .unwrap_or_else(|e| panic!("{id} failed to boot: {e}"));
        assert_eq!(
            core.title_byte(),
            rom[usize::from(platform.title_offset())],
            "{id}"
        );

        // Blank screens and a frozen logo cannot satisfy progression.
        let mut frames = BTreeSet::new();
        for _ in 0..20 {
            let pixels = core.run(&[0; 30], true).unwrap().expect("video frame");
            assert_eq!(pixels.len(), platform.frame_bytes(), "{id}");
            if pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[..3] != pixels[..3])
            {
                frames.insert(game::sha256(&pixels));
            }
        }
        assert!(
            frames.len() >= 3,
            "{id} insufficient visible boot progression"
        );
        eprintln!(
            "{id}: {} distinct nonuniform frames in 20 samples",
            frames.len()
        );
    }
}
