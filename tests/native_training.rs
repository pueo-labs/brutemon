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
    let run = |budget: &str, options: &[&str]| {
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
            .args(options)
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

    let budget_stop = |failed: std::process::Output| {
        let stderr = String::from_utf8_lossy(&failed.stderr);
        assert!(!failed.status.success() && failed.stdout.is_empty());
        assert!(stderr.contains("Frame budget exceeded"), "{stderr}");
        stderr
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|v| v["status"] == "stopped")
            .expect("Missing training stop checkpoint")
    };
    let stop = budget_stop(run("1", &[]));
    let (stopped_path, stopped) = reopen(&stop);
    assert_eq!(stopped.party, before.party);
    check_source();

    let win = run("30000", &[]);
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

    // The second outing shares the original budget. Its interrupted state
    // must be distinct from the healed checkpoint after the first win.
    let partial = budget_stop(run("12000", &["--trips", "2"]));
    let branch = fs::canonicalize(partial["session"].as_str().unwrap()).unwrap();
    assert_eq!(branch.parent(), source.parent());
    assert_ne!(branch, source);
    assert_ne!(branch, path);
    assert_ne!(branch, stopped_path);
    let trips = partial["trips"].as_array().unwrap();
    assert_eq!(trips.len(), 1);
    let verified = partial["last_verified_checkpoint"].as_str().unwrap();
    let interrupted = partial["checkpoint"].as_str().unwrap();
    assert_ne!(verified, interrupted);
    assert_eq!(trips[0]["checkpoint"], verified);
    assert_eq!(trips[0]["frames"], trip["frames"]);
    assert_eq!(trips[0]["shared_xp_each"], gain);
    // The budget can expire mid-menu, so only require the stopped state to load.
    let mut client = Client::spawn_headless(Path::new(EXE), &branch, &backend).unwrap();
    WorkerDriver::start(&mut client)
        .unwrap()
        .restore(interrupted)
        .unwrap();
    client.stop().unwrap();
    let recovered = read(&branch, verified, &backend);
    check_center(&recovered);
    assert_eq!(recovered.party, end.party);
    check_source();
}

/// From a private, known-winning C22 save, exercise the actual CLI twice
/// and verify the new Hall revision on a separate cold boot.
#[test]
#[ignore = "Requires POKEBRUTE_CRYSTAL_ROM, POKEBRUTE_C22_SAVE and POKEBRUTE_BACKEND"]
fn shrine_save_to_indigo_then_hall_preserves_the_source() {
    use pokebrute::{hunt::TeamProof, routine::continue_saved_game};
    let temp = env::temp_dir().join(format!("pokebrute-shrine-{}", std::process::id()));
    fs::create_dir(&temp).unwrap();
    let root = Scratch(temp);
    let get = |key| PathBuf::from(env::var_os(key).unwrap());
    let backend = get("POKEBRUTE_BACKEND");
    let save = get("POKEBRUTE_C22_SAVE");
    let original = fs::read(&save).unwrap();
    let source = session::prepare(&get("POKEBRUTE_CRYSTAL_ROM"), Some(&save), &root.0).unwrap();
    let run = |path: &Path, args: &[&str]| {
        Command::new(EXE)
            .args(["campaign", "--session"])
            .arg(path)
            .arg("--backend")
            .arg(&backend)
            .args(args)
            .output()
            .unwrap()
    };
    let check = |out: std::process::Output| -> Value {
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let before = fs::read(source.join("working.sav")).unwrap();
    let short = run(&source, &["--saved", "--until", "C23", "--budget", "1"]);
    assert!(!short.status.success() && short.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&short.stderr)
            .to_lowercase()
            .contains("budget")
    );
    let route = check(run(
        &source,
        &[
            "--saved",
            "--until",
            "C23",
            "--budget",
            "350000",
            "--conserve-road",
        ],
    ));
    assert_eq!(route["conserve_road"], true);
    assert_eq!(route["source_revision"], 0);
    assert_eq!(route["report"]["completed"], serde_json::json!(["C23"]));
    assert!(route["total_frames"].as_u64().unwrap() <= 350000);
    let branch = Path::new(route["branch"].as_str().unwrap());
    assert_ne!(branch, source);
    let checkpoint = route["checkpoint"].as_str().unwrap();
    let indigo = read(branch, checkpoint, &backend);
    assert_eq!(
        indigo.story_facts.as_ref().unwrap().indigo_fly_unlocked,
        Some(true)
    );
    let result = check(run(
        branch,
        &[
            "--checkpoint",
            checkpoint,
            "--until",
            "C25",
            "--budget",
            "600000",
        ],
    ));
    assert_eq!(result["conserve_road"], false);
    assert_eq!(
        result["report"]["completed"],
        serde_json::json!(["C24", "C25"])
    );
    let path = Path::new(result["branch"].as_str().unwrap());
    let mut client = Client::spawn_headless(Path::new(EXE), path, &backend).unwrap();
    let home = continue_saved_game(&mut WorkerDriver::start(&mut client).unwrap(), 8000).unwrap();
    client.stop().unwrap();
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
        indigo.player.as_ref().unwrap().trainer_id
    );
    let identity = |obs: &Observation| {
        obs.party
            .as_ref()
            .unwrap()
            .iter()
            .map(|p| (p.species_index, p.nickname.clone(), p.dvs))
            .collect::<Vec<_>>()
    };
    assert_eq!(identity(&home), identity(&indigo));
    TeamProof::read(&home).unwrap();
    assert!(fs::read(source.join("working.sav")).unwrap() == before);
    assert!(fs::read(save).unwrap() == original);
}

/// Play one continuous campaign from a private C22 save. Verify the published
/// recording in another process, then corrupt only a copy of its C24 hash.
#[test]
#[ignore = "Requires POKEBRUTE_CRYSTAL_ROM, POKEBRUTE_C22_SAVE and POKEBRUTE_BACKEND"]
fn shrine_save_to_hall_replays_all_milestones_and_detects_tampering() {
    use pokebrute::{game::sha256, run_proof::RunProof, session::Session};
    let temp = env::temp_dir().join(format!("pokebrute-hall-proof-{}", std::process::id()));
    fs::create_dir(&temp).unwrap();
    let root = Scratch(temp);
    // A concurrent Cargo build can replace the binary between the initial
    // launch and the cold boot. Keep one executable for the full proof.
    let exe = root.0.join(format!("campaign{}", env::consts::EXE_SUFFIX));
    fs::copy(EXE, &exe).unwrap();
    let get = |key| PathBuf::from(env::var_os(key).unwrap());
    let backend = get("POKEBRUTE_BACKEND");
    let rom = get("POKEBRUTE_CRYSTAL_ROM");
    let save = get("POKEBRUTE_C22_SAVE");
    let original = fs::read(&save).unwrap();
    let source = session::prepare(&rom, Some(&save), &root.0).unwrap();
    let snapshot =
        || ["working.sav", "session.json"].map(|file| fs::read(source.join(file)).unwrap());
    let before = snapshot();
    let parse = |output: std::process::Output, code| -> Value {
        assert_eq!(
            output.status.code(),
            Some(code),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let campaign = |budget: u64| {
        Command::new(&exe)
            .args(["campaign", "--session"])
            .arg(&source)
            .args(["--saved", "--until", "C25", "--budget"])
            .arg(budget.to_string())
            .args(["--conserve-road", "--backend"])
            .arg(&backend)
            .output()
            .unwrap()
    };
    let result = parse(campaign(600_000), 0);
    assert_eq!(result["source_revision"], 0);
    assert_eq!(result["conserve_road"], true);
    assert_eq!(result["replayed"], true);
    assert_eq!(result["fresh_boot_verified"], true);
    let road = &result["approach"]["victory_road"];
    assert_eq!(road["interrupted"], false);
    assert_eq!(road["cave"]["trainer"], 1);
    assert!(
        !road["cave"]["trainer_species"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("Rhyhorn"))
    );
    let mut frame = 0;
    for stage in [
        "route_26_rest",
        "entrance",
        "before_rival",
        "last_observed_foe",
        "after_rival",
        "healed_indigo",
    ] {
        let sample = if stage == "last_observed_foe" {
            &road["last_observed_foe_frame"]
        } else {
            &road[stage]["frame"]
        };
        let next = sample.as_u64().unwrap();
        assert!(next > frame, "{stage}");
        frame = next;
    }
    assert_eq!(result["approach"]["completed"], serde_json::json!(["C23"]));
    assert_eq!(
        result["report"]["completed"],
        serde_json::json!(["C24", "C25"])
    );
    let branch = Path::new(result["branch"].as_str().unwrap());
    assert_ne!(branch, source);
    let recording = Path::new(result["recording"].as_str().unwrap());
    assert_eq!(recording, branch.join("recording"));
    let start = fs::read(recording.join("start.sav")).unwrap();
    assert!(start == before[0]);
    let mut proof = RunProof::read(&fs::read(recording.join("run-proof.json")).unwrap()).unwrap();
    assert_eq!(proof.start_sha256, sha256(&start));
    assert_eq!(result["total_frames"], proof.frames);
    assert!((1..=600_000).contains(&proof.frames));
    let names = ["C22", "C23", "C24", "C25"];
    assert_eq!(proof.milestones.len(), names.len());
    assert_eq!(result["checkpoint"], result["checkpoints"]["C25"]);
    {
        let session = Session::open(branch).unwrap();
        assert!(session.revision() > 0 && session.recovery().is_none());
        for (milestone, name) in proof.milestones.iter().zip(names) {
            assert_eq!(milestone.name, name);
            let id = result["checkpoints"][name].as_str().unwrap();
            let cp = session.load_checkpoint(id, &proof.engine).unwrap();
            assert_eq!(cp.receipt.frame, milestone.frame);
            assert_eq!(milestone.sram_sha256, Some(sha256(&cp.save)));
        }
        let hall = proof.milestones.last().unwrap();
        let saved = proof.saved.as_ref().unwrap();
        assert_eq!(hall.frame, proof.frames);
        assert_eq!(saved.memory_sha256, hall.memory_sha256);
        assert_eq!(saved.sram_sha256, sha256(session.newest_save()));
    }
    let stop = |budget| {
        let stopped = campaign(budget);
        let stderr = String::from_utf8_lossy(&stopped.stderr);
        assert!(
            !stopped.status.success() && stopped.stdout.is_empty(),
            "{stderr}"
        );
        assert!(
            stderr.contains("Campaign frame budget exhausted"),
            "{stderr}"
        );
        assert!(stderr.contains("Stop Ok("), "{stderr}");
        assert!(snapshot() == before);
        let mut diagnostics = stderr
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|v| v.get("victory_road").is_some());
        let diagnostic = diagnostics.next().expect("Missing Victory Road diagnostic");
        assert_eq!(diagnostics.next(), None);
        diagnostic
    };
    // Stop early in C23, then repeat with just one frame left for the
    // two-frame League observation. Only the latter reached Indigo.
    let partial = stop(proof.milestones[0].frame + 256);
    assert!(partial["victory_road"]["last_observed_frame"].is_u64());
    assert!(partial["victory_road"]["healed_indigo"].is_null());
    let completed = stop(proof.milestones[1].frame + 1);
    assert_eq!(completed, serde_json::json!({"victory_road": road}));

    let verify = |path: &Path, code| {
        parse(
            Command::new(&exe)
                .arg("verify")
                .arg(path)
                .arg("--rom")
                .arg(&rom)
                .arg("--backend")
                .arg(&backend)
                .output()
                .unwrap(),
            code,
        )
    };
    let verified = verify(recording, 0);
    assert_eq!(verified["result"], "verified");
    assert_eq!(verified["saved"], true);
    let rows = verified["verified_milestones"].as_array().unwrap();
    assert_eq!(rows.len(), names.len());
    for (row, milestone) in rows.iter().zip(&proof.milestones) {
        assert_eq!(row["name"], milestone.name);
        assert_eq!(row["frame"], milestone.frame);
        assert_eq!(row["ok"], true);
    }

    let copy = root.0.join("tampered");
    fs::create_dir(&copy).unwrap();
    fs::write(copy.join("start.sav"), start).unwrap();
    let hash = &mut proof.milestones[2].memory_sha256;
    let first = if hash.starts_with('0') { "1" } else { "0" };
    hash.replace_range(..1, first);
    fs::write(
        copy.join("run-proof.json"),
        serde_json::to_vec(&proof).unwrap(),
    )
    .unwrap();
    let failed = verify(&copy, 1);
    assert_eq!(failed["result"], "failed");
    assert_eq!(failed["first_failed_milestone"]["name"], "C24");
    assert_eq!(failed["failed_milestones"].as_array().unwrap().len(), 1);
    assert!(snapshot() == before);
    assert!(fs::read(save).unwrap() == original);
}
