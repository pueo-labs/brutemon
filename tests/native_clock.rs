//! Private ABI checks on a trusted bridge and an English Crystal 1.1 ROM.
//! The Unix probe uses disposable revisions only, outside application sessions.
#[cfg(unix)]
use pokebrute::game::{self, Game};
#[cfg(unix)]
use serde::Serialize;
#[cfg(unix)]
#[path = "../src/guide/targets.rs"]
mod targets;

pub mod runtime {
    // Exercise rejection of corrupted metadata without a public constructor.
    include!("../src/runtime.rs");

    // mGBA's default logger belongs to the process, even for independent
    // handles. Hold this lock across creation, execution and destruction.
    static NATIVE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[cfg(unix)]
    mod clock_session {
        include!("support/clock_session.rs");
    }

    mod clock_tests {
        use super::*;

        #[test]
        #[ignore = "Requires the trusted clock-enabled bridge and private English Crystal 1.1 ROM"]
        fn cold_origin_and_checkpoint_replay_are_bound_to_the_core() -> Result<()> {
            let _exclusive = NATIVE.lock().unwrap();
            let bridge =
                std::env::var_os("POKEBRUTE_BACKEND").ok_or("Missing POKEBRUTE_BACKEND")?;
            let rom = pokebrute::game::read_bounded(
                Path::new(&std::env::var_os("POKEBRUTE_CRYSTAL_ROM").ok_or("Missing Crystal ROM")?),
                pokebrute::game::MAX_ROM_SIZE,
                "ROM",
            )?;
            assert_eq!(
                pokebrute::game::Game::identify(&rom)?,
                pokebrute::game::Game::Crystal
            );
            let platform = Platform::GameBoy;
            let blank = platform.blank_save();
            let open = |record: Option<&ClockRecord>| {
                Runtime::open_with_clock(
                    Path::new(&bridge),
                    platform,
                    &rom,
                    record.map_or(blank.as_slice(), ClockRecord::sram),
                    true,
                    true,
                    record,
                )
            };
            let mut legacy = Runtime::open(Path::new(&bridge), platform, &rom, &blank, true)?;
            let mut clock = open(None)?;
            assert_ne!(legacy.engine(), clock.engine());
            legacy.run(&[0; 120], false)?;
            clock.run(&[0; 120], false)?;
            let (initial, record) = clock.capture_state()?;
            assert!(legacy.save_state()? == initial);
            let record = record.unwrap();
            assert!(record.save == legacy.save()?);
            assert!(clock.save_state().is_err());
            assert!(clock.load_state(&initial, record.sram()).is_err());
            assert!(
                legacy
                    .load_with_clock(&initial, record.sram(), Some(&record))
                    .is_err()
            );
            let mut resumed = open(Some(&record))?;
            resumed.run(&[0; 120], false)?;
            let (state, binding) = resumed.capture_state()?;
            let mut binding = binding.unwrap();
            assert_eq!(binding.total, 240);
            resumed.run(&[0; 60], false)?;
            let expected = resumed.capture_state()?;
            let mut replay = open(None)?;
            let before = replay.capture_state()?;
            let mut different = binding.save.clone();
            different[0] ^= 1;
            assert!(
                replay
                    .load_with_clock(&state, &different, Some(&binding))
                    .is_err()
            );
            assert!(
                replay
                    .load_with_clock(&initial, binding.sram(), Some(&binding))
                    .is_err()
            );
            for i in [0, 4, 8, 12, 20, 24] {
                binding.meta[i] ^= 0x80;
                assert!(
                    replay
                        .load_with_clock(&state, binding.sram(), Some(&binding))
                        .is_err()
                );
                if matches!(i, 0 | 4 | 20 | 24) {
                    assert!(open(Some(&binding)).is_err());
                }
                binding.meta[i] ^= 0x80;
            }
            let after = replay.capture_state()?;
            let prior = before.1.unwrap();
            let unchanged = after.1.unwrap();
            assert!(
                before.0 == after.0 && prior.meta == unchanged.meta && prior.save == unchanged.save
            );
            // No stale origin at the frame ceiling and no partial batch.
            let mut limit = replay.capture_state()?.1.unwrap();
            limit.total = u32::MAX - 1;
            limit.meta[4..8].copy_from_slice(&limit.total.to_le_bytes());
            let mut end = open(Some(&limit))?;
            assert!(end.run(&[0, 0], false).is_err());
            assert_eq!(end.capture_state()?.1.unwrap().total, u32::MAX - 1);
            end.run(&[0], false)?;
            assert!(end.run(&[0], false).is_err());
            assert_eq!(end.capture_state()?.1.unwrap().total, u32::MAX);
            replay.load_with_clock(&state, binding.sram(), Some(&binding))?;
            replay.run(&[0; 60], false)?;
            let actual = replay.capture_state()?;
            assert!(expected.0 == actual.0);
            let expected = expected.1.unwrap();
            let actual = actual.1.unwrap();
            assert!(expected.meta == actual.meta && expected.save == actual.save);
            Ok(())
        }
    }
}
