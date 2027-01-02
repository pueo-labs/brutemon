//! From a blank Crystal copy to the Hall, including the optional Fly detour.
#[path = "support/scratch.rs"]
mod scratch;

use pokebrute::{
    client::Client,
    observation::Scene,
    routine::{WorkerDriver, continue_saved_game},
    session,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[test]
#[ignore = "Requires the private Crystal 1.1 fixture and POKEBRUTE_BACKEND"]
fn coverage_campaign_reboots_and_repeats_from_indigo() {
    let scratch = scratch::Scratch::new();
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/crystal/crystal.gbc");
    let backend =
        PathBuf::from(std::env::var_os("POKEBRUTE_BACKEND").expect("set POKEBRUTE_BACKEND"));
    let parent = session::prepare(&rom, None, &scratch.0).unwrap();
    let original = fs::read(parent.join("working.sav")).unwrap();
    let finish = ["--until", "C25", "--league-pp", "coverage"];
    let full = campaign(
        &parent,
        &[&["--new", "--starter", "cyndaquil"][..], &finish].concat(),
    );
    let source = Path::new(full["branch"].as_str().unwrap());
    let milestones = &full["checkpoints"];
    for n in 1..=25 {
        if n != 11 {
            assert!(milestones[format!("C{n}")].is_string(), "missing C{n}");
        }
    }
    let resume = |checkpoint: &str, extra: &[&str]| {
        let mut args = vec!["--checkpoint", milestones[checkpoint].as_str().unwrap()];
        args.extend_from_slice(extra);
        campaign(source, &args)
    };
    let fly = resume("C10", &["--until", "C11"]);
    assert_eq!(fly["report"]["completed"], json!(["C11"]));
    let replay = resume("C23", &finish);
    verify_pair(&scratch, &rom, &backend, &full, &replay);
    assert_eq!(session::newest_revision(&parent).unwrap(), 0);
    assert!(fs::read(parent.join("working.sav")).unwrap() == original);
}

fn campaign(directory: &Path, args: &[&str]) -> Value {
    let exe = Path::new(env!("CARGO_BIN_EXE_brutemon"));
    let output = Command::new(exe)
        .args(["campaign", "--session"])
        .arg(directory)
        .args(["--budget", "10000000"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Campaign stopped: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice::<Value>(&output.stdout).unwrap()
}

fn verify_pair(
    scratch: &scratch::Scratch,
    rom: &Path,
    backend: &Path,
    full: &Value,
    replay: &Value,
) {
    let exe = Path::new(env!("CARGO_BIN_EXE_brutemon"));
    assert_eq!(replay["report"]["completed"], json!(["C24", "C25"]));
    assert_ne!(full["branch"], replay["branch"]);
    assert_eq!(full["report"]["league_fights"].as_array().unwrap().len(), 5);
    assert!(full["report"]["league_fights"] == replay["report"]["league_fights"]);
    let mut first = None;
    for receipt in [full, replay] {
        let check = &receipt["hall_verification"];
        assert_eq!(check["booted"], true);
        assert_eq!(check["roster_matches"], true);
        assert!(check["frames"].as_u64().unwrap() > 0);
        let game = session::Session::open(Path::new(receipt["branch"].as_str().unwrap())).unwrap();
        assert_eq!(check["published_revision"], game.revision());
        let export = game.export_revision(game.revision()).unwrap();
        let data = fs::read(&export).unwrap();
        if let Some(previous) = first.as_ref() {
            assert!(&data == previous, "Hall exports diverged");
        }
        first = Some(data);
        let copy = session::prepare(rom, Some(&export), &scratch.0).unwrap();
        let mut worker = Client::spawn_headless(exe, &copy, backend).unwrap();
        let mut driver = WorkerDriver::start(&mut worker).unwrap();
        let home = continue_saved_game(&mut driver, 30000).unwrap();
        assert_eq!(home.scene, Scene::Overworld);
        assert_eq!(home.location.unwrap().map.as_deref(), Some("NEW_BARK_TOWN"));
        let facts = home.story_facts.unwrap();
        assert_eq!(facts.johto_badges, Some(255));
        assert_eq!(facts.flag("entered_hall_of_fame"), Some(true));
        assert_eq!(facts.flag("beat_red"), Some(false));
        worker.stop().unwrap();
    }
}

// These waits were selected on separate practice branches. They are real
// neutral controller frames. Never overwrite the original checkpoint or save.
fn wait_on_copy(
    scratch: &scratch::Scratch,
    backend: &Path,
    run: &Value,
    goal: &str,
    frames: u64,
) -> (PathBuf, String) {
    let source = Path::new(run["branch"].as_str().unwrap());
    let id = run["checkpoints"][goal].as_str().unwrap();
    let (directory, copy) = session::branch(source, id, &scratch.0).unwrap();
    let mut worker = Client::spawn_headless(
        Path::new(env!("CARGO_BIN_EXE_brutemon")),
        &directory,
        backend,
    )
    .unwrap();
    let mut driver = WorkerDriver::start(&mut worker).unwrap();
    driver.restore(&copy).unwrap();
    driver.idle(frames).unwrap();
    let checkpoint = driver.checkpoint("neutral-wait").unwrap();
    worker.stop().unwrap();
    (directory, checkpoint)
}

fn staged(starter: &str, road_wait: u64, league_wait: u64, policy: &str) {
    let scratch = scratch::Scratch::new();
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/crystal/crystal.gbc");
    let backend =
        PathBuf::from(std::env::var_os("POKEBRUTE_BACKEND").expect("set POKEBRUTE_BACKEND"));
    let parent = session::prepare(&rom, None, &scratch.0).unwrap();
    let original = fs::read(parent.join("working.sav")).unwrap();
    let shrine = campaign(&parent, &["--new", "--starter", starter, "--until", "C22"]);
    for n in 1..=22 {
        if n != 11 {
            assert!(
                shrine["checkpoints"][format!("C{n}")].is_string(),
                "missing C{n}"
            );
        }
    }
    let (city, first) = wait_on_copy(&scratch, &backend, &shrine, "C22", road_wait);
    let road = campaign(&city, &["--checkpoint", &first, "--until", "C23"]);
    assert_eq!(road["report"]["completed"], json!(["C23"]));
    let (plateau, second) = wait_on_copy(&scratch, &backend, &road, "C23", league_wait);
    let finish = || {
        campaign(
            &plateau,
            &[
                "--checkpoint",
                &second,
                "--until",
                "C25",
                "--league-pp",
                policy,
            ],
        )
    };
    let league = finish();
    assert_eq!(league["report"]["completed"], json!(["C24", "C25"]));
    let replay = finish();
    verify_pair(&scratch, &rom, &backend, &league, &replay);

    // The public interface must reproduce the separately staged neutral
    // inputs, first on a checkpoint and then in one continuous campaign.
    let road_text = road_wait.to_string();
    let league_text = league_wait.to_string();
    let timed = [
        "--road-wait",
        road_text.as_str(),
        "--league-wait",
        league_text.as_str(),
        "--until",
        "C25",
        "--league-pp",
        policy,
    ];
    let continuous = campaign(
        &parent,
        &[&["--new", "--starter", starter][..], &timed].concat(),
    );
    for n in 1..=25 {
        if n != 11 {
            assert!(
                continuous["checkpoints"][format!("C{n}")].is_string(),
                "missing C{n}"
            );
        }
    }
    let from_shrine = campaign(
        Path::new(shrine["branch"].as_str().unwrap()),
        &[
            &[
                "--checkpoint",
                shrine["checkpoints"]["C22"].as_str().unwrap(),
            ][..],
            &timed,
        ]
        .concat(),
    );
    assert_eq!(
        from_shrine["report"]["completed"],
        json!(["C23", "C24", "C25"])
    );
    for run in [&continuous, &from_shrine] {
        let report = &run["report"];
        assert_eq!(
            report["wait_frames"],
            json!({"C23":road_wait,"C24":league_wait})
        );
        let work = report["milestone_frames"]
            .as_object()
            .unwrap()
            .values()
            .map(|n| n.as_u64().unwrap())
            .sum::<u64>();
        assert_eq!(
            report["frames"],
            work + report["observation_frames"].as_u64().unwrap()
        );
        assert!(report["milestone_frames"]["C23"].as_u64().unwrap() >= road_wait);
        assert!(report["milestone_frames"]["C24"].as_u64().unwrap() >= league_wait);
        verify_pair(&scratch, &rom, &backend, run, &replay);
    }
    assert_eq!(session::newest_revision(&parent).unwrap(), 0);
    assert!(fs::read(parent.join("working.sav")).unwrap() == original);
}

#[test]
#[ignore = "Requires the private Crystal 1.1 fixture and POKEBRUTE_BACKEND"]
fn staged_chikorita_reopens_at_home() {
    staged("chikorita", 1, 7, "standard");
}

#[test]
#[ignore = "Requires the private Crystal 1.1 fixture and POKEBRUTE_BACKEND"]
fn staged_totodile_reopens_at_home() {
    staged("totodile", 4, 30, "mixed");
}
