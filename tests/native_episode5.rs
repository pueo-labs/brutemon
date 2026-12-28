//! Real Crystal 1.1 verification of Episode 5: Lake of Rage Red Gyarados &
//! Lance (`C13`) -> Team Rocket Hideout & HM06 Whirlpool (`C14`) -> Mahogany
//! Gym ice puzzle & Pryce Glacier Badge (`C15`, Badge #7) (#161, #162, #164,
//! #165, #166).
//!
//! Continues live from a blank Crystal 1.1 cartridge right after
//! `olivine::run_episode4` (`C1..C12`, 6 badges). Uses `POKEBRUTE_CRYSTAL_ROM`
//! and `POKEBRUTE_BACKEND` if set, falling back to `.local/fixtures/crystal/`
//! and `build/native/`. Never modifies any fixture file.

use pokebrute::{
    campaign::{MilestoneStatus, evaluate_campaign},
    client::Client,
    ecruteak::{EcruteakSettings, has_fog_badge, has_hm03_surf, run_episode3},
    egg,
    game::crystal_campaign::CRYSTAL_CAMPAIGN,
    goldenrod::{
        GoldenrodSettings, fetch_squirtbottle, has_plain_badge, has_squirtbottle, reach_plain_badge,
    },
    mahogany::{
        MahoganySettings, has_cleared_rocket_hideout, has_glacier_badge, has_hm06_whirlpool,
        has_lance_agreed, mahogany_gym_ice_plan, run_episode5,
    },
    olivine::{OlivineSettings, has_mineral_badge, has_storm_badge, run_episode4},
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
            "pokebrute-native-episode5-{name}-{}",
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

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM fixture and built ABI-7 native bridge"]
fn mahogany_gym_ice_solver_finds_route_from_rom() {
    let rom_path = fixture(
        "POKEBRUTE_CRYSTAL_ROM",
        ".local/fixtures/crystal/crystal.gbc",
    );
    let rom = fs::read(&rom_path).expect("read Crystal 1.1 ROM");
    let graph = WorldGraph::from_crystal_rom(&rom).expect("parse Crystal 1.1 WorldGraph");
    let plan = mahogany_gym_ice_plan(&graph, (4, 16)).expect("solve Mahogany Gym ice puzzle");
    eprintln!("Mahogany Gym ice plan ({} inputs): {plan:?}", plan.len());
    assert!(!plan.is_empty());
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM fixture and built ABI-7 native bridge"]
fn plays_episode5_from_lake_of_rage_through_glacier_badge() {
    let scratch = Scratch::new("mahogany");
    let rom_path = fixture(
        "POKEBRUTE_CRYSTAL_ROM",
        ".local/fixtures/crystal/crystal.gbc",
    );
    let rom = fs::read(&rom_path).expect("read Crystal 1.1 ROM");
    let graph = WorldGraph::from_crystal_rom(&rom).expect("parse Crystal 1.1 WorldGraph");

    let session = session::prepare(&rom_path, None, &scratch.0).expect("prepare blank cartridge");
    let executable = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    let mut client = Client::spawn_headless(executable, &session, &native_backend()).unwrap();
    let mut driver = WorkerDriver::start(&mut client).unwrap();

    // 1. Play Episodes 1 through 4 (C1..C12, 6 badges).
    egg::reach_day_care(&mut driver, CrystalStarter::Cyndaquil)
        .expect("reach Day Care on Route 34");
    let ep2_settings = GoldenrodSettings::default();
    let (after_c1, c1_report) =
        reach_plain_badge(&mut driver, &graph, &ep2_settings).expect("win Plain Badge (C1)");
    assert_eq!(has_plain_badge(&after_c1), Some(true));
    let (after_c2, _c2_report) = fetch_squirtbottle(&mut driver, &graph, &ep2_settings, c1_report)
        .expect("collect Squirtbottle (C2)");
    assert_eq!(has_squirtbottle(&after_c2), Some(true));
    let (after_ep3, _ep3_report) = run_episode3(&mut driver, &graph, &EcruteakSettings::default())
        .expect("complete Episode 3 (C3..C6)");
    assert_eq!(has_hm03_surf(&after_ep3), Some(true));
    assert_eq!(has_fog_badge(&after_ep3), Some(true));
    let (after_ep4, ep4_report) = run_episode4(&mut driver, &graph, &OlivineSettings::default())
        .expect("complete Episode 4 (C7..C12)");
    assert_eq!(has_storm_badge(&after_ep4), Some(true));
    assert_eq!(has_mineral_badge(&after_ep4), Some(true));
    eprintln!("Episode 4 finished: {ep4_report:?}");

    // 2. Play Episode 5 (C13..C15, Glacier Badge).
    let (final_obs, ep5_report) = run_episode5(&mut driver, &graph, &MahoganySettings::default())
        .expect("complete Episode 5 (C13..C15)");
    eprintln!("Episode 5 report: {ep5_report:?}");

    assert_eq!(
        has_lance_agreed(&final_obs),
        Some(true),
        "C13 Lance agreed to help"
    );
    assert_eq!(
        has_cleared_rocket_hideout(&final_obs),
        Some(true),
        "C14 Rocket Hideout cleared"
    );
    assert_eq!(
        has_hm06_whirlpool(&final_obs),
        Some(true),
        "C14 HM06 Whirlpool"
    );
    assert_eq!(
        has_glacier_badge(&final_obs),
        Some(true),
        "C15 Pryce Glacier Badge"
    );

    let eval = evaluate_campaign(
        CRYSTAL_CAMPAIGN,
        final_obs.story_facts.as_ref().expect("story_facts present"),
    );
    for id in ["C13", "C14", "C15"] {
        assert_eq!(eval.statuses[id], MilestoneStatus::Done, "{id} done");
    }
    eprintln!(
        "Episode 5 summary: ice_slides={}, pryce_attempts={}, frames={}",
        ep5_report.ice_slides, ep5_report.pryce_attempts, driver.frames
    );
}

#[test]
#[ignore = "Requires the private Crystal 1.1 ROM fixture and built native bridge"]
fn campaign_restores_every_mahogany_boundary() {
    use pokebrute::{
        preparation::Planner,
        runner::{enter_day_care, run_campaign},
    };
    const BUDGET: u64 = 1_600_000;
    let scratch = Scratch::new("mahogany-resume");
    let path = fixture(
        "POKEBRUTE_CRYSTAL_ROM",
        ".local/fixtures/crystal/crystal.gbc",
    );
    let planner = Planner::from_rom(&fs::read(&path).unwrap()).unwrap();
    let session = session::prepare(&path, None, &scratch.0).unwrap();
    let exe = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    let mut checkpoint = None;
    let mut ice_start = None;
    for (goal, expected) in [
        (
            "C12",
            &[
                "C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9", "C10", "C12",
            ][..],
        ),
        ("C13", &["C13"][..]),
        ("C14", &["C14"][..]),
        ("C15", &["C15"][..]),
        ("C15", &[][..]),
        ("C16", &["C16"][..]),
        ("C16", &[][..]),
        ("C17", &["C17"][..]),
        ("C17", &[][..]),
        ("C18", &["C18"][..]),
        ("C18", &[][..]),
        ("C19", &["C19"][..]),
        ("C19", &[][..]),
        ("C20", &["C20"][..]),
        ("C20", &[][..]),
        ("C21", &["C21"][..]),
        ("C21", &[][..]),
        ("C22", &["C22"][..]),
        ("C22", &[][..]),
        ("C23", &["C23"][..]),
        ("C23", &[][..]),
    ] {
        let mut client = Client::spawn_headless(exe, &session, &native_backend()).unwrap();
        let mut driver = WorkerDriver::start(&mut client).unwrap();
        let spent = if let Some(id) = checkpoint.as_deref() {
            driver.restore(id).unwrap();
            0
        } else {
            enter_day_care(&mut driver, CrystalStarter::Cyndaquil, BUDGET).unwrap()
        };
        let mut proofs = Vec::new();
        let (obs, report) = run_campaign(
            &mut driver,
            &planner,
            goal,
            BUDGET - spent,
            |driver, step| {
                proofs.push(step.to_owned());
                if step == goal {
                    checkpoint = Some(driver.checkpoint("mahogany-boundary")?);
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(report.completed, expected);
        assert_eq!(proofs, report.completed);
        assert_eq!(report.milestone_frames.len(), expected.len());
        for id in expected {
            assert!(report.milestone_frames[*id] > 0);
        }
        assert_eq!(
            report.frames,
            report.observation_frames + report.milestone_frames.values().sum::<u64>()
        );
        let eval = evaluate_campaign(CRYSTAL_CAMPAIGN, obs.story_facts.as_ref().unwrap());
        assert_eq!(eval.statuses[goal], MilestoneStatus::Done);
        assert_eq!(eval.statuses["C11"], MilestoneStatus::Pending);
        if goal == "C16" {
            assert!(report.mahogany.is_none());
            assert_eq!(
                obs.location.as_ref().unwrap().map.as_deref(),
                Some("GOLDENROD_UNDERGROUND")
            );
            assert_eq!(eval.statuses["C17"], MilestoneStatus::Pending);
            assert!(eval.unlocked_next.iter().any(|id| id == "C17"));
        } else if goal == "C17" {
            assert!(report.mahogany.is_none());
            assert_eq!(obs.pockets.as_ref().unwrap().has_key_item(0x7f), Some(true));
            assert_eq!(eval.statuses["C18"], MilestoneStatus::Pending);
        } else if goal == "C18" {
            assert_eq!(
                obs.story_facts.as_ref().unwrap().flag("used_card_key"),
                Some(true)
            );
            assert_eq!(
                obs.location.as_ref().unwrap().map.as_deref(),
                Some("RADIO_TOWER_5F")
            );
        } else if goal == "C23" {
            use pokebrute::game::crystal_care::{MOVE_SURF, MOVE_WATERFALL};
            assert_eq!(
                obs.location.as_ref().unwrap().map.as_deref(),
                Some("INDIGO_PLATEAU_POKECENTER_1F")
            );
            let facts = obs.story_facts.as_ref().unwrap();
            assert_eq!(facts.indigo_fly_unlocked, Some(true));
            assert_eq!(facts.johto_badges, Some(0xff));
            assert_eq!(facts.flag("dragon_quiz_wrong"), Some(false));
            assert_eq!(obs.pockets.as_ref().unwrap().tm_hm_count(57), Some(1));
            let party = obs.party.as_ref().unwrap();
            for id in [MOVE_SURF, MOVE_WATERFALL] {
                assert!(party.iter().any(|m| !m.egg && m.moves.ids.contains(&id)));
            }
            if expected.is_empty() {
                assert_eq!(report.frames, 2);
            }
        } else if goal == "C22" {
            use pokebrute::game::crystal_care::{MOVE_SURF, MOVE_WHIRLPOOL};
            assert_eq!(
                obs.location.as_ref().unwrap().map.as_deref(),
                Some("DRAGON_SHRINE")
            );
            let facts = obs.story_facts.as_ref().unwrap();
            assert_eq!(facts.johto_badges, Some(0xff));
            assert_eq!(facts.flag("dragon_quiz_wrong"), Some(false));
            for id in [MOVE_SURF, MOVE_WHIRLPOOL] {
                assert!(
                    obs.party
                        .as_ref()
                        .unwrap()
                        .iter()
                        .any(|m| !m.egg && m.moves.ids.contains(&id))
                );
            }
        } else if goal == "C21" {
            assert_eq!(
                obs.location.as_ref().unwrap().map.as_deref(),
                Some("BLACKTHORN_GYM_1F")
            );
            let facts = obs.story_facts.as_ref().unwrap();
            assert_eq!(facts.flag("beat_clair"), Some(true));
            assert_eq!(facts.johto_badges.unwrap().count_ones(), 7);
            assert_eq!(facts.flag("blackthorn_boulder_1"), Some(true));
            assert_eq!(facts.flag("blackthorn_boulder_3"), Some(true));
        } else if goal == "C20" {
            assert_eq!(
                obs.location.as_ref().unwrap().map.as_deref(),
                Some("BLACKTHORN_CITY")
            );
            assert_eq!(obs.pockets.as_ref().unwrap().tm_hm_count(57), Some(1));
            let facts = obs.story_facts.as_ref().unwrap();
            assert_eq!(facts.flag("visited_blackthorn"), Some(true));
            assert_eq!(facts.flag("ice_path_boulder_2"), Some(true));
        } else if goal == "C19" {
            ice_start = checkpoint.clone();
            assert_eq!(obs.pockets.as_ref().unwrap().tm_hm_count(57), Some(1));
            assert_eq!(
                obs.location.as_ref().unwrap().map.as_deref(),
                Some("ICE_PATH_1F")
            );
            assert_eq!(
                obs.story_facts.as_ref().unwrap().flag("got_hm07_waterfall"),
                Some(true)
            );
        } else if expected.is_empty() || goal == "C12" {
            assert!(report.mahogany.is_none());
        } else {
            let east = report.mahogany.unwrap();
            assert!(east.lance_agreed_to_help);
            if goal == "C13" {
                let encounter = east.gyarados_report.as_ref().unwrap();
                assert_eq!(encounter.encounter_id, "red-gyarados");
                assert_eq!(
                    encounter.outcome,
                    pokebrute::care::EncounterOutcome::Defeated
                );
            } else {
                assert!(east.gyarados_report.is_none());
                assert!(east.c13_prompt_rules.is_empty());
                assert!(east.cleared_rocket_hideout && east.got_hm06_whirlpool);
            }
            if goal == "C15" {
                assert!(east.c14_prompt_rules.is_empty());
                assert!(east.glacier_badge && east.ice_slides > 0);
                assert!(
                    (1..=MahoganySettings::default().max_gym_tries).contains(&east.pryce_attempts)
                );
            }
        }
        client.stop().unwrap();
    }

    // The undelayed crossing above and 19 staggered starts exercise the
    // same C19 checkpoint under different encounter timings.
    use pokebrute::{protocol::Segment, routine::Driver};
    let ice_start = ice_start.unwrap();
    for wait in 2..=20u16 {
        let mut client = Client::spawn_headless(exe, &session, &native_backend()).unwrap();
        let mut driver = WorkerDriver::start(&mut client).unwrap();
        driver.restore(&ice_start).unwrap();
        driver
            .run(&[Segment {
                keys: 0,
                frames: wait,
            }])
            .unwrap();
        let (obs, report) = run_campaign(
            &mut driver,
            &planner,
            "C20",
            BUDGET - u64::from(wait),
            |_, _| Ok(()),
        )
        .unwrap_or_else(|e| panic!("Ice Path delay {wait}: {e}"));
        assert_eq!(report.completed, ["C20"]);
        assert_eq!(
            obs.location.as_ref().unwrap().map.as_deref(),
            Some("BLACKTHORN_CITY")
        );
        assert_eq!(
            obs.story_facts.as_ref().unwrap().flag("visited_blackthorn"),
            Some(true)
        );
        assert_eq!(obs.pockets.as_ref().unwrap().tm_hm_count(57), Some(1));
        eprintln!(
            "Ice Path delay {wait}, total frames {}",
            report.frames + u64::from(wait)
        );
        client.stop().unwrap();
    }
}

#[test]
#[ignore = "Requires a private C23 session and checkpoint and the native bridge"]
fn league_from_indigo_publishes_a_bootable_hall_of_fame_save() {
    use pokebrute::{
        game::{crystal_facts::read_story_facts_snapshot, observe::Snapshot},
        observation::{Observation, Scene},
        preparation::Planner,
        routine::continue_saved_game,
        runner::run_campaign,
    };

    const WINS: [&str; 5] = [
        "beat_elite_4_will",
        "beat_elite_4_koga",
        "beat_elite_4_bruno",
        "beat_elite_4_karen",
        "beat_champion_lance",
    ];
    const BUDGET: u64 = 600_000;

    let scratch = Scratch::new("league");
    let parent = PathBuf::from(std::env::var_os("POKEBRUTE_C23_SESSION").expect("C23 session"));
    let checkpoint = std::env::var("POKEBRUTE_C23_CHECKPOINT").expect("C23 checkpoint");
    let exe = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    let backend = native_backend();

    // Repeat from separate checkpoint copies. Neither run opens the parent for play.
    for _ in 0..2 {
        let (branch, copy) = session::branch(&parent, &checkpoint, &scratch.0).unwrap();
        let planner = Planner::from_rom(&fs::read(branch.join("game.gb")).unwrap()).unwrap();
        let mut client = Client::spawn_headless(exe, &branch, &backend).unwrap();
        let mut driver = WorkerDriver::start(&mut client).unwrap();
        driver.restore(&copy).unwrap();
        let mut before_hall = None;
        let (hall, report) = run_campaign(&mut driver, &planner, "C25", BUDGET, |d, id| {
            // Read the last sample without advancing the Champion dialogue.
            let facts = read_story_facts_snapshot(&Snapshot::new(d.memory().to_vec())?);
            assert_eq!(facts.all_known(&WINS), Some(true));
            assert_eq!(facts.flag("entered_hall_of_fame"), Some(id == "C25"));
            if id == "C24" {
                before_hall = Some(session::newest_revision(&branch)?);
            }
            Ok(())
        })
        .expect("win the League and enter the Hall of Fame");
        assert_eq!(report.completed, ["C24", "C25"]);
        assert_eq!(report.frames, driver.frames);
        assert!(report.frames <= BUDGET);
        for id in ["C24", "C25"] {
            assert!(report.milestone_frames[id] > 0);
        }
        assert_eq!(hall.scene, Scene::Scripted);
        assert_eq!(
            hall.location.as_ref().unwrap().map.as_deref(),
            Some("HALL_OF_FAME")
        );
        assert_eq!(
            hall.story_facts.as_ref().unwrap().all_known(&WINS),
            Some(true)
        );
        let revision = driver.flush().expect("publish the Hall of Fame save");
        assert!(revision > before_hall.expect("C24 callback"));
        client.stop().unwrap();
        assert_eq!(session::newest_revision(&branch).unwrap(), revision);

        // A new process must boot from SRAM. Do not restore an engine checkpoint.
        let mut client = Client::spawn_headless(exe, &branch, &backend).unwrap();
        let mut driver = WorkerDriver::start(&mut client).unwrap();
        let home = continue_saved_game(&mut driver, 30_000).expect("continue the published save");
        assert_eq!(home.scene, Scene::Overworld);
        assert_eq!(
            home.location.as_ref().unwrap().map.as_deref(),
            Some("NEW_BARK_TOWN")
        );
        for obs in [&hall, &home] {
            let facts = obs.story_facts.as_ref().unwrap();
            assert_eq!(facts.johto_badges, Some(255));
            assert_eq!(facts.flag("entered_hall_of_fame"), Some(true));
            assert_eq!(facts.flag("beat_red"), Some(false));
            let eval = evaluate_campaign(CRYSTAL_CAMPAIGN, facts);
            for id in ["C24", "C25"] {
                assert_eq!(eval.statuses[id], MilestoneStatus::Done);
            }
        }
        let original = hall.player.as_ref().unwrap();
        let loaded = home.player.as_ref().unwrap();
        assert!(original.name == loaded.name && original.trainer_id == loaded.trainer_id);
        let identities = |obs: &Observation| {
            let party = obs.party.as_ref().unwrap();
            assert!(!party.is_empty());
            party
                .iter()
                .map(|m| (m.species_index, m.nickname.clone(), m.dvs, m.level, m.egg))
                .collect::<Vec<_>>()
        };
        assert!(
            identities(&hall) == identities(&home),
            "party changed after restart"
        );
        client.stop().unwrap();
    }
}
