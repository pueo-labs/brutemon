//! Issue 166. Play 100 timings from one private, level 50 Crystal C23
//! checkpoint. Timing offsets are not evidence of independent battle RNG.
//! Set POKEBRUTE_C23_SESSION, POKEBRUTE_C23_CHECKPOINT and POKEBRUTE_BACKEND.

use pokebrute::{
    client::Client,
    preparation::Planner,
    protocol::Segment,
    routine::{Driver, WorkerDriver},
    runner::{run_campaign, verify_hall_save},
    session,
};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

struct CopyDir(PathBuf);

impl Drop for CopyDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
#[ignore = "Requires a private level 50 Crystal C23 checkpoint and native bridge"]
fn twenty_hall_saves_in_one_hundred_level_fifty_starts() {
    const BUDGET: u64 = 600_000;
    let parent = PathBuf::from(env::var_os("POKEBRUTE_C23_SESSION").expect("C23 session"));
    let checkpoint = env::var("POKEBRUTE_C23_CHECKPOINT").expect("C23 checkpoint");
    let backend = PathBuf::from(env::var_os("POKEBRUTE_BACKEND").expect("native bridge"));
    let exe = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    let root = env::temp_dir().join(format!("pokebrute-league-{}", std::process::id()));
    let mut directory = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut directory, 0o700);
    directory.recursive(false).create(&root).unwrap();
    let root = CopyDir(root);
    let mut wins = 0;
    let mut frames = 0;
    for wait in 2..=101u16 {
        // Each branch has its own worker, checkpoint copy and revision history.
        let (path, copy) = session::branch(&parent, &checkpoint, &root.0).unwrap();
        let branch = CopyDir(path);
        let planner = Planner::from_rom(&fs::read(branch.0.join("game.gb")).unwrap()).unwrap();
        let mut client = Client::spawn_headless(exe, &branch.0, &backend).unwrap();
        let mut driver = WorkerDriver::start(&mut client).unwrap();
        driver.restore(&copy).unwrap();
        let start = driver
            .run(&[Segment {
                keys: 0,
                frames: wait,
            }])
            .unwrap();
        let party = start.party.as_ref().expect("readable starting party");
        assert!(party.first().is_some_and(|p| !p.egg && p.level == 50));
        assert!(party.iter().all(|p| p.level <= 50));
        assert_eq!(
            start.location.as_ref().unwrap().map.as_deref(),
            Some("INDIGO_PLATEAU_POKECENTER_1F")
        );
        let facts = start.story_facts.as_ref().unwrap();
        assert_eq!(facts.johto_badges, Some(255));
        assert_eq!(facts.indigo_fly_unlocked, Some(true));
        assert_eq!(facts.flag("entered_hall_of_fame"), Some(false));

        let mut before_hall = None;
        let result = run_campaign(
            &mut driver,
            &planner,
            "C25",
            BUDGET - u64::from(wait),
            |d, id| {
                match id {
                    "C24" => before_hall = Some(d.flush()?),
                    "C25" => assert!(d.flush()? > before_hall.expect("C24 revision")),
                    _ => panic!("Unexpected milestone {id} from Indigo"),
                }
                Ok(())
            },
        );
        let spent = driver.frames;
        assert!(spent <= BUDGET);
        frames += spent;
        client.stop().unwrap();
        match result {
            Ok((hall, report)) => {
                assert_eq!(report.completed, ["C24", "C25"]);
                assert_eq!(report.frames + u64::from(wait), spent);
                let saved = session::Session::open(&branch.0).unwrap();
                verify_hall_save(&hall, saved.newest_save()).unwrap();
                wins += 1;
                eprintln!("wait={wait} frames={spent} verified Hall save");
            }
            Err(reason) => eprintln!("wait={wait} frames={spent} stopped: {reason}"),
        }
    }
    eprintln!("Level 50 League wins={wins}/100 frames={frames} including failed attempts");
    assert!(wins >= 20, "only {wins} verified wins in 100 starts");
}

/// A repeatable, one-start measurement for any C23 team. Run the same
/// checkpoint and wait before and after a policy change. Failed attempts
/// fail this test and must stay in the denominator.
#[test]
#[ignore = "Requires a private Crystal C23 checkpoint, wait and native bridge"]
fn league_timing_reaches_a_reopened_hall_save() {
    use pokebrute::routine::continue_saved_game;
    let parent = PathBuf::from(env::var_os("POKEBRUTE_C23_SESSION").expect("C23 session"));
    let checkpoint = env::var("POKEBRUTE_C23_CHECKPOINT").expect("C23 checkpoint");
    let backend = PathBuf::from(env::var_os("POKEBRUTE_BACKEND").expect("native bridge"));
    let wait: u16 = env::var("POKEBRUTE_C23_WAIT")
        .expect("neutral frames")
        .parse()
        .unwrap();
    assert!(wait <= 600);
    let exe = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    let root = env::temp_dir().join(format!("pokebrute-timing-{}", std::process::id()));
    let mut directory = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut directory, 0o700);
    directory.recursive(false).create(&root).unwrap();
    let root = CopyDir(root);
    let (path, copy) = session::branch(&parent, &checkpoint, &root.0).unwrap();
    let planner = Planner::from_rom(&fs::read(path.join("game.gb")).unwrap()).unwrap();
    let mut client = Client::spawn_headless(exe, &path, &backend).unwrap();
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    driver.restore(&copy).unwrap();
    if wait > 0 {
        driver
            .run(&[Segment {
                keys: 0,
                frames: wait,
            }])
            .unwrap();
    }
    let mut before = None;
    let result = run_campaign(
        &mut driver,
        &planner,
        "C25",
        600_000 - u64::from(wait),
        |d, id| {
            match id {
                "C24" => before = Some(d.flush()?),
                "C25" => assert!(d.flush()? > before.expect("C24 revision")),
                _ => panic!("Unexpected milestone {id} from Indigo"),
            }
            Ok(())
        },
    );
    eprintln!("wait={wait} frames={}", driver.frames());
    assert!(driver.frames() <= 600_000);
    client.stop().unwrap();
    let (hall, report) = result.expect("C25 attempt stopped");
    assert_eq!(report.completed, ["C24", "C25"]);
    {
        let saved = session::Session::open(&path).unwrap();
        assert!(saved.recovery().is_none());
        verify_hall_save(&hall, saved.newest_save()).unwrap();
    }
    let mut fresh = Client::spawn_headless(exe, &path, &backend).unwrap();
    let mut driver = WorkerDriver::start(&mut fresh).unwrap();
    let home = continue_saved_game(&mut driver, 8000).unwrap();
    fresh.stop().unwrap();
    assert_eq!(
        home.location.as_ref().and_then(|l| l.map.as_deref()),
        Some("NEW_BARK_TOWN")
    );
    assert_eq!(
        home.story_facts
            .as_ref()
            .unwrap()
            .flag("entered_hall_of_fame"),
        Some(true)
    );
    assert_eq!(
        home.player.as_ref().unwrap().trainer_id,
        hall.player.as_ref().unwrap().trainer_id
    );
    assert_eq!(
        pokebrute::hunt::TeamProof::read(&home).unwrap(),
        pokebrute::hunt::TeamProof::read(&hall).unwrap()
    );
}
