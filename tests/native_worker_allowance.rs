//! A live video worker owns the Crystal session. The next quiet IPC
//! turn can spend its preview and the CLI sees the same charged slots.
#[path = "../src/runtime.rs"]
pub mod runtime;
#[path = "support/scratch.rs"]
mod scratch;

use pokebrute::{
    Result,
    client::Client,
    control::Owner,
    game, ledger,
    protocol::{Command, StarterAllowance, StarterTarget},
    routine::WorkerDriver,
    search::{self, CrystalStarter},
    session::{self, Session, allowance, checkpoint},
};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command as Process,
};

const EXE: &str = env!("CARGO_BIN_EXE_brutemon");

fn ask(driver: &mut WorkerDriver<'_>, request: &StarterAllowance) -> Result<Box<allowance::Quote>> {
    let reply = driver.client.request(Command::StarterAllowance {
        epoch: driver.epoch,
        request: Box::new(request.clone()),
    })?;
    assert_eq!(reply.header.epoch, driver.epoch);
    assert_eq!(reply.header.owner, Owner::Agent);
    if let Some(message) = reply.header.error {
        assert!(reply.header.allowance.is_none());
        return Err(message.into());
    }
    let quote = reply.header.allowance.unwrap();
    assert!(request.matches(&quote));
    Ok(quote)
}

#[test]
#[ignore = "Requires the private pre-starter Crystal 1.1 fixture and POKEBRUTE_BACKEND"]
fn video_worker_preview_expires_and_the_cli_sees_the_charge() -> Result<()> {
    let scratch = scratch::Scratch::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/crystal");
    let backend = PathBuf::from(env::var_os("POKEBRUTE_BACKEND").ok_or("set POKEBRUTE_BACKEND")?);
    let rom = root.join("crystal.gbc");
    let source = root.join("progress.sav");
    let original = fs::read(&source)?;
    let directory = session::prepare(&rom, Some(&source), &scratch.0)?;
    let before = fs::read(directory.join("working.sav"))?;
    let id = Session::open(&directory)?.manifest.session_id.clone();
    let mut client = Client::spawn(Path::new(EXE), &directory, &backend)?;
    let audio = client.request(Command::Audio { rate: 48000 })?;
    assert!(audio.header.error.is_none());
    let mut driver = WorkerDriver::start(&mut client)?;
    search::route_to_crystal_starter(&mut driver, CrystalStarter::Cyndaquil)?;
    search::approach_roll(&mut driver)?;
    let checkpoint = driver.checkpoint(search::BASE_LABEL)?;
    let bridge = runtime::describe(&backend)?;
    let receipt = checkpoint::load(
        &directory.join("checkpoints"),
        &checkpoint,
        &id,
        driver.game.rom_sha256(),
        &bridge.engine,
    )?
    .receipt;
    let mut request = StarterAllowance {
        checkpoint: checkpoint.clone(),
        key: ledger::Key {
            schema_version: ledger::SCHEMA_VERSION,
            schedule_version: ledger::SCHEDULE_VERSION,
            rom_sha256: receipt.rom_sha256,
            engine: bridge.engine,
            bridge_abi: bridge.abi,
            bridge_sha256: game::sha256(&fs::read(&backend)?),
            start_sha256: receipt.save_sha256,
            state_sha256: Some(receipt.state_sha256),
            method: "starter".into(),
        },
        limit: 4,
        attempts: 3,
        workers: 2,
        target: StarterTarget::Perfect,
        expect: None,
    };
    let preview = ask(&mut driver, &request)?;
    assert!(preview.preview && preview.token.is_some());
    request.expect = preview.token;
    driver.mark()?;
    assert!(ask(&mut driver, &request).is_err());
    assert!(allowance::list(&directory, None)?.entries.is_empty());
    request.expect = None;
    request.expect = ask(&mut driver, &request)?.token;
    let charged = ask(&mut driver, &request)?;
    assert_eq!(
        (charged.batch, charged.remaining_after, charged.worker_limit),
        (3, 1, 2)
    );
    assert!(!charged.preview && charged.token.is_none());
    assert!(ask(&mut driver, &request).is_err());
    assert_eq!(allowance::list(&directory, None)?.entries[0].charged, 3);
    client.stop()?;

    let output = Process::new(EXE)
        .args(["starter-search", "--session"])
        .arg(&directory)
        .arg("--backend")
        .arg(&backend)
        .args([
            "--checkpoint",
            &checkpoint,
            "--allowance",
            "4",
            "--target",
            "perfect",
            "--attempts",
            "3",
            "--workers",
            "2",
            "--share-allowance",
            "--preview",
        ])
        .output()?;
    assert!(
        output.status.success(),
        "CLI preview failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let preview: allowance::Quote = serde_json::from_slice(&output.stdout)?;
    assert_eq!(
        (
            preview.batch,
            preview.worker_limit,
            preview.remaining_before
        ),
        (1, 1, 1)
    );
    assert_eq!(charged.ledger, preview.ledger);
    assert!(fs::read(&source)? == original);
    assert!(fs::read(directory.join("working.sav"))? == before);
    Ok(())
}
