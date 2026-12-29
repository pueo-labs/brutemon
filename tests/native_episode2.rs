//! Real Crystal 1.1 verification of Episode 2: Day Care -> Goldenrod City ->
//! Whitney Plain Badge (`C1`) -> Floria & Flower Shop Squirtbottle (`C2`)
//! (#161, #162, #164, #166).
//!
//! Starts from a blank Crystal 1.1 cartridge. Uses `POKEBRUTE_CRYSTAL_ROM` and
//! `POKEBRUTE_BACKEND` if set, falling back to `.local/fixtures/crystal/` and
//! `build/native/`. Never modifies any fixture file.

use pokebrute::{
    campaign::{MilestoneStatus, evaluate_campaign},
    client::Client,
    egg,
    game::crystal_campaign::CRYSTAL_CAMPAIGN,
    goldenrod::{
        GoldenrodSettings, fetch_squirtbottle, has_plain_badge, has_squirtbottle, reach_plain_badge,
    },
    routine::WorkerDriver,
    search::CrystalStarter,
    session,
    world::WorldGraph,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "pokebrute-native-episode2-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture(env_name: &str, relative: &str) -> PathBuf {
    std::env::var_os(env_name)
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join(relative))
}

fn crystal_rom_path() -> PathBuf {
    fixture(
        "POKEBRUTE_CRYSTAL_ROM",
        ".local/fixtures/crystal/crystal.gbc",
    )
}

fn native_backend() -> PathBuf {
    std::env::var_os("POKEBRUTE_BACKEND")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let directory = if cfg!(windows) {
                "build/native/Release"
            } else {
                "build/native"
            };
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(directory)
                .join(format!(
                    "{}pokebrute_runtime{}",
                    std::env::consts::DLL_PREFIX,
                    std::env::consts::DLL_SUFFIX
                ))
        })
}

fn run_episode2_for(label: &str, starter: CrystalStarter) {
    let started = std::time::Instant::now();
    let scratch = Scratch::new(label);
    let rom_path = crystal_rom_path();
    let rom = fs::read(&rom_path).expect("read Crystal 1.1 ROM");
    let graph = WorldGraph::from_crystal_rom(&rom).expect("parse Crystal 1.1 WorldGraph");

    let session = session::prepare(&rom_path, None, &scratch.0).expect("prepare blank cartridge");
    let executable = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    let mut client = Client::spawn_headless(executable, &session, &native_backend()).unwrap();
    let mut driver = WorkerDriver::start(&mut client).unwrap();

    // 1. Reach Day Care on Route 34 from a blank Crystal 1.1 cartridge.
    let day_care = egg::reach_day_care(&mut driver, starter).expect("reach Day Care on Route 34");
    println!(
        "[{label}] arrived_day_care: map={:?} lead_lv={:?} frame={} elapsed_s={:.1}",
        day_care.location.as_ref().and_then(|l| l.map.as_deref()),
        day_care
            .party
            .as_ref()
            .and_then(|p| p.first())
            .map(|m| m.level),
        day_care.frame,
        started.elapsed().as_secs_f64(),
    );

    // 2. Navigate north into Goldenrod City via WorldGraph, heal, shop Super
    //    Potions, train on Route 34 if needed, and beat Whitney for Plain Badge (C1).
    let settings = GoldenrodSettings::default();
    let (after_c1, c1_report) =
        reach_plain_badge(&mut driver, &graph, &settings).expect("earn Plain Badge from Whitney");
    assert_eq!(has_plain_badge(&after_c1), Some(true));
    assert_eq!(
        c1_report.whitney_prompt_rule.as_deref(),
        Some("c1_whitney_second_talk")
    );
    let facts_c1 = after_c1.story_facts.as_ref().expect("story_facts after C1");
    let eval_c1 = evaluate_campaign(CRYSTAL_CAMPAIGN, facts_c1);
    assert_eq!(eval_c1.statuses["C1"], MilestoneStatus::Done);
    println!(
        "[{label}] after_c1={c1_report:?} frame={} lead_lv={:?} elapsed_s={:.1}",
        after_c1.frame,
        after_c1
            .party
            .as_ref()
            .and_then(|p| p.first())
            .map(|m| m.level),
        started.elapsed().as_secs_f64(),
    );

    // 3. Visit Route 36 Floria and Goldenrod Flower Shop for Squirtbottle (C2).
    let (after_c2, c2_report) = fetch_squirtbottle(&mut driver, &graph, &settings, c1_report)
        .expect("collect Squirtbottle from Goldenrod Flower Shop");
    assert_eq!(has_squirtbottle(&after_c2), Some(true));
    assert_eq!(
        c2_report.floria_prompt_rule.as_deref(),
        Some("c2_floria_route_36")
    );
    assert_eq!(
        c2_report.flower_shop_prompt_rule.as_deref(),
        Some("c2_flower_shop_squirtbottle")
    );
    let facts_c2 = after_c2.story_facts.as_ref().expect("story_facts after C2");
    let eval_c2 = evaluate_campaign(CRYSTAL_CAMPAIGN, facts_c2);
    assert_eq!(eval_c2.statuses["C1"], MilestoneStatus::Done);
    assert_eq!(eval_c2.statuses["C2"], MilestoneStatus::Done);
    println!(
        "[{label}] after_c2={c2_report:?} eval_c1={:?} eval_c2={:?} frame={} lead_lv={:?} elapsed_s={:.1}",
        eval_c2.statuses["C1"],
        eval_c2.statuses["C2"],
        after_c2.frame,
        after_c2
            .party
            .as_ref()
            .and_then(|p| p.first())
            .map(|m| m.level),
        started.elapsed().as_secs_f64(),
    );
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM fixture and built native bridge"]
fn wins_whitney_plain_badge_and_collects_squirtbottle() {
    run_episode2_for("goldenrod", CrystalStarter::Cyndaquil);
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM fixture and built native bridge"]
fn totodile_wins_whitney_and_collects_squirtbottle() {
    run_episode2_for("goldenrod-totodile", CrystalStarter::Totodile);
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM fixture and built native bridge"]
fn chikorita_wins_whitney_and_collects_squirtbottle() {
    run_episode2_for("goldenrod-chikorita", CrystalStarter::Chikorita);
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM fixture and built native bridge"]
fn campaign_resume_c2() {
    use pokebrute::runner::run_goldenrod;

    let scratch = Scratch::new("campaign-resume-c2");
    let rom_path = crystal_rom_path();
    let rom = fs::read(&rom_path).expect("read Crystal 1.1 ROM");
    let graph = WorldGraph::from_crystal_rom(&rom).expect("parse Crystal 1.1 WorldGraph");
    let settings = GoldenrodSettings::default();
    let session = session::prepare(&rom_path, None, &scratch.0).expect("prepare blank cartridge");
    let executable = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    let backend = native_backend();
    let checkpoint = {
        let mut client = Client::spawn_headless(executable, &session, &backend).unwrap();
        let mut driver = WorkerDriver::start(&mut client).unwrap();
        egg::reach_day_care(&mut driver, CrystalStarter::Cyndaquil).expect("reach Day Care");
        let (after, report) = run_goldenrod(&mut driver, &graph, &settings, "C1", 1_600_000)
            .expect("run campaign through C1");
        assert_eq!(report.completed, ["C1"]);
        assert!(report.bottle.is_none());
        let badge = report.badge.expect("C1 report");
        assert_eq!(
            badge.whitney_prompt_rule.as_deref(),
            Some("c1_whitney_second_talk")
        );
        assert_eq!(has_plain_badge(&after), Some(true));
        assert_eq!(has_squirtbottle(&after), Some(false));
        let checkpoint = driver.checkpoint("campaign-c1").expect("checkpoint C1");
        client.stop().unwrap();
        checkpoint
    };

    // Produce an independent save, then still resume the original C1.
    let original = fs::read(session.join("working.sav")).unwrap();
    let revision = session::newest_revision(&session).unwrap();
    let output = std::process::Command::new(executable)
        .args(["milestone-save", "--session"])
        .arg(&session)
        .args(["--checkpoint", &checkpoint, "--backend"])
        .arg(&backend)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(saved["fresh_boot_verified"], true);
    assert_eq!(saved["source_checkpoint"], checkpoint);
    let branch = Path::new(saved["branch"].as_str().unwrap());
    assert_ne!(branch, session);
    let export = Path::new(saved["export"].as_str().unwrap());
    assert!(export.starts_with(branch));
    let bytes = fs::read(export).unwrap();
    assert_eq!(
        pokebrute::game::sha256(&bytes),
        saved["receipt"]["save"]["sha256"]
    );
    assert_eq!(fs::read(session.join("working.sav")).unwrap(), original);
    assert_eq!(session::newest_revision(&session).unwrap(), revision);

    // A fresh worker must infer progress from the restored game alone.
    let mut client = Client::spawn_headless(executable, &session, &backend).unwrap();
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    driver.restore(&checkpoint).expect("restore C1");
    let (after, report) = run_goldenrod(&mut driver, &graph, &settings, "C2", 1_600_000)
        .expect("resume campaign through C2");
    assert_eq!(report.completed, ["C2"]);
    assert!(report.badge.is_none());
    let bottle = report.bottle.expect("C2 report");
    assert_eq!(
        bottle.floria_prompt_rule.as_deref(),
        Some("c2_floria_route_36")
    );
    assert_eq!(
        bottle.flower_shop_prompt_rule.as_deref(),
        Some("c2_flower_shop_squirtbottle")
    );
    assert_eq!(has_plain_badge(&after), Some(true));
    assert_eq!(has_squirtbottle(&after), Some(true));
    let facts = after
        .story_facts
        .as_ref()
        .expect("story facts after resume");
    let eval = evaluate_campaign(CRYSTAL_CAMPAIGN, facts);
    assert_eq!(eval.statuses["C1"], MilestoneStatus::Done);
    assert_eq!(eval.statuses["C2"], MilestoneStatus::Done);

    let (again, skipped) = run_goldenrod(&mut driver, &graph, &settings, "C2", 1_600_000)
        .expect("skip completed campaign target");
    assert!(skipped.completed.is_empty());
    assert!(skipped.badge.is_none());
    assert!(skipped.bottle.is_none());
    assert_eq!(has_plain_badge(&again), Some(true));
    assert_eq!(has_squirtbottle(&again), Some(true));
}
