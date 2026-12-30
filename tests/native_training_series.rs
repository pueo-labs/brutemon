//! Private two-win regression. Reopen every healed checkpoint independently.
use pokebrute::{client::Client, observation::Observation, routine::WorkerDriver, runner, session};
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

#[test]
#[ignore = "Requires POKEBRUTE_C23_SESSION, POKEBRUTE_C23_CHECKPOINT, POKEBRUTE_BACKEND and a two-win start with level 10 Krabby in slot 5"]
fn two_wins_keep_both_healed_teams_and_share_one_budget() {
    let temp = env::temp_dir().join(format!("pokebrute-series-{}", std::process::id()));
    fs::create_dir(&temp).unwrap();
    let root = Scratch(temp);
    let backend = PathBuf::from(env::var_os("POKEBRUTE_BACKEND").unwrap());
    let (source, id) = session::branch(
        Path::new(&env::var_os("POKEBRUTE_C23_SESSION").unwrap()),
        &env::var("POKEBRUTE_C23_CHECKPOINT").unwrap(),
        &root.0,
    )
    .unwrap();
    let read = |path: &Path, checkpoint: &str| {
        let mut client = Client::spawn_headless(Path::new(EXE), path, &backend).unwrap();
        let mut driver = WorkerDriver::start(&mut client).unwrap();
        driver.restore(checkpoint).unwrap();
        let observed = runner::observe_checkpoint(&mut driver).unwrap();
        client.stop().unwrap();
        observed
    };
    let snapshot = || {
        let cp = source.join("checkpoints").join(&id);
        [
            source.join("session.json"),
            source.join("working.sav"),
            cp.join("state.bin"),
            cp.join("receipt.json"),
            cp.join("save.sav"),
        ]
        .map(|p| fs::read(p).unwrap())
    };
    let before = read(&source, &id);
    let original = snapshot();
    let check_center = |obs: &Observation| {
        assert_eq!(obs.location, before.location);
        assert_eq!(obs.scene, before.scene);
        assert_eq!(obs.travel, before.travel);
        assert_eq!(obs.player, before.player);
        assert_eq!(obs.pockets, before.pockets);
        assert_eq!(obs.story_facts, before.story_facts);
        assert!(obs.battle.is_none() && obs.menu.is_none());
    };
    let mut expected = before.party.clone().unwrap();
    assert_eq!(expected.len(), 6);
    assert_eq!((expected[4].species_index, expected[4].level), (98, 10));
    let run = Command::new(EXE)
        .args(["train-reserve", "--session"])
        .arg(&source)
        .args([
            "--checkpoint",
            &id,
            "--slot",
            "5",
            "--species",
            "Krabby",
            "--level-cap",
            "16",
            "--budget",
            "60000",
            "--trips",
            "2",
            "--backend",
        ])
        .arg(&backend)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let report: Value = serde_json::from_slice(&run.stdout).unwrap();
    let branch = fs::canonicalize(report["session"].as_str().unwrap()).unwrap();
    assert_eq!(branch.parent(), source.parent());
    assert_ne!(branch, source);
    assert_eq!(report["reopened"], true);
    assert_eq!(report["stop_reason"], "trip_limit");
    assert_eq!(report["budget"], 60000);
    assert_eq!(report["requested_trips"], 2);
    let trips = report["trips"].as_array().unwrap();
    assert_eq!(trips.len(), 2);
    assert_ne!(trips[0]["checkpoint"], trips[1]["checkpoint"]);
    assert_eq!(trips[1]["checkpoint"], report["checkpoint"]);
    let mut remaining = 60000_u64;
    for trip in trips {
        assert_eq!(trip["budget"], remaining);
        let frames = trip["frames"].as_u64().unwrap();
        assert!((1..=remaining).contains(&frames));
        remaining -= frames;
        let obs = read(&branch, trip["checkpoint"].as_str().unwrap());
        check_center(&obs);
        let party = obs.party.unwrap();
        let reserve = &party[4];
        let xp = reserve.experience.unwrap();
        let gain = xp.checked_sub(expected[4].experience.unwrap()).unwrap();
        assert!(gain > 0);
        assert_eq!(trip["shared_xp_each"], gain);
        assert_eq!(trip["level_before"], expected[4].level);
        assert_eq!(trip["level_after"], reserve.level);
        assert!((expected[4].level..=16).contains(&reserve.level));
        // Krabby's medium fast growth curve is the cube of its level.
        let level = u32::from(reserve.level);
        assert!((level.pow(3)..(level + 1).pow(3)).contains(&xp));
        expected[0].experience = Some(expected[0].experience.unwrap().checked_add(gain).unwrap());
        let trainee = &mut expected[4];
        trainee.experience = Some(xp);
        if trainee.level != reserve.level {
            assert!(reserve.max_hp >= trainee.max_hp);
            trainee.level = reserve.level;
            trainee.stats = reserve.stats;
            trainee.max_hp = reserve.max_hp;
            trainee.hp = reserve.max_hp;
        }
        // Equality includes moves, restored PP, identity, health and slot order.
        assert_eq!(party, expected);
    }
    assert_eq!(report["frames"], 60000 - remaining);
    assert_eq!(report["party"], serde_json::to_value(expected).unwrap());
    assert_eq!(snapshot(), original);
    let reopened = read(&source, &id);
    check_center(&reopened);
    assert_eq!(reopened.party, before.party);
}
