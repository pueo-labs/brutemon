//! Run each size in its own process to compare peak resident memory.
//! Synthetic starter history only. No emulator, ROM or timings of play.
#[path = "support/scratch.rs"]
mod scratch;

use pokebrute::{
    game::gen3::Starter,
    ledger::{self, Key, Ledger},
};
use std::{fs::OpenOptions, io::Write, time::Instant};

fn measure(attempts: usize) {
    let scratch = scratch::Scratch::new();
    let key = Key {
        schema_version: ledger::SCHEMA_VERSION,
        schedule_version: ledger::SCHEDULE_VERSION,
        rom_sha256: "synthetic".into(),
        engine: "test".into(),
        bridge_abi: 1,
        bridge_sha256: "bridge".into(),
        start_sha256: "save".into(),
        state_sha256: None,
        method: "starter".into(),
    };
    let path = Ledger::<Starter>::open(&scratch.0, &key)
        .unwrap()
        .path()
        .to_owned();
    const BATCH: usize = 2048;
    let block = "0000000100000002".repeat(BATCH - 1);
    let mut writer = OpenOptions::new().append(true).open(&path).unwrap();
    for from in (0..attempts).step_by(BATCH) {
        let end = if from + BATCH == attempts {
            "000000013fffffff"
        } else {
            "................"
        };
        writeln!(
            writer,
            r#"{{"from":{from},"species":4,"trainer":[1,2],"starters":"{block}{end}"}}"#
        )
        .unwrap();
    }
    let bytes = writer.metadata().unwrap().len();
    drop(writer);
    let start = Instant::now();
    let digest = ledger::snapshot(&scratch.0, &key).unwrap().unwrap();
    let snapshot = start.elapsed();
    let start = Instant::now();
    let loaded = Ledger::<Starter>::open(&scratch.0, &key).unwrap();
    let open = start.elapsed();
    assert_eq!(loaded.played().span(0, 1).start as usize, attempts);
    assert_eq!(loaded.best(None).unwrap().delay as usize, attempts - 1);
    println!("{attempts} attempts, {bytes} bytes, {digest}, snapshot {snapshot:?}, open {open:?}");
}

#[test]
#[ignore = "Synthetic ledger memory comparison"]
fn small_history() {
    measure(131_072);
}

#[test]
#[ignore = "Synthetic ledger memory comparison"]
fn medium_history() {
    measure(1_048_576);
}

#[test]
#[ignore = "Synthetic ledger memory comparison"]
fn large_history() {
    measure(4_194_304);
}
