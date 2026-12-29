//! The guide works before any session, installation probe or game input.
use pokebrute::game::Game;
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};

fn query(args: &[&str], ok: bool) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_pokebrute"))
        .arg("guide")
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(if ok { 0 } else { 1 }), "{out:?}");
    assert!(out.stderr.is_empty());
    assert!(!out.stdout.contains(&27));
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["supported"], ok);
    assert!(
        value["matrix"]
            .as_str()
            .unwrap()
            .ends_with("docs/capabilities.md")
    );
    value
}

#[test]
fn goals_follow_adapter_and_build_limits() {
    for game in Game::ALL {
        let report = query(&["--game", game.id()], true);
        assert_eq!(report["source"], "catalog");
        assert_eq!(report["game_id"], game.id());
        assert!(report["evidence"].is_null());
        let goals = report["goals"].as_array().unwrap();
        assert_eq!(goals.len(), 9);
        for goal in goals {
            let expected = match goal["name"].as_str().unwrap() {
                "play" => cfg!(feature = "desktop"),
                "starter-search" => game != Game::Emerald,
                "export" => true,
                "hunt" | "odd-egg" | "habitat" | "campaign" | "rotate-lead" | "train-reserve" => {
                    game == Game::Crystal
                }
                other => panic!("Unknown {other}"),
            };
            assert_eq!(goal["supported"], expected);
            assert!(!goal["next_step"].as_str().unwrap().is_empty());
        }
    }
}

#[test]
fn wrong_edition_cannot_supply_an_event_or_imply_eligibility() {
    for (id, reason) in [
        ("crystal-en-1.0", "unknown_build"),
        ("gold-en", "unknown_build"),
        ("yellow-en-canonical", "unsupported_goal"),
    ] {
        let report = query(&["--game", id, "--goal", "odd-egg"], false);
        assert_eq!(report["reason"], reason);
        assert!(report["evidence"].is_null());
    }
    let report = query(&["--game", "crystal-en-1.1", "--goal", "odd-egg"], true);
    let event = &report["evidence"];
    assert_eq!(
        event["nominal"]["shiny_given_pichu"],
        json!({"numerator":1,"denominator":9})
    );
    assert_eq!(event["authorizes_input"], false);
    assert!(event["eligible_now"].is_null());
    assert!(event["receipt"].is_null());
    let summary = Command::new(env!("CARGO_BIN_EXE_pokebrute"))
        .args(["guide", "--game", "crystal-en-1.1", "--goal", "odd-egg"])
        .output()
        .unwrap();
    let text = String::from_utf8(summary.stdout).unwrap();
    for term in ["14/100", "1/100", "1/9", "availability unknown"] {
        assert!(text.contains(term));
    }
}

#[test]
fn unsupported_rom_and_invalid_requests_create_no_sessions() {
    let root = std::env::temp_dir().join(format!("guide-é-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let rom = root.join("copy.gbc");
    fs::write(&rom, b"no adapter").unwrap();
    let session = root.join("sessions");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_pokebrute"))
            .env("POKEBRUTE_SESSIONS", &session)
            .arg("guide")
            .args(args)
            .output()
            .unwrap()
    };
    let report = run(&["--rom", rom.to_str().unwrap(), "--json"]);
    assert_eq!(report.status.code(), Some(1));
    let v: Value = serde_json::from_slice(&report.stdout).unwrap();
    assert_eq!(v["reason"], "unknown_build");
    assert_eq!(v["source"], "rom");
    assert!(v["goals"].as_array().unwrap().is_empty());
    for args in [
        &["--game", "red-en", "--rom", rom.to_str().unwrap()][..],
        &["--goal", "unknown"],
        &[
            "--game",
            "crystal-en-1.1",
            "--goal",
            "habitat",
            "--dex",
            "231",
        ],
        &["--game", "red-en", "--map", "ROUTE_46"],
        &["--rom", "missing", "--goal", "habitat", "--dex", "252"],
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
    assert!(!session.exists());
    assert_eq!(fs::read(&rom).unwrap(), b"no adapter");
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "Requires private English Crystal 1.1 ROM"]
fn phanpy_in_route_46_grass_is_a_morning_candidate() {
    let path = std::env::var_os("POKEBRUTE_CRYSTAL_ROM")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".local/fixtures/crystal/crystal.gbc"));
    let report = query(
        &[
            "--rom",
            path.to_str().unwrap(),
            "--goal",
            "habitat",
            "--dex",
            "231",
            "--map",
            "ROUTE_46",
        ],
        true,
    );
    assert_eq!(report["source"], "rom");
    let evidence = &report["evidence"];
    assert_eq!(evidence["authorizes_input"], false);
    assert_eq!(evidence["species"], "Phanpy");
    assert_eq!(
        evidence["rows"],
        json!([{"time":"morning","map":"ROUTE_46","method":"Grass","base_level":2,"weight_percent":5}])
    );
}

#[test]
#[ignore = "Requires private English Crystal 1.1 ROM and native bridge"]
fn first_run_to_an_independently_reopened_route_29_save() {
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let root = std::env::temp_dir().join(format!("pokebrute-journey-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root);
    let rom = std::env::var("POKEBRUTE_CRYSTAL_ROM")
        .unwrap_or_else(|_| ".local/fixtures/crystal/crystal.gbc".into());
    let original = fs::read(&rom).unwrap();
    let sessions = scratch.0.join("sessions");
    let directory = sessions.to_str().unwrap();
    let call = |args: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_pokebrute"))
            .env("POKEBRUTE_SESSIONS", directory)
            .args(args)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{} failed: {}",
            args[0],
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap().trim().to_owned()
    };
    let report = |args: &[&str]| serde_json::from_str::<Value>(&call(args)).unwrap();
    assert_eq!(
        report(&["doctor", "--json"])["readiness"]["core"]["status"],
        "ready"
    );
    assert_eq!(call(&["help", "prepare"]), call(&["prepare", "--help"]));
    assert_eq!(
        report(&["guide", "--rom", &rom, "--goal", "hunt", "--json"])["supported"],
        true
    );
    let blank = call(&["prepare", "--rom", &rom, "--sessions", directory]);
    let reached = report(&["reach", "--session", &blank, "--until", "grass"]);
    assert_eq!(reached["map"], "ROUTE_29");
    assert_eq!(reached["saved"], true);
    let export = report(&["export", "--session", &blank]);
    let save = export["export"].as_str().unwrap();
    let bytes = fs::read(save).unwrap();
    let imported = call(&[
        "prepare",
        "--rom",
        &rom,
        "--save",
        save,
        "--sessions",
        directory,
    ]);
    assert_ne!(blank, imported);
    let stock = |folder: &str| {
        let mut value = report(&[
            "plan-prep",
            "--session",
            folder,
            "--saved",
            "--item",
            "POTION",
        ]);
        assert!(
            value
                .as_object_mut()
                .unwrap()
                .remove("source_revision")
                .is_some()
        );
        value
    };
    assert_eq!(stock(&blank), stock(&imported));
    assert_eq!(fs::read(&rom).unwrap(), original);
    assert_eq!(fs::read(save).unwrap(), bytes);
}
