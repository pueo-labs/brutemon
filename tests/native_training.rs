//! Exercise a budget stop and a shared win on copies of a private Indigo checkpoint.
use pokebrute::{
    client::Client, game::level_experience, observation::Observation, routine::WorkerDriver,
    runner, session,
};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const EXE: &str = env!("CARGO_BIN_EXE_pokebrute");

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(path: &Path, id: &str, backend: &Path) -> Observation {
    let mut client = Client::spawn_headless(Path::new(EXE), path, backend).unwrap();
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    driver.restore(id).unwrap();
    let observed = runner::observe_checkpoint(&mut driver).unwrap();
    client.stop().unwrap();
    observed
}

#[test]
#[ignore = "Requires POKEBRUTE_C23_SESSION, POKEBRUTE_C23_CHECKPOINT, POKEBRUTE_BACKEND and a level 10 Poliwag in slot 6"]
fn train_reserve_preserves_source_and_reopens_both_outcomes() {
    let temp = env::temp_dir().join(format!("pokebrute-training-{}", std::process::id()));
    fs::create_dir(&temp).unwrap();
    let root = Scratch(temp);
    let backend = PathBuf::from(env::var_os("POKEBRUTE_BACKEND").unwrap());
    let (source, id) = session::branch(
        Path::new(&env::var_os("POKEBRUTE_C23_SESSION").unwrap()),
        &env::var("POKEBRUTE_C23_CHECKPOINT").unwrap(),
        &root.0,
    )
    .unwrap();
    let before = read(&source, &id, &backend);
    let team = before.party.as_ref().unwrap();
    assert_eq!(team.len(), 6);
    assert_eq!((team[5].species_index, team[5].level), (60, 10));
    let snapshot =
        || ["working.sav", "session.json"].map(|file| fs::read(source.join(file)).unwrap());
    let original = snapshot();
    let check_center = |obs: &Observation| {
        assert_eq!(obs.location, before.location);
        assert_eq!(obs.travel, before.travel);
        assert_eq!(obs.scene, before.scene);
        assert_eq!(obs.player, before.player);
        assert_eq!(obs.pockets, before.pockets);
        assert_eq!(obs.story_facts, before.story_facts);
        assert!(obs.battle.is_none() && obs.menu.is_none());
    };
    let check_source = || {
        assert_eq!(original, snapshot());
        let fresh = read(&source, &id, &backend);
        check_center(&fresh);
        assert_eq!(fresh.party, before.party);
    };
    let run = |budget: &str| {
        Command::new(EXE)
            .args(["train-reserve", "--session"])
            .arg(&source)
            .args([
                "--checkpoint",
                &id,
                "--slot",
                "6",
                "--species",
                "Poliwag",
                "--level-cap",
                "12",
                "--budget",
                budget,
                "--backend",
            ])
            .arg(&backend)
            .output()
            .unwrap()
    };
    let reopen = |report: &Value| {
        let branch = fs::canonicalize(report["session"].as_str().unwrap()).unwrap();
        assert_eq!(branch.parent(), source.parent());
        assert_ne!(branch, source);
        let obs = read(&branch, report["checkpoint"].as_str().unwrap(), &backend);
        check_center(&obs);
        (branch, obs)
    };

    let failed = run("1");
    let stderr = String::from_utf8_lossy(&failed.stderr);
    assert!(!failed.status.success() && failed.stdout.is_empty());
    assert!(stderr.contains("Frame budget exceeded"), "{stderr}");
    let stop = stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|v| v["status"] == "stopped")
        .expect("Missing training stop checkpoint");
    let (stopped_path, stopped) = reopen(&stop);
    assert_eq!(stopped.party, before.party);
    check_source();

    let win = run("30000");
    assert!(
        win.status.success(),
        "{}",
        String::from_utf8_lossy(&win.stderr)
    );
    let report: Value = serde_json::from_slice(&win.stdout).unwrap();
    assert_eq!(report["reopened"], true);
    assert_eq!(report["from_slot"], 6);
    let (path, end) = reopen(&report);
    assert_ne!(path, stopped_path);
    let trained = end.party.as_ref().unwrap();
    assert_eq!(report["party"], serde_json::to_value(trained).unwrap());
    assert_eq!(trained.len(), team.len());
    assert_eq!(trained[1..5], team[1..5]);
    let trip = &report["training"];
    assert_eq!(trip["budget"], 30_000);
    assert!((1..=30_000).contains(&trip["frames"].as_u64().unwrap()));
    assert_eq!(trip["level_cap"], 12);
    assert_eq!(trip["level_before"], team[5].level);
    assert_eq!(trip["level_after"], trained[5].level);
    assert!((11..=12).contains(&trained[5].level));
    let xp = trained[5].experience.unwrap();
    // Poliwag has the medium slow curve.
    assert!(
        (level_experience(3, trained[5].level).unwrap()
            ..level_experience(3, trained[5].level + 1).unwrap())
            .contains(&xp)
    );
    let gain = xp.checked_sub(team[5].experience.unwrap()).unwrap();
    assert!(gain > 0);
    assert_eq!(trip["shared_xp_each"], gain);
    let mut veteran = team[0].clone();
    veteran.experience = Some(veteran.experience.unwrap().checked_add(gain).unwrap());
    assert_eq!(trained[0], veteran);
    let mut trainee = team[5].clone();
    trainee.experience = Some(xp);
    trainee.level = trained[5].level;
    trainee.stats = trained[5].stats;
    assert!(trained[5].max_hp >= trainee.max_hp);
    trainee.max_hp = trained[5].max_hp;
    trainee.hp = trainee.max_hp;
    assert_eq!(trained[5], trainee);
    check_source();
}
