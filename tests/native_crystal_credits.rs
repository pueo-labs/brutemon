//! Opt-in English Crystal 1.1 evidence. Compare a newly played campaign
//! with the same Hall checkpoint on a disposable copy. The saved game,
//! rolling credits, end card, exit and active title are distinct checks.
#[path = "support/scratch.rs"]
mod scratch;

use pokebrute::{
    client::Client,
    credits::{self, Report},
    game::{self, Game},
    routine::WorkerDriver,
    session::{self, checkpoint::verified_save},
};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn run_copy(parent: &Path, id: &str, backend: &Path, budget: u64) -> Report {
    let scratch = scratch::Scratch::new();
    let view = session::library::session(parent);
    assert_eq!(view.game_id.as_deref(), Some(Game::Crystal.id()));
    assert!(view.problem.is_none() && view.recovery.is_empty() && view.unfinished == 0);
    let latest = view
        .revisions
        .last()
        .expect("requires a published Hall revision");
    let (dir, copy) = session::branch(parent, id, &scratch.0).unwrap();
    let (receipt, published) = verified_save(
        &parent.join("checkpoints"),
        id,
        view.session_id.as_deref().unwrap(),
        Game::Crystal.rom_sha256(),
    )
    .unwrap();
    let child = session::library::session(&dir);
    let (copied, save) = verified_save(
        &dir.join("checkpoints"),
        &copy,
        child.session_id.as_deref().unwrap(),
        Game::Crystal.rom_sha256(),
    )
    .unwrap();
    assert!(receipt.origin.is_none() && copied.save_revision == 0);
    assert!(copied.origin.as_ref().is_some_and(|source| {
        source.session_id == receipt.session_id && source.checkpoint == id
    }));
    assert!(save == published);
    assert!(
        copied.state_sha256 == receipt.state_sha256
            && copied.save_sha256 == receipt.save_sha256
            && copied.frame == receipt.frame
            && copied.label == receipt.label
    );
    assert_eq!(receipt.label, "campaign-C25");
    assert_eq!(receipt.save_revision, latest.sequence);
    assert!(latest.save_sha256.as_ref() == Some(&receipt.save_sha256));
    assert!(
        game::read_bounded(&dir.join("working.sav"), Game::Crystal.save_bytes(), "save").unwrap()
            == save
    );

    let mut client =
        Client::spawn(Path::new(env!("CARGO_BIN_EXE_brutemon")), &dir, backend).unwrap();
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    let prior = driver.epoch;
    driver.restore(&copy).unwrap();
    assert!(driver.epoch > prior);
    assert!(
        credits::play(
            &mut driver,
            receipt.frame,
            0,
            &save,
            credits::MIN_FRAMES - 1
        )
        .is_err()
    );
    assert!(credits::play(&mut driver, receipt.frame, 1, &save, budget).is_err());
    assert!(credits::play(&mut driver, receipt.frame + 1, 0, &save, budget).is_err());
    assert!(credits::play(&mut driver, receipt.frame, 0, &[], budget).is_err());
    assert_eq!(driver.frames, 0);
    let evidence = credits::play(&mut driver, receipt.frame, 0, &save, budget).unwrap();
    assert_eq!(evidence.frames, driver.frames);
    assert!(evidence.title_verified && evidence.frames <= budget);
    assert_eq!(evidence.rendered_pages, 39);
    assert!((2..=6).contains(&evidence.rating_at.len()));
    assert!(
        evidence
            .rating_at
            .windows(2)
            .all(|pair| pair[1] >= pair[0] + 64)
    );
    assert!(evidence.rating_at.last().unwrap() < &evidence.first_page_at);
    assert!(evidence.first_page_at < evidence.end_card_at);
    assert!(evidence.end_card_at < evidence.exit_at && evidence.exit_at < evidence.frames);
    client.stop().unwrap();
    assert_eq!(session::newest_revision(&dir).unwrap(), 0);
    assert!(std::fs::read(dir.join("working.sav")).unwrap() == save);
    assert!(
        session::library::session(parent) == view,
        "parent changed during the probe"
    );
    evidence
}

#[test]
fn invalid_parent_is_refused_before_any_branch_or_lock() {
    let scratch = scratch::Scratch::new();
    let dir = &scratch.0;
    let root = dir.join("campaign-branches");
    let game = Game::Crystal;
    fs::write(dir.join("game.gb"), b"unidentified").unwrap();
    for (schema, id, digest, expected) in [
        (1, "sample", game.rom_sha256(), "schema"),
        (2, "sample", Game::Red.rom_sha256(), "identity"),
        (2, "../other", game.rom_sha256(), "identifier"),
        (2, "sample", game.rom_sha256(), "Unsupported ROM"),
    ] {
        let manifest = serde_json::json!({
            "schema_version":schema, "session_id":id,
            "game_id":game.id(), "rom_sha256":digest
        });
        fs::write(dir.join("session.json"), manifest.to_string()).unwrap();
        let error = session::prepare_blank_copy(dir, game, &root).unwrap_err();
        assert!(error.to_string().contains(expected));
        assert_eq!(fs::read_dir(dir).unwrap().count(), 2);
    }
}

#[test]
#[ignore = "Requires private completed C25 session and checkpoint and POKEBRUTE_BACKEND"]
fn crystal_first_credits_reach_title_twice_on_disposable_copies() {
    let parent =
        PathBuf::from(env::var_os("POKEBRUTE_C25_SESSION").expect("set POKEBRUTE_C25_SESSION"));
    let checkpoint = env::var("POKEBRUTE_C25_CHECKPOINT").expect("set POKEBRUTE_C25_CHECKPOINT");
    let backend = PathBuf::from(env::var_os("POKEBRUTE_BACKEND").expect("set POKEBRUTE_BACKEND"));
    let first = run_copy(&parent, &checkpoint, &backend, 21_030);
    let second = run_copy(&parent, &checkpoint, &backend, first.frames);
    assert!(
        first == second,
        "credit evidence diverged on replay from C25"
    );
    eprintln!(
        "C25 plus {} frames: two runs reached a changing title countdown",
        first.frames
    );
}

#[test]
#[ignore = "Requires the private Crystal 1.1 fixture and POKEBRUTE_BACKEND"]
fn new_campaign_follows_c25_to_the_title_and_verifies_the_hall_save() {
    let scratch = scratch::Scratch::new();
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/crystal/crystal.gbc");
    let backend = PathBuf::from(env::var_os("POKEBRUTE_BACKEND").expect("set POKEBRUTE_BACKEND"));
    let parent = session::prepare(&rom, None, &scratch.0).unwrap();
    let original = fs::read(parent.join("working.sav")).unwrap();
    let view = session::library::session(&parent);
    let output = Command::new(env!("CARGO_BIN_EXE_brutemon"))
        .args(["campaign", "--session"])
        .arg(&parent)
        .args([
            "--new",
            "--starter",
            "cyndaquil",
            "--until",
            "C25",
            "--credits",
            "--league-pp",
            "coverage",
            "--budget",
            "10000000",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Campaign stopped: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let campaign = Path::new(result["branch"].as_str().unwrap());
    let check = &result["hall_verification"];
    assert_eq!(check["booted"], true);
    assert_eq!(check["roster_matches"], true);
    assert!(check["frames"].as_u64().unwrap() > 0);
    assert_eq!(
        check["published_revision"],
        session::newest_revision(campaign).unwrap()
    );
    assert_eq!(result["checkpoint"], result["checkpoints"]["C25"]);
    assert!(result["checkpoints"]["day-care"].is_string());
    assert_eq!(result["report"]["goal"], "C25");
    let budget = result["budget"].as_u64().unwrap();
    let total = result["total_frames"].as_u64().unwrap();
    let through_hall =
        result["opening_frames"].as_u64().unwrap() + result["report"]["frames"].as_u64().unwrap();
    assert_eq!(budget, 10_000_000);
    assert!(total <= budget && total > through_hall);
    assert_eq!(result["replayed"], true);
    let recording = campaign.join("recording");
    assert_eq!(Path::new(result["recording"].as_str().unwrap()), recording);
    let start = fs::read(recording.join("start.sav")).unwrap();
    assert_eq!(start, Game::Crystal.blank_save());
    let proof =
        pokebrute::run_proof::RunProof::read(&fs::read(recording.join("run-proof.json")).unwrap())
            .unwrap();
    assert_eq!(proof.start_sha256, game::sha256(&start));
    assert_eq!(proof.frames, result["replay_frames"].as_u64().unwrap());
    assert!(proof.frames <= total);
    let names = proof
        .milestones
        .iter()
        .map(|m| m.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names.first(), Some(&"day-care"));
    let hall = names.iter().position(|&n| n == "C25").unwrap();
    let expected = (1..=39)
        .map(|i| format!("credits-{i:02}"))
        .chain(["end-card", "credits-exit", "title"].map(String::from))
        .collect::<Vec<_>>();
    assert_eq!(&names[hall + 1..], expected);
    assert_eq!(proof.milestones.last().unwrap().frame, proof.frames);
    assert_eq!(
        proof.milestones[hall].frame + total - through_hall,
        proof.frames
    );
    let restored = run_copy(
        campaign,
        result["checkpoint"].as_str().unwrap(),
        &backend,
        total - through_hall,
    );
    // The live invocation and the restored suffix must agree on every
    // public milestone. No frame, trainer or image digest is exported.
    assert_eq!(restored.frames, total - through_hall);
    assert_eq!(result["credits"], serde_json::to_value(&restored).unwrap());
    assert_eq!(result["credits"].as_object().unwrap().len(), 7);
    assert!(result["credits"].get("evidence").is_none());
    assert_eq!(session::newest_revision(&parent).unwrap(), 0);
    assert!(session::library::session(&parent) == view);
    assert!(!parent.join("writer.lock").exists() && !parent.join("revisions").exists());
    assert!(fs::read(parent.join("working.sav")).unwrap() == original);
}
