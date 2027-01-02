//! The guide works before any session, installation probe or game input.
#[path = "support/scratch.rs"]
mod scratch;
use scratch::Scratch;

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
        assert_eq!(goals.len(), 13);
        for goal in goals {
            let expected = match goal["name"].as_str().unwrap() {
                "play" => cfg!(feature = "desktop"),
                "starter-search" => game != Game::Emerald,
                "export" | "party-goal" => true,
                "grind" | "travel" => matches!(game, Game::Red | Game::Blue | Game::Yellow),
                "route-checks" => matches!(game, Game::Red | Game::Blue | Game::Crystal),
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
        ("crystal-en-1.0", "unsupported_revision"),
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

#[test]
fn route_checks_keep_claims_on_the_reviewed_build_and_never_grant_input() {
    for game in [Game::Red, Game::Blue, Game::Crystal] {
        let report = query(&["--game", game.id(), "--goal", "route-checks"], true);
        let packet = &report["evidence"];
        assert_eq!(packet["game_id"], game.id());
        assert_eq!(packet["rom_sha256"], game.rom_sha256());
        assert_eq!(packet["authorizes_input"], false);
        assert!(packet["eligible_now"].is_null());
        assert!(packet["receipt"].is_null());
        let checks = packet["checks"].as_array().unwrap();
        assert_eq!(checks.len(), 2);
        let source = &packet["source"];
        let revision = source["revision"].as_str().unwrap();
        assert_eq!(revision.len(), 40);
        for check in checks {
            let locators = check["locators"].as_array().unwrap();
            assert!(!locators.is_empty());
            for locator in locators {
                assert!(
                    locator
                        .as_str()
                        .unwrap()
                        .contains(&format!("/blob/{revision}/"))
                );
            }
        }
        assert_eq!(checks[0]["state"], "documented");
        let text = Command::new(env!("CARGO_BIN_EXE_pokebrute"))
            .args(["guide", "--game", game.id(), "--goal", "route-checks"])
            .output()
            .unwrap();
        assert!(text.status.success());
        let text = String::from_utf8(text.stdout).unwrap();
        assert!(text.contains("eligibility unknown"));
        assert!(!text.contains("nominal"));
        if game == Game::Crystal {
            let week = &packet["week"];
            assert_eq!(week["eligible_now"], Value::Null);
            assert_eq!(week["authorizes_input"], false);
            assert_eq!(week["calendar"].as_array().unwrap().len(), 7);
            let friday = &week["calendar"][5];
            assert_eq!(friday["weekday"], "friday");
            assert_eq!(friday["days_until"]["union_cave_lapras"], 0);
            assert_eq!(friday["days_until"]["bug_catching_contest"], 1);
            assert_eq!(checks[0]["map"], "ROUTE_29");
            assert_eq!(
                checks[0]["requires"],
                json!({"weekday":"Tuesday","badge":"Zephyr","gift_unclaimed":true,"can_receive_item":true})
            );
            assert_eq!(checks[1]["id"], "virtual_console_celebi");
            assert_eq!(checks[1]["state"], "unavailable");
            assert!(text.contains("3DS") && text.contains("Zephyr"));
        } else {
            assert_eq!(checks[0]["map"], "ROUTE_1");
            assert_eq!(
                checks[0]["levels"],
                json!({"Pidgey":[2,3,4,5],"Rattata":[2,3,4]})
            );
            assert_eq!(checks[0]["table"]["checked_against_rom"], false);
            assert_eq!(checks[1]["id"], "bills_secret_garden");
            assert_eq!(checks[1]["state"], "unverified");
            assert!(text.contains("Pidgey") && text.contains("rumor"));
        }
    }
    for id in [
        Game::Yellow.id(),
        Game::LeafGreen.id(),
        Game::Emerald.id(),
        "crystal-en-vc",
        "red-jp",
    ] {
        let report = query(&["--game", id, "--goal", "route-checks"], false);
        assert!(report["evidence"].is_null());
        assert_eq!(
            report["reason"],
            if Game::from_id(id).is_some() {
                "unsupported_goal"
            } else {
                "unknown_build"
            }
        );
    }
}

#[test]
#[ignore = "Requires private English Red and Blue ROMs"]
fn route_checks_corroborate_each_reviewed_route_1_table() {
    for (game, path) in [
        (Game::Red, ".local/fixtures/red/red.gb"),
        (Game::Blue, ".local/fixtures/blue/blue.gb"),
    ] {
        let key = format!("POKEBRUTE_{}_ROM", game.name().to_uppercase());
        let rom = std::env::var(key).unwrap_or_else(|_| path.into());
        let report = query(&["--rom", &rom, "--goal", "route-checks"], true);
        assert_eq!(report["source"], "rom");
        assert_eq!(report["game_id"], game.id());
        let mut expected = query(&["--game", game.id(), "--goal", "route-checks"], true);
        expected["evidence"]["checks"][0]["table"]["checked_against_rom"] = json!(true);
        assert_eq!(report["evidence"], expected["evidence"]);
    }
}

#[test]
fn planned_classics_never_offer_goals_or_adapter_ids() {
    for id in [
        "gold-en",
        "silver-en",
        "firered-en-1.1",
        "leafgreen-en-1.1",
        "ruby-en-1.2",
        "sapphire-en-1.2",
    ] {
        let r = query(&["--game", id, "--goal", "campaign"], false);
        assert_eq!(r["planned_build"]["id"], id);
        assert_eq!(r["source"], "catalog");
        assert!(r["game_id"].is_null());
        assert_eq!(r["goals"], json!([]));
        assert!(r["evidence"].is_null());
        assert!(!r["known_ids"].as_array().unwrap().contains(&json!(id)));
    }
    assert!(query(&["--game", "ruby-en-1.1"], false)["planned_build"].is_null());
    for game in Game::ALL {
        let r = query(&["--game", game.id()], true);
        assert!(r["campaign_next_check"].is_string());
        assert!(r.get("planned_build").is_none());
    }
}

#[test]
fn planned_build_checks_are_bilingual_and_keep_save_access_blocked() {
    for (id, issue, storage, observation, postgame) in [
        ("gold-en", 320, "rtc_day_rollover", "breeding", "kanto"),
        ("silver-en", 320, "backup_recovery", "breeding", "red"),
        (
            "firered-en-1.1",
            321,
            "section_checksums",
            "starter_ivs",
            "sevii_islands",
        ),
        (
            "leafgreen-en-1.1",
            321,
            "flash_slot_recovery",
            "starter_personality",
            "sevii_islands",
        ),
        (
            "ruby-en-1.2",
            322,
            "rtc_continuity",
            "double_battles",
            "battle_tower",
        ),
        (
            "sapphire-en-1.2",
            322,
            "flash_slot_recovery",
            "team_events",
            "battle_tower",
        ),
    ] {
        let english = query(&["--game", id, "--goal", "play"], false);
        let mut japanese = query(&["--game", id, "--goal", "play", "--language", "ja"], false);
        let planned = &english["planned_build"];
        let checks = &planned["qualification"];
        assert_eq!(checks["issue"], issue);
        assert_eq!(checks["identity"], "catalog_only");
        assert_eq!(checks["authorizes_input"], false);
        assert_eq!(checks["save_access"], false);
        assert_eq!(english["next_step"], planned["next_check"]);
        assert!(planned.get("digest").is_none());
        for (group, check) in [
            ("storage", storage),
            ("observation", observation),
            ("campaign", "independent_replay"),
            ("postgame", postgame),
        ] {
            assert!(
                checks["pending"][group]
                    .as_array()
                    .unwrap()
                    .contains(&json!(check))
            );
        }
        let summary = japanese
            .as_object_mut()
            .unwrap()
            .remove("summary_ja")
            .unwrap();
        let hint = planned["next_check_ja"].as_str().unwrap();
        assert!(!hint.is_ascii());
        assert!(summary.as_str().unwrap().contains(hint));
        assert_eq!(english, japanese);
    }
}

#[test]
#[ignore = "Requires POKEBRUTE_PLANNED_ROMS containing six private ROMs named by catalog ID"]
fn planned_roms_match_only_exact_images_and_cannot_be_prepared() {
    let dir = PathBuf::from(std::env::var_os("POKEBRUTE_PLANNED_ROMS").unwrap());
    let dir_guard = Scratch::new();
    let root = &dir_guard.0;
    let scratch = root.join("unrelated.gb");
    let sessions = root.join("sessions");
    for id in [
        "gold-en",
        "silver-en",
        "firered-en-1.1",
        "leafgreen-en-1.1",
        "ruby-en-1.2",
        "sapphire-en-1.2",
    ] {
        let mut bytes = fs::read(dir.join(format!("{id}.rom"))).unwrap();
        for variant in ["exact", "altered", "truncated"] {
            let exact = variant == "exact";
            match variant {
                "altered" => bytes[0] ^= 1,
                "truncated" => {
                    bytes[0] ^= 1;
                    bytes.pop();
                }
                _ => {}
            }
            fs::write(&scratch, &bytes).unwrap();
            let report = query(&["--rom", scratch.to_str().unwrap()], false);
            assert_eq!(report["source"], "rom");
            assert!(report["game_id"].is_null());
            assert_eq!(report["planned_build"]["id"].as_str(), exact.then_some(id));
            if exact {
                let mut planned = query(&["--game", id], false)["planned_build"].take();
                planned["qualification"]["identity"] = json!("exact_rom_match");
                assert_eq!(report["planned_build"], planned);
                assert_eq!(report["goals"], json!([]));
                assert!(report["evidence"].is_null());
            } else {
                assert!(report.get("planned_build").is_none());
            }
            let result = Command::new(env!("CARGO_BIN_EXE_brutemon"))
                .args(["prepare", "--rom"])
                .arg(&scratch)
                .arg("--sessions")
                .arg(&sessions)
                .output()
                .unwrap();
            assert!(!result.status.success());
            assert!(String::from_utf8_lossy(&result.stderr).contains("Unsupported ROM"));
            assert!(!sessions.exists() || fs::read_dir(&sessions).unwrap().next().is_none());
        }
    }
}

#[test]
fn guide_language_never_changes_admission_or_evidence() {
    for (id, ok) in [
        ("crystal-en-1.1", true),
        ("green-ja", false),
        ("gold-en", false),
        ("unknown", false),
    ] {
        let english = query(&["--game", id], ok);
        let mut japanese = query(&["--game", id, "--language", "ja"], ok);
        let summary = japanese
            .as_object_mut()
            .unwrap()
            .remove("summary_ja")
            .unwrap();
        assert!(summary.as_str().unwrap().contains("セーブ"));
        assert_eq!(english, japanese);
    }
}

#[test]
fn discovery_distinguishes_a_family_a_revision_and_an_actual_file() {
    let family = query(&["--game", "green-ja"], false);
    assert_eq!(
        family["reference_ids"],
        json!(["green-ja-1.0", "green-ja-1.1"])
    );
    assert!(family.get("reference_build").is_none());
    for (id, lang, market, key, trust) in [
        (
            "green-ja-1.0",
            "ja",
            "Japan",
            "DMG-APBJ-0",
            "unverified_reference",
        ),
        (
            "green-ja-1.1",
            "ja",
            "Japan",
            "DMG-APBJ-1",
            "upstream_verified_sha256",
        ),
        (
            "crystal-en-au-1.0",
            "en",
            "Australia",
            "CGB-BYTU-0",
            "upstream_verified_sha256",
        ),
        (
            "ruby-en-1.1",
            "en",
            "USA, Europe",
            "AGB-AXVE-1",
            "upstream_verified_sha256",
        ),
    ] {
        let r = query(&["--game", id, "--language", "ja", "--goal", "play"], false);
        let b = &r["reference_build"];
        assert_eq!(r["reason"], "unsupported_revision");
        assert_eq!(b["identity"], "catalog_only");
        assert_eq!(b["id"], id);
        assert_eq!(b["game_language"], lang);
        assert_eq!(b["market"], market);
        assert_eq!(b["trust"], trust);
        assert_eq!(b["source_key"], key);
        assert!(
            b["source"]
                .as_str()
                .unwrap()
                .ends_with("/config/games.json")
        );
        assert_eq!(b["authorizes_input"], false);
        assert_eq!(b["save_access"], false);
        assert!(b.get("digest").is_none());
        assert!(r["game_id"].is_null() && r["evidence"].is_null());
        assert_eq!(r["goals"], json!([]));
        assert!(
            r["summary_ja"].as_str().unwrap().contains("未確認")
                || r["summary_ja"]
                    .as_str()
                    .unwrap()
                    .contains("照合していません")
        );
    }
    // A plausible name, header and size confer no identity.
    let dir = Scratch::new();
    let file = dir.0.join("crystal-ja-1.0.gbc");
    let mut bytes = vec![0u8; 2 * 1024 * 1024];
    bytes[0x13f..0x143].copy_from_slice(b"BXTJ");
    fs::write(&file, bytes).unwrap();
    let unknown = query(&["--rom", file.to_str().unwrap()], false);
    assert_eq!(unknown["reason"], "unknown_build");
    assert!(unknown.get("reference_build").is_none());
}

#[test]
#[ignore = "Requires a private cartridge copy for one verified reference revision"]
fn reference_file_remains_unsupported() {
    let path = std::env::var("POKEBRUTE_REFERENCE_ROM").unwrap();
    let id = std::env::var("POKEBRUTE_REFERENCE_ID").unwrap();
    let r = query(&["--rom", &path, "--goal", "play"], false);
    let b = &r["reference_build"];
    assert_eq!(b["id"], id);
    assert_eq!(b["identity"], "exact_rom_match");
    assert!(r["game_id"].is_null() && r["evidence"].is_null());
    assert_eq!(r["goals"], json!([]));
    assert!(!r.to_string().contains(&path));
}
