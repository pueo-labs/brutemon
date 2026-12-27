//! Real Crystal 1.1 verification of Episode 4: Olivine Cafe HM04 Strength
//! (`C7`) -> Olivine Lighthouse 6F Jasmine (`C8`) -> real Old Rod Water helper
//! catch + HM03 Surf / HM04 Strength teaching -> Surf to Cianwood Pharmacy
//! SecretPotion (`C9`) -> Cianwood Gym Chuck Storm Badge (`C10`) -> Chuck's
//! wife HM02 Fly (`C11`) -> Jasmine SecretPotion delivery & Olivine Gym
//! Mineral Badge (`C12`) (#161, #162, #164, #165, #166).
//!
//! Continues live from a blank Crystal 1.1 cartridge right after
//! `ecruteak::run_episode3` (`C1..C6` done). Uses `POKEBRUTE_CRYSTAL_ROM` and
//! `POKEBRUTE_BACKEND` if set, falling back to `.local/fixtures/crystal/` and
//! `build/native/`. Never modifies any fixture file.

use pokebrute::{
    campaign::{MilestoneStatus, evaluate_campaign},
    client::Client,
    ecruteak::{EcruteakSettings, has_fog_badge, has_hm03_surf, run_episode3},
    egg,
    game::crystal_campaign::CRYSTAL_CAMPAIGN,
    goldenrod::{
        GoldenrodSettings, fetch_squirtbottle, has_plain_badge, has_squirtbottle, reach_plain_badge,
    },
    olivine::{
        OlivineSettings, has_hm04_strength, has_jasmine_asked, has_mineral_badge, has_secretpotion,
        has_storm_badge, run_episode4,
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
            "pokebrute-native-episode4-{name}-{}",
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

fn crystal_fixture() -> PathBuf {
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

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM fixture and built ABI-7 native bridge"]
fn plays_episode4_from_olivine_through_mineral_badge() {
    let scratch = Scratch::new("olivine");
    let rom_path = crystal_fixture();
    let rom = fs::read(&rom_path).expect("read Crystal 1.1 ROM");
    let graph = WorldGraph::from_crystal_rom(&rom).expect("parse Crystal 1.1 WorldGraph");

    let session = session::prepare(&rom_path, None, &scratch.0).expect("prepare blank cartridge");
    let executable = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    let mut client = Client::spawn_headless(executable, &session, &native_backend()).unwrap();
    let mut driver = WorkerDriver::start(&mut client).unwrap();

    // 1. Play Episodes 1 through 3 (C1..C6, Fog Badge + HM03 Surf).
    egg::reach_day_care(&mut driver, CrystalStarter::Cyndaquil)
        .expect("reach Day Care on Route 34");
    let ep2_settings = GoldenrodSettings::default();
    let (after_c1, c1_report) =
        reach_plain_badge(&mut driver, &graph, &ep2_settings).expect("win Plain Badge (C1)");
    assert_eq!(has_plain_badge(&after_c1), Some(true));
    let (after_c2, _c2_report) = fetch_squirtbottle(&mut driver, &graph, &ep2_settings, c1_report)
        .expect("collect Squirtbottle (C2)");
    assert_eq!(has_squirtbottle(&after_c2), Some(true));
    let (after_ep3, ep3_report) = run_episode3(&mut driver, &graph, &EcruteakSettings::default())
        .expect("complete Episode 3 (C3..C6)");
    assert_eq!(has_hm03_surf(&after_ep3), Some(true));
    assert_eq!(has_fog_badge(&after_ep3), Some(true));
    eprintln!("Episode 3 finished: {ep3_report:?}");

    // 2. Play Episode 4 (C7..C12).
    let (final_obs, ep4_report) = run_episode4(&mut driver, &graph, &OlivineSettings::default())
        .expect("complete Episode 4 (C7..C12)");
    eprintln!("Episode 4 report: {ep4_report:?}");

    assert_eq!(
        has_hm04_strength(&final_obs),
        Some(true),
        "C7 HM04 Strength"
    );
    assert_eq!(
        has_jasmine_asked(&final_obs),
        Some(true),
        "C8 Jasmine asked for medicine"
    );
    assert_eq!(
        has_secretpotion(&final_obs),
        Some(true),
        "C9 Cianwood SecretPotion"
    );
    assert!(
        ep4_report.taught_surf_slot.is_some(),
        "real HM03 Surf taught"
    );
    assert!(
        ep4_report.taught_strength_slot.is_some(),
        "real HM04 Strength taught"
    );
    assert_eq!(
        has_storm_badge(&final_obs),
        Some(true),
        "C10 Chuck Storm Badge"
    );
    assert!(
        ep4_report.gave_secretpotion_to_jasmine,
        "C12 delivered SecretPotion to Jasmine"
    );
    assert_eq!(
        has_mineral_badge(&final_obs),
        Some(true),
        "C12 Jasmine Mineral Badge"
    );

    let eval = evaluate_campaign(
        CRYSTAL_CAMPAIGN,
        final_obs.story_facts.as_ref().expect("story_facts present"),
    );
    for id in ["C7", "C8", "C9", "C10", "C12"] {
        assert_eq!(eval.statuses[id], MilestoneStatus::Done, "{id} done");
    }
    eprintln!(
        "Episode 4 summary: c11={:?}, casts={}, helper={:?}, boulders={}, frames={}",
        eval.statuses["C11"],
        ep4_report.fish_casts,
        ep4_report.caught_helper_species,
        ep4_report.boulder_pushes,
        driver.frames
    );
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM fixture and built native bridge"]
fn campaign_resume_olivine() {
    use pokebrute::{
        observation::Observation,
        preparation::Planner,
        runner::{RunReport, enter_day_care, run_campaign},
    };

    const BUDGET: u64 = 1_600_000;
    const ROUTE: [&str; 11] = [
        "C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9", "C10", "C12",
    ];

    fn assert_mineral_badge(obs: &Observation, report: &RunReport) {
        let facts = obs.story_facts.as_ref().expect("C12 story facts");
        let eval = evaluate_campaign(CRYSTAL_CAMPAIGN, facts);
        for id in ROUTE {
            assert_eq!(eval.statuses[id], MilestoneStatus::Done, "{id}");
        }
        assert_eq!(eval.statuses["C11"], MilestoneStatus::Pending);
        assert_eq!(facts.flag("gave_secretpotion_to_jasmine"), Some(true));
        assert_eq!(has_storm_badge(obs), Some(true));
        assert_eq!(has_mineral_badge(obs), Some(true));

        assert_eq!(report.goal, "C12");
        let sea = report.sea.as_ref().expect("Episode 4 report");
        assert!(sea.storm_badge && sea.gave_secretpotion_to_jasmine && sea.mineral_badge);
        assert!(!sea.got_hm02_fly);
        let attempts = 1..=OlivineSettings::default().max_gym_tries;
        assert!(attempts.contains(&sea.chuck_attempts));
        assert!(attempts.contains(&sea.jasmine_attempts));
    }

    let scratch = Scratch::new("campaign-resume-olivine");
    let rom_path = crystal_fixture();
    let rom = fs::read(&rom_path).expect("read Crystal 1.1 ROM");
    let planner = Planner::from_rom(&rom).expect("plan from Crystal 1.1 ROM");
    let session = session::prepare(&rom_path, None, &scratch.0).expect("prepare blank cartridge");
    let executable = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    let backend = native_backend();
    let checkpoint = {
        let mut client = Client::spawn_headless(executable, &session, &backend).unwrap();
        let mut driver = WorkerDriver::start(&mut client).unwrap();
        let spent =
            enter_day_care(&mut driver, CrystalStarter::Cyndaquil, BUDGET).expect("reach Day Care");
        let mut proofs = Vec::new();
        let mut checkpoint = None;
        let (after, report) = run_campaign(
            &mut driver,
            &planner,
            "C12",
            BUDGET - spent,
            |driver, step| {
                proofs.push(step.to_owned());
                if step == "C9" {
                    checkpoint = Some(driver.checkpoint("campaign-c9")?);
                }
                Ok(())
            },
        )
        .expect("run campaign through C12");
        assert_eq!(report.completed, ROUTE);
        assert_eq!(proofs, report.completed);
        assert_mineral_badge(&after, &report);
        client.stop().unwrap();
        checkpoint.expect("checkpoint after proving C9")
    };

    // The new worker must infer the SecretPotion delivery is still pending.
    // Chuck is on the guided route, but the optional Fly detour is not.
    let mut client = Client::spawn_headless(executable, &session, &backend).unwrap();
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    driver.restore(&checkpoint).expect("restore C9");
    let mut proofs = Vec::new();
    let (after, report) = run_campaign(&mut driver, &planner, "C12", BUDGET, |_, step| {
        proofs.push(step.to_owned());
        Ok(())
    })
    .expect("resume C12 from the C9 checkpoint");
    assert_eq!(report.completed, ["C10", "C12"]);
    assert_eq!(proofs, report.completed);
    assert_mineral_badge(&after, &report);
    client.stop().unwrap();
}
