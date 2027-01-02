// Private process-boundary test only. Reuse the real runtime and durable
// write primitives. No changes to application sessions or game admission.
use super::*;
use crate::{Game, game, targets};
use pokebrute::{game::observe::Snapshot, session::durable};
use serde::{Deserialize, Serialize};
use std::{env, fs, os::unix::fs::DirBuilderExt, path::PathBuf, process::Command};

// The supervisor retains the expected receipt digest separately.
// A cold origin never contains a checkpoint or authorizes a warm restore.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    version: u32,
    parent: Option<String>,
    engine: String,
    rom: String,
    save: String,
    clock: [u8; 25],
    frames: u32,
}

impl Receipt {
    fn issue(record: &ClockRecord, parent: Option<String>) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(&Self {
            version: 1,
            parent,
            engine: record.engine.clone(),
            rom: record.rom.clone(),
            save: game::sha256(record.sram()),
            clock: record.meta,
            frames: record.total,
        })?)
    }

    fn verified(
        bytes: &[u8],
        save: Vec<u8>,
        trusted: &str,
        frames: u32,
        parent: Option<&str>,
    ) -> Result<ClockRecord> {
        if game::sha256(bytes) != trusted {
            return Err("Unexpected clock revision".into());
        }
        let receipt: Self = serde_json::from_slice(bytes)?;
        if receipt.version != 1
            || receipt.parent.as_deref() != parent
            || receipt.frames != frames
            || &receipt.clock[..4] != b"RTC1"
            || receipt.clock[4..8] != frames.to_le_bytes()
            || u32::from_le_bytes(receipt.clock[8..12].try_into()?) > frames
            || save.len() != 0x8000
            || receipt.save != game::sha256(&save)
        {
            return Err("Invalid cold clock binding".into());
        }
        // Runtime::open_with_clock compares the engine, exact ROM and
        // cartridge. The bridge checks the tag, frame, latch and registers.
        Ok(ClockRecord {
            total: frames,
            meta: receipt.clock,
            rom: receipt.rom,
            engine: receipt.engine,
            state_hash: None,
            save,
        })
    }
}

// Single writer to a fresh private session. A partial directory cannot be
// opened under the committed name. Do not scan older revisions on failure.
fn publish(dir: &Path, record: &ClockRecord, parent: Option<String>) -> Result<String> {
    let bytes = Receipt::issue(record, parent)?;
    if dir.try_exists()? {
        return Err("Clock revision already published".into());
    }
    let stage = dir.with_extension("pending");
    fs::create_dir(&stage)?;
    durable::write_new(&stage.join("game.sav"), record.sram())?;
    durable::write_new(&stage.join("clock.json"), &bytes)?;
    durable::sync_directory(&stage)?;
    durable::rename(&stage, dir)?;
    Ok(game::sha256(&bytes))
}

fn read(dir: &Path, trusted: &str, frames: u32, parent: Option<&str>) -> Result<ClockRecord> {
    let json = dir.join("clock.json");
    let save = dir.join("game.sav");
    if dir.extension().is_some()
        || !dir.symlink_metadata()?.is_dir()
        || !json.symlink_metadata()?.is_file()
        || !save.symlink_metadata()?.is_file()
    {
        return Err("Expected private clock files".into());
    }
    let bytes = game::read_bounded(&json, 1024, "clock")?;
    let save = game::read_bounded(&save, 0x8000, "save")?;
    Receipt::verified(&bytes, save, trusted, frames, parent)
}

fn presses(core: &mut Runtime, key: u16, count: usize, period: usize) -> Result<()> {
    let mut keys = vec![0; count * period];
    for interval in keys.chunks_exact_mut(period) {
        interval[..4].fill(key);
    }
    core.run(&keys, false)?;
    Ok(())
}

// The English pre-starter Crystal fixture uses a different menu layout.
// Gold and Silver start from blank SRAM and move one tile on Continue.
fn route(core: &mut Runtime, crystal: bool, resuming: bool) -> Result<[Snapshot; 2]> {
    if crystal {
        core.run(&[0; 2], false)?;
        for i in 1..=23 {
            presses(core, if i % 4 == 0 { 8 } else { 1 }, 1, 24)?;
        }
        core.run(&[0; 200], false)?;
    } else {
        core.run(&[0; 300], false)?;
        presses(core, 1, if resuming { 40 } else { 260 }, 20)?;
        presses(core, 2, if resuming { 12 } else { 15 }, 20)?;
        if resuming {
            presses(core, 32, 2, 40)?;
        }
    }
    presses(core, 8, 1, if crystal { 66 } else { 60 })?;
    presses(core, 128, if crystal { 3 } else { 2 }, 20)?;
    presses(core, 1, 1, 120)?;
    presses(core, 1, if crystal || resuming { 42 } else { 24 }, 20)?;
    core.run(&[0; 239], false)?;
    let first = Snapshot::new(core.read_memory()?)?;
    core.run(&[0], false)?;
    Ok([first, Snapshot::new(core.read_memory()?)?])
}

fn seconds(save: &[u8], crystal: bool) -> i32 {
    let (end, check) = if crystal {
        (0x2b83, 0x2d0d)
    } else {
        (0x2d69, 0x2d69)
    };
    let sum = save[0x2009..end]
        .iter()
        .fold(0u16, |s, b| s.wrapping_add(u16::from(*b)));
    assert_eq!(sum, u16::from_le_bytes([save[check], save[check + 1]]));
    let [d, h, m, s] = save[0x2048..0x204c] else {
        unreachable!()
    };
    assert!(h < 24 && m < 60 && s < 60);
    ((i32::from(d) * 24 + i32::from(h)) * 60 + i32::from(m)) * 60 + i32::from(s)
}

// English 1.1 Crystal and the two separately identified English Johto
// builds. Use their own wPlayerID, wCurDay and hRTCDayHi positions. Compare
// ID and name privately. Only the normalized weekday leaves this function.
fn live_weekday(pair: &[Snapshot; 2], save: &[u8], crystal: bool) -> Result<u8> {
    let (trainer, day, rtc) = if crystal {
        (0xd47b, 0xd4cb, 0xff8d)
    } else {
        (0xd1a1, 0xd1f2, 0xff8f)
    };
    let staged = seconds(save, crystal);
    let hms = |h: u8, m: u8, s: u8| -> Result<i32> {
        if h >= 24 || m >= 60 || s >= 60 {
            return Err("Invalid Johto time".into());
        }
        Ok(i32::from(h) * 3600 + i32::from(m) * 60 + i32::from(s))
    };
    let check = |m: &Snapshot| -> Result<i32> {
        if m.slice(trainer, 13) != &save[0x2009..0x2016]
            || m.slice(trainer + 0x3b, 4) != &save[0x2044..0x2048]
            || m.slice(trainer + 0x3f, 4) != &save[0x2048..0x204c]
        {
            return Err("Live trainer or staged clock differs from this save".into());
        }
        if m.byte(rtc) != 0 || m.byte(rtc + 1) >= 140 {
            return Err("Unsettled Johto clock".into());
        }
        let offset = hms(save[0x2045], save[0x2046], save[0x2047])?;
        let elapsed = hms(m.byte(rtc + 2), m.byte(rtc + 3), m.byte(rtc + 4))?;
        let local = hms(m.byte(rtc + 7), m.byte(rtc + 9), m.byte(rtc + 11))?;
        let expected_day = save[0x2044]
            .wrapping_add(m.byte(rtc + 1))
            .wrapping_add(u8::from(offset + elapsed >= 86_400));
        if expected_day != m.byte(day) || local != (offset + elapsed) % 86_400 {
            return Err("Local time does not match the cartridge and player offset".into());
        }
        Ok(i32::from(expected_day) * 86_400 + local)
    };
    let a = check(&pair[0])?;
    let b = check(&pair[1])?;
    if !(0..=1).contains(&(b - a)) || a / 60 != b / 60 || !(0..=60).contains(&(b - staged)) {
        return Err("Clock moved unexpectedly around the save".into());
    }
    Ok(pair[1].byte(day) % 7)
}

fn variable(name: &str) -> Result<PathBuf> {
    Ok(env::var_os(name)
        .ok_or_else(|| format!("missing {name}"))?
        .into())
}

fn game_path(id: &str) -> Result<Vec<u8>> {
    let path = match id {
        "crystal" => variable("POKEBRUTE_CRYSTAL_ROM")?,
        "gold-en" | "silver-en" => variable("POKEBRUTE_PLANNED_ROMS")?.join(format!("{id}.rom")),
        _ => return Err("Unexpected edition".into()),
    };
    let rom = game::read_bounded(&path, game::MAX_ROM_SIZE, "ROM")?;
    if id == "crystal" {
        assert_eq!(Game::identify(&rom)?, Game::Crystal);
    } else {
        assert_eq!(
            targets::by_rom(&rom).map(|t| t.id),
            Some(targets::by_id(id).unwrap().id)
        );
    }
    Ok(rom)
}

fn resume(rom: &[u8], cold: &ClockRecord, crystal: bool) -> Result<ClockRecord> {
    let mut core = Runtime::open_with_clock(
        &variable("POKEBRUTE_BACKEND")?,
        Platform::GameBoy,
        rom,
        cold.sram(),
        false,
        true,
        Some(cold),
    )?;
    let (state, boot) = core.capture_state()?;
    let boot = boot.unwrap();
    assert!(boot.sram() == cold.sram() && boot.total == cold.total && boot.meta[8..12] == [0; 4]);
    assert!(boot.meta[12..] == cold.meta[12..]);
    assert!(
        core.load_with_clock(&state, cold.sram(), Some(cold))
            .is_err()
    );
    let pair = route(&mut core, crystal, true)?;
    let (later, record) = core.capture_state()?;
    let record = record.unwrap();
    assert!(
        record.sram()[0x2009..0x2016] == cold.sram()[0x2009..0x2016],
        "Trainer changed after Continue"
    );
    let weekday = live_weekday(&pair, record.sram(), crystal)?;
    assert_eq!(weekday, cold.sram()[0x2048] % 7);
    // Replay only in memory. No emulator state is written to the session.
    core.load_with_clock(&state, boot.sram(), Some(&boot))?;
    let repeated = route(&mut core, crystal, true)?;
    let (replayed, actual) = core.capture_state()?;
    let actual = actual.unwrap();
    assert_eq!(live_weekday(&repeated, actual.sram(), crystal)?, weekday);
    assert!(later == replayed && record.sram() == actual.sram() && record.meta == actual.meta);
    assert_eq!(record.total - cold.total, if crystal { 2080 } else { 2720 });
    assert_eq!(
        seconds(record.sram(), crystal) - seconds(cold.sram(), crystal),
        if crystal { 35 } else { 42 }
    );
    Ok(record)
}

fn probe(root: &Path, id: &str, expected: Option<String>) -> Result<()> {
    let crystal = id == "crystal";
    let frames = if crystal { 2080 } else { 6740 };
    let rom = game_path(id)?;
    let first = root.join("first");
    let second = root.join("second");
    if let Some(head) = expected {
        let cold = read(&first, &head, frames, None)?;
        let later = resume(&rom, &cold, crystal)?;
        publish(&second, &later, Some(head))?;
        return Ok(());
    }

    let mut seed = Platform::GameBoy.blank_save();
    if crystal {
        let raw = game::read_bounded(
            &variable("POKEBRUTE_CRYSTAL_SAVE")?,
            game::MAX_IMPORTED_SAVE,
            "save",
        )?;
        seed = game::cartridge_sram(&raw)?.to_vec();
        Game::Crystal.inspect_save(&seed)?;
    }
    let mut core = Runtime::open_with_clock(
        &variable("POKEBRUTE_BACKEND")?,
        Platform::GameBoy,
        &rom,
        &seed,
        false,
        true,
        None,
    )?;
    let pair = route(&mut core, crystal, false)?;
    let (_, record) = core.capture_state()?;
    drop(core);
    let record = record.unwrap();
    assert_eq!(record.total, frames);
    assert!(record.sram() != seed);
    let weekday = live_weekday(&pair, record.sram(), crystal)?;
    assert_eq!(weekday, record.sram()[0x2048] % 7);
    if crystal {
        assert!(
            record.sram()[0x2009..0x2016] == seed[0x2009..0x2016],
            "Trainer changed on the seed save"
        );
    }
    let head = publish(&first, &record, None)?;
    assert!(read(&first, &head, frames + 1, None).is_err());
    assert!(publish(&first, &record, None).is_err());
    // Model a power cut after SRAM reached disk but before the receipt.
    let incomplete = root.join("incomplete.pending");
    fs::create_dir(&incomplete)?;
    durable::write_new(&incomplete.join("game.sav"), record.sram())?;
    assert!(read(&incomplete, &head, frames, None).is_err());
    assert!(publish(&root.join("incomplete"), &record, None).is_err());
    assert!(read(&root.join("incomplete"), &head, frames, None).is_err());
    let receipt = Receipt::issue(&record, None)?;
    assert!(Receipt::verified(&receipt, seed, &head, frames, None).is_err());
    let mut unknown: Receipt = serde_json::from_slice(&receipt)?;
    unknown.version += 1;
    let bytes = serde_json::to_vec(&unknown)?;
    assert!(
        Receipt::verified(
            &bytes,
            record.sram().to_vec(),
            &game::sha256(&bytes),
            frames,
            None
        )
        .is_err()
    );
    let mut changed = receipt;
    changed[0] ^= 1;
    assert!(Receipt::verified(&changed, record.sram().to_vec(), &head, frames, None).is_err());

    // A separate process has the expected head but no warm checkpoint or
    // inherited runtime. Verify its next revision against a local reference.
    let status = Command::new(env::current_exe()?)
        .args([
            "--exact",
            "runtime::clock_session::worker_cold_continue",
            "--ignored",
        ])
        .env("PB_PRIVATE_CLOCK_ROOT", root)
        .env("PB_PRIVATE_CLOCK_ID", id)
        .env("PB_PRIVATE_CLOCK_HEAD", &head)
        .env_remove("POKEBRUTE_CRYSTAL_SAVE")
        .status()?;
    assert!(status.success());
    let later = resume(&rom, &read(&first, &head, frames, None)?, crystal)?;
    let next = game::sha256(&Receipt::issue(&later, Some(head.clone()))?);
    let verified = read(&second, &next, later.total, Some(&head))?;
    assert!(verified.sram() == later.sram() && verified.meta == later.meta);
    assert!(read(&first, &next, frames, None).is_err());
    assert!(read(&second, &head, later.total, Some(&head)).is_err());
    eprintln!(
        "{id}: verified cold Continue, trainer, local weekday, two revisions and warm replay"
    );
    Ok(())
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
#[ignore = "Requires the trusted clock bridge and private Crystal 1.1, Gold and Silver fixtures"]
fn worker_cold_continue() -> Result<()> {
    let _exclusive = NATIVE.lock().unwrap();
    if let Some(path) = env::var_os("PB_PRIVATE_CLOCK_ROOT") {
        return probe(
            Path::new(&path),
            &env::var("PB_PRIVATE_CLOCK_ID")?,
            Some(env::var("PB_PRIVATE_CLOCK_HEAD")?),
        );
    }
    for id in ["gold-en", "silver-en", "crystal"] {
        let root = env::temp_dir().join(format!("pb-rtc-{}-{id}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let scratch = Scratch(root);
        durable::sync_parent(&scratch.0)?;
        probe(&scratch.0, id, None)?;
    }
    Ok(())
}

// Run the disk boundary without a ROM or bridge. A supervisor independently
// retains the trusted receipt. Neither a staged pair nor a previous valid
// clock with identical SRAM may substitute for the requested head.
#[test]
fn interrupted_publication_never_infers_an_origin_from_sram() -> Result<()> {
    let root = env::temp_dir().join(format!("pb-rtc-cuts-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root)?;
    let scratch = Scratch(root);
    let first = scratch.0.join("first");
    let next = scratch.0.join("next");
    let pending = next.with_extension("pending");
    let mut record = ClockRecord {
        meta: [0; 25],
        total: 0,
        rom: game::sha256(b"probe"),
        engine: "test".into(),
        state_hash: None,
        save: vec![0x22; 0x8000],
    };
    record.meta[..4].copy_from_slice(b"RTC1");
    record.meta[12..20].copy_from_slice(&1_767_268_800_u64.to_le_bytes());
    let head = publish(&first, &record, None)?;
    record.total = 60;
    record.meta[4..8].copy_from_slice(&record.total.to_le_bytes());
    record.meta[8..12].copy_from_slice(&record.total.to_le_bytes());
    let receipt = Receipt::issue(&record, Some(head.clone()))?;
    let trusted = game::sha256(&receipt);
    let resume = || read(&next, &trusted, record.total, Some(&head));
    let prior = || read(&first, &head, 0, None);
    fs::create_dir(&pending)?;
    durable::write_new(&pending.join("game.sav"), record.sram())?;
    assert!(resume().is_err() && prior().is_ok());
    durable::write_new(&pending.join("clock.json"), &receipt)?;
    durable::sync_directory(&pending)?;
    assert!(resume().is_err() && prior().is_ok());
    assert!(read(&pending, &trusted, record.total, Some(&head)).is_err());
    assert!(publish(&next, &record, Some(head.clone())).is_err());
    // Simulate process exit after rename, before the parent directory flush.
    // Only the explicitly trusted complete pair can be re-opened.
    fs::rename(&pending, &next)?;
    let renamed = resume()?;
    assert_eq!(renamed.meta, record.meta);
    assert!(renamed.sram() == record.sram());
    durable::sync_parent(&next)?;
    let loaded = resume()?;
    assert_eq!(renamed.meta, loaded.meta);
    assert!(renamed.sram() == loaded.sram());
    assert!(prior()?.sram() == loaded.sram() && prior()?.meta != loaded.meta);
    assert!(read(&first, &trusted, record.total, Some(&head)).is_err());
    assert!(read(&next, &head, 0, None).is_err());
    assert!(read(&next, &trusted, record.total, None).is_err());
    assert!(read(&next, &trusted, record.total, Some(&trusted)).is_err());
    let mut inconsistent: Receipt = serde_json::from_slice(&receipt)?;
    inconsistent.clock[4] ^= 1;
    let bytes = serde_json::to_vec(&inconsistent)?;
    assert!(
        Receipt::verified(
            &bytes,
            record.save.clone(),
            &game::sha256(&bytes),
            record.total,
            Some(&head)
        )
        .is_err()
    );
    // Even a valid older receipt alongside the same save cannot be used
    // as the new head after damage. Keep the valid predecessor readable.
    fs::remove_file(next.join("clock.json"))?;
    assert!(resume().is_err() && prior().is_ok());
    fs::copy(first.join("clock.json"), next.join("clock.json"))?;
    assert!(resume().is_err() && prior().is_ok());
    Ok(())
}

mod johto_manual {
    include!("johto_manual.rs");
}
