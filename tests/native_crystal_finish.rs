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
    let exe = Path::new(env!("CARGO_BIN_EXE_brutemon"));
    let parent = session::prepare(&rom, None, &scratch.0).unwrap();
    let original = fs::read(parent.join("working.sav")).unwrap();
    let campaign = |directory: &Path, args: &[&str]| {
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
    };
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
    assert_eq!(replay["report"]["completed"], json!(["C24", "C25"]));
    assert_ne!(full["branch"], replay["branch"]);
    assert_eq!(full["report"]["league_fights"].as_array().unwrap().len(), 5);
    assert!(full["report"]["league_fights"] == replay["report"]["league_fights"]);
    let mut first = None;
    for receipt in [&full, &replay] {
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
        let copy = session::prepare(&rom, Some(&export), &scratch.0).unwrap();
        let mut worker = Client::spawn_headless(exe, &copy, &backend).unwrap();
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
    assert_eq!(session::newest_revision(&parent).unwrap(), 0);
    assert!(fs::read(parent.join("working.sav")).unwrap() == original);
}
