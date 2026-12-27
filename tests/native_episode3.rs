//! Real Crystal 1.1 verification of Episode 3: Route 36 Sudowoodo (`C3`) ->
//! Burned Tower beasts (`C4`) -> Ecruteak Dance Theater HM03 Surf (`C5`) ->
//! Ecruteak Gym invisible floor & Morty Fog Badge (`C6`) (#161, #162, #164,
//! #166).
//!
//! Continues live from a blank Crystal 1.1 cartridge right after
//! `goldenrod::fetch_squirtbottle` (`C1`+`C2` done). Uses `POKEBRUTE_CRYSTAL_ROM`
//! and `POKEBRUTE_BACKEND` if set, falling back to `.local/fixtures/crystal/`
//! and `build/native/`. Never modifies any fixture file.

use pokebrute::{
    campaign::{MilestoneStatus, evaluate_campaign},
    client::Client,
    ecruteak::{
        EcruteakSettings, has_cleared_sudowoodo, has_fog_badge, has_hm03_surf, has_released_beasts,
        run_episode3,
    },
    egg,
    game::crystal_campaign::CRYSTAL_CAMPAIGN,
    goldenrod::{
        GoldenrodSettings, fetch_squirtbottle, has_plain_badge, has_squirtbottle, reach_plain_badge,
    },
    observation::Observation,
    preparation::Planner,
    routine::WorkerDriver,
    runner::run_campaign,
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
            "pokebrute-native-episode3-{name}-{}",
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

fn blank_game(scratch: &Scratch) -> (PathBuf, Planner) {
    let rom_path = fixture(
        "POKEBRUTE_CRYSTAL_ROM",
        ".local/fixtures/crystal/crystal.gbc",
    );
    let rom = fs::read(&rom_path).expect("read Crystal 1.1 ROM");
    let graph = Planner::from_rom(&rom).expect("parse Crystal 1.1 planner");

    let session = session::prepare(&rom_path, None, &scratch.0).expect("prepare blank cartridge");
    (session, graph)
}

fn spawn_worker(session: &Path) -> Client {
    let executable = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    Client::spawn_headless(executable, session, &native_backend()).unwrap()
}

fn play_to_c2(driver: &mut WorkerDriver<'_>, graph: &WorldGraph) {
    // 1. Play Episode 1 + Episode 2 (C1 Plain Badge + C2 Squirtbottle).
    egg::reach_day_care(driver, CrystalStarter::Cyndaquil).expect("reach Day Care on Route 34");
    let ep2_settings = GoldenrodSettings::default();
    let (after_c1, c1_report) =
        reach_plain_badge(driver, graph, &ep2_settings).expect("win Plain Badge (C1)");
    assert_eq!(has_plain_badge(&after_c1), Some(true));
    let (after_c2, c2_report) = fetch_squirtbottle(driver, graph, &ep2_settings, c1_report)
        .expect("collect Squirtbottle (C2)");
    assert_eq!(has_squirtbottle(&after_c2), Some(true));
    println!(
        "ep2_done: map={:?} lead_lv={:?} plain={} bottle={}",
        c2_report.final_map,
        c2_report.lead_level,
        c2_report.plain_badge,
        c2_report.got_squirtbottle
    );
}

fn assert_episode3_complete(after_c6: &Observation) {
    assert_eq!(has_cleared_sudowoodo(after_c6), Some(true));
    assert_eq!(has_released_beasts(after_c6), Some(true));
    assert_eq!(has_hm03_surf(after_c6), Some(true));
    assert_eq!(has_fog_badge(after_c6), Some(true));

    let facts = after_c6.story_facts.as_ref().expect("story_facts after C6");
    let eval = evaluate_campaign(CRYSTAL_CAMPAIGN, facts);
    assert_eq!(eval.statuses["C3"], MilestoneStatus::Done);
    assert_eq!(eval.statuses["C4"], MilestoneStatus::Done);
    assert_eq!(eval.statuses["C5"], MilestoneStatus::Done);
    assert_eq!(eval.statuses["C6"], MilestoneStatus::Done);
    println!(
        "ep3_campaign: C3={:?} C4={:?} C5={:?} C6={:?}",
        eval.statuses["C3"], eval.statuses["C4"], eval.statuses["C5"], eval.statuses["C6"]
    );
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM fixture and built ABI-7 native bridge"]
fn plays_episode3_from_sudowoodo_through_morty_fog_badge() {
    let scratch = Scratch::new("ecruteak");
    let (session, planner) = blank_game(&scratch);
    let mut client = spawn_worker(&session);
    let mut driver = WorkerDriver::start(&mut client).unwrap();

    play_to_c2(&mut driver, planner.graph());
    // 2. Play Episode 3 (C3 Sudowoodo -> C4 beasts -> C5 HM03 Surf -> C6 Fog Badge).
    let ep3_settings = EcruteakSettings::default();
    let (after_c6, report) = run_episode3(&mut driver, planner.graph(), &ep3_settings)
        .expect("complete Episode 3 (C3..C6)");
    println!("ep3_report={report:?}");
    assert_episode3_complete(&after_c6);
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM fixture and built ABI-7 native bridge"]
fn campaign_resume_ecruteak() {
    let scratch = Scratch::new("campaign-resume-ecruteak");
    let (session, planner) = blank_game(&scratch);
    let checkpoint = {
        let mut client = spawn_worker(&session);
        let mut driver = WorkerDriver::start(&mut client).unwrap();
        play_to_c2(&mut driver, planner.graph());

        let mut proofs = Vec::new();
        let mut checkpoint = None;
        let (after, report) =
            run_campaign(&mut driver, &planner, "C6", 1_600_000, |driver, step| {
                proofs.push(step.to_owned());
                if step == "C5" {
                    checkpoint = Some(driver.checkpoint("campaign-c5")?);
                }
                Ok(())
            })
            .expect("run campaign from C2 through C6");
        assert_eq!(report.completed, ["C3", "C4", "C5", "C6"]);
        assert_eq!(proofs, report.completed);
        assert_episode3_complete(&after);
        client.stop().unwrap();
        checkpoint.expect("checkpoint after proving C5")
    };

    // A fresh worker has no in-memory record of the earlier milestones.
    let mut client = spawn_worker(&session);
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    driver.restore(&checkpoint).expect("restore C5");
    let mut proofs = Vec::new();
    let (after, report) = run_campaign(&mut driver, &planner, "C6", 1_600_000, |_, step| {
        proofs.push(step.to_owned());
        Ok(())
    })
    .expect("resume C6 from the C5 checkpoint");
    assert_eq!(report.completed, ["C6"]);
    assert_eq!(proofs, report.completed);
    assert_episode3_complete(&after);
}
