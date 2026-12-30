//! Issue 166. Play 100 timings from one private, level 50 Crystal C23
//! checkpoint. Timing offsets are not evidence of independent battle RNG.
//! Set POKEBRUTE_C23_SESSION, POKEBRUTE_C23_CHECKPOINT and POKEBRUTE_BACKEND.

use pokebrute::{
    Result,
    client::Client,
    observation::Observation,
    preparation::Planner,
    protocol::Segment,
    routine::{Driver, WorkerDriver},
    runner::{HallVerification, run_campaign},
    session,
};
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

struct CopyDir(PathBuf);

impl Drop for CopyDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct Counts {
    reached: u32,
    published: u32,
    booted: u32,
    roster: u32,
    frames: u64,
    elapsed: Duration,
}

impl Counts {
    fn verify(
        &mut self,
        path: &Path,
        exe: &Path,
        backend: &Path,
        hall: &Observation,
        before: Option<u64>,
        published: Option<u64>,
    ) -> Result<()> {
        let started = Instant::now();
        self.reached += 1;
        let mut check = HallVerification::default();
        let result = (|| {
            check.verify(
                &session::Session::open(path)?,
                before.ok_or("Missing C24 revision")?,
                published.ok_or("Missing C25 revision")?,
                hall,
                exe,
                backend,
            )
        })();
        self.elapsed += started.elapsed();
        self.frames += check.frames;
        self.published += u32::from(check.published);
        self.booted += u32::from(check.booted);
        self.roster += u32::from(check.roster);
        result
    }

    fn report(&self) {
        eprintln!(
            "reached={} published={} booted={} roster={} verification_frames={} verification_ms={}",
            self.reached,
            self.published,
            self.booted,
            self.roster,
            self.frames,
            self.elapsed.as_millis()
        );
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
    let mut counts = Counts::default();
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
        let mut published = None;
        let result = run_campaign(
            &mut driver,
            &planner,
            "C25",
            BUDGET - u64::from(wait),
            |d, id| {
                match id {
                    "C24" => before_hall = Some(d.flush()?),
                    "C25" => published = Some(d.flush()?),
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
                match counts.verify(&branch.0, exe, &backend, &hall, before_hall, published) {
                    Ok(()) => eprintln!("wait={wait} frames={spent} verified Hall save"),
                    Err(reason) => {
                        eprintln!("wait={wait} frames={spent} verification failed: {reason}")
                    }
                }
            }
            Err(reason) => eprintln!("wait={wait} frames={spent} stopped: {reason}"),
        }
    }
    counts.report();
    // Keep the historical SRAM metric. Qualification also requires the
    // fresh boot and ordered team proof, with no silent verification failures.
    let wins = counts.published;
    eprintln!("Level 50 League wins={wins}/100 frames={frames} including failed attempts");
    assert_eq!(counts.reached, counts.roster, "incomplete Hall proof");
    assert!(
        counts.roster >= 20,
        "only {} verified wins in 100 starts",
        counts.roster
    );
}

/// A repeatable, one-start measurement for any C23 team. Run the same
/// checkpoint and wait before and after a policy change. Failed attempts
/// fail this test and must stay in the denominator.
#[test]
#[ignore = "Requires a private Crystal C23 checkpoint, wait and native bridge"]
fn league_timing_reaches_a_reopened_hall_save() {
    let parent = PathBuf::from(env::var_os("POKEBRUTE_C23_SESSION").expect("C23 session"));
    let checkpoint = env::var("POKEBRUTE_C23_CHECKPOINT").expect("C23 checkpoint");
    let backend = PathBuf::from(env::var_os("POKEBRUTE_BACKEND").expect("native bridge"));
    let wait: u16 = env::var("POKEBRUTE_C23_WAIT")
        .expect("neutral frames")
        .parse()
        .unwrap();
    assert!(wait <= 600);
    let root = env::temp_dir().join(format!("pokebrute-timing-{}", std::process::id()));
    let mut directory = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut directory, 0o700);
    directory.recursive(false).create(&root).unwrap();
    let root = CopyDir(root);
    // A parallel build can replace a target executable. Keep the same worker
    // for the attempt and the independent reboot of its published revision.
    let exe = root.0.join(format!("league{}", env::consts::EXE_SUFFIX));
    fs::copy(env!("CARGO_BIN_EXE_pokebrute"), &exe).unwrap();
    let (path, copy) = session::branch(&parent, &checkpoint, &root.0).unwrap();
    let planner = Planner::from_rom(&fs::read(path.join("game.gb")).unwrap()).unwrap();
    let mut client = Client::spawn_headless(&exe, &path, &backend).unwrap();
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
    let mut published = None;
    let policy = env::var_os("POKEBRUTE_C23_PP").map(|value| {
        value
            .to_str()
            .expect("UTF-8 policy")
            .parse()
            .expect("standard, mixed or coverage")
    });
    let result = pokebrute::runner::run_campaign_with_pp(
        &mut driver,
        &planner,
        "C25",
        600_000 - u64::from(wait),
        policy,
        |d, id| {
            match id {
                "C24" => before = Some(d.flush()?),
                "C25" => published = Some(d.flush()?),
                _ => panic!("Unexpected milestone {id} from Indigo"),
            }
            Ok(())
        },
    );
    let spent = driver.frames();
    eprintln!("wait={wait} frames={spent}");
    assert!(spent <= 600_000);
    client.stop().unwrap();
    let (hall, report) = result.expect("C25 attempt stopped");
    assert_eq!(report.completed, ["C24", "C25"]);
    assert_eq!(report.frames + u64::from(wait), spent);
    if let Some(policy) = policy {
        let expected = serde_json::to_value(policy).unwrap();
        assert_eq!(report.league_fights.len(), 5);
        for fight in &report.league_fights {
            assert_eq!(fight["policy"], expected);
            let prompts = &fight["prompts"];
            let samples = prompts["samples"].as_array().unwrap();
            assert!((1..=96).contains(&samples.len()));
            assert_eq!(prompts["interrupted"], false);
            assert!(
                samples
                    .windows(2)
                    .all(|w| { w[0]["frame"].as_u64().unwrap() < w[1]["frame"].as_u64().unwrap() })
            );
        }
    } else {
        assert!(report.league_fights.is_empty());
    }
    let mut counts = Counts::default();
    let result = counts.verify(&path, &exe, &backend, &hall, before, published);
    counts.report();
    result.unwrap();
    assert_eq!(counts.roster, 1);
}
