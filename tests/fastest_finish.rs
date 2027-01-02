//! The CLI may observe the saved head, never initialize or recover a session.
use pokebrute::{
    Result,
    client::Client,
    game::{self, Game},
    observation::Scene,
    routine::{self, WorkerDriver},
    session,
};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

#[path = "support/scratch.rs"]
mod scratch;
use scratch::Scratch;

fn run(directory: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_brutemon"))
        .args(["fastest-finish", "--session"])
        .arg(directory)
        .args(args)
        .env_remove("POKEBRUTE_BACKEND")
        .output()
        .unwrap()
}

fn refused(directory: &Path, args: &[&str]) -> String {
    let out = run(directory, args);
    assert!(!out.status.success() && out.stdout.is_empty());
    String::from_utf8(out.stderr).unwrap()
}

#[test]
fn invalid_options_and_foreign_sessions_leave_no_files() {
    let root = Scratch::new();
    for args in [&["--save"][..], &["--language", "fr"], &["--world-stream"]] {
        let error = refused(&root.0, args);
        assert!(error.contains(args[0]));
    }
    assert!(refused(&root.0, &["--json", "--json"]).contains("Duplicate option"));
    assert!(fs::read_dir(&root.0).unwrap().next().is_none());
    fs::write(
        root.0.join("session.json"),
        br#"{"secret":"private-example"}"#,
    )
    .unwrap();
    let error = refused(&root.0, &["--json"]);
    assert!(!error.contains("private-example"));
    assert!(!error.contains(root.0.to_str().unwrap()));
    assert_eq!(fs::read_dir(&root.0).unwrap().count(), 1);
}

#[test]
fn existing_writer_lock_prevents_inspection_before_reading_manifest() {
    let root = Scratch::new();
    fs::write(root.0.join("session.json"), "{}").unwrap();
    let lock = fs::File::create_new(root.0.join("writer.lock")).unwrap();
    lock.try_lock().unwrap();
    assert!(refused(&root.0, &["--json"]).contains("Close the session"));
    lock.unlock().unwrap();
    assert!(!refused(&root.0, &["--json"]).contains("Close the session"));
    assert!(!root.0.join("revisions").exists());
}

fn backend() -> PathBuf {
    env::var_os("POKEBRUTE_BACKEND")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(if cfg!(windows) {
                    "build/native/Release"
                } else {
                    "build/native"
                })
                .join(format!(
                    "{}pokebrute_runtime{}",
                    env::consts::DLL_PREFIX,
                    env::consts::DLL_SUFFIX
                ))
        })
}

fn success(dir: &Path, args: &[&str]) -> Result<String> {
    let out = run(dir, args);
    assert!(out.status.success() && out.stderr.is_empty());
    Ok(String::from_utf8(out.stdout)?)
}

fn fixture(folder: &str, kind: &str, name: &str) -> PathBuf {
    env::var_os(format!("POKEBRUTE_{}_{kind}", folder.to_ascii_uppercase()))
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(".local/fixtures")
                .join(folder)
                .join(name)
        })
}

#[test]
#[ignore = "Requires private GB and GBC progress saves, exact games and trusted bridge"]
fn saved_plan_agrees_with_native_continue() -> Result<()> {
    for (game, folder, rom) in [
        (Game::Crystal, "crystal", "crystal.gbc"),
        (Game::Red, "red", "red.gb"),
        (Game::Blue, "blue", "blue.gb"),
        (Game::Yellow, "yellow", "yellow.gb"),
    ] {
        let scratch = Scratch::new();
        let save = fixture(folder, "SAVE", "progress.sav");
        let rom = fixture(folder, "ROM", rom);
        let source = fs::read(&save)?;
        let dir = session::prepare(&rom, Some(&save), &scratch.0)?;
        let json = success(&dir, &["--json"])?;
        let p: Value = serde_json::from_str(&json)?;
        assert!(p["game_id"] == game.id() && p["authorizes_input"] == false);
        assert!(!json.contains(dir.to_str().unwrap()));
        assert!(!json.contains(dir.file_name().unwrap().to_str().unwrap()));
        assert!(success(&dir, &[])?.contains("Hall of Fame"));
        assert!(success(&dir, &["--language", "ja"])?.contains("殿堂入り"));
        assert!(success(&dir, &["--json", "--language", "ja"])? == json);
        assert!(!dir.join("writer.lock").exists() && !dir.join("revisions").exists());
        assert!(fs::read(dir.join("working.sav"))? == game::cartridge_sram(&source)?);

        let mut client =
            Client::spawn_headless(Path::new(env!("CARGO_BIN_EXE_pokebrute")), &dir, &backend())?;
        let mut driver = WorkerDriver::start(&mut client)?;
        assert_eq!(driver.game, game);
        let seen = routine::continue_saved_game(&mut driver, 8000)?;
        assert_eq!(seen.scene, Scene::Overworld);
        let context = &p["context"];
        let map = seen
            .location
            .and_then(|place| place.map)
            .ok_or("Missing live map")?;
        assert!(context["map"] == map);
        let player = seen.player.ok_or("Missing live badges")?;
        if game == Game::Crystal {
            let story = seen.story_facts.ok_or("Missing live story")?;
            assert!(context["johto_badge_mask"] == player.badges);
            assert!(
                context["kanto_badge_mask"] == story.kanto_badges.ok_or("Missing Kanto badges")?
            );
            assert!(
                context["hall_of_fame"]
                    == story
                        .flag("entered_hall_of_fame")
                        .ok_or("Missing Hall of Fame flag")?
            );
            let potions = seen
                .pockets
                .and_then(|bag| bag.item_count(game::crystal_care::ITEM_POTION))
                .ok_or("Missing live pocket")?;
            assert!(context["potions"] == potions);
        } else {
            assert!(context["kanto_badge_mask"] == player.badges);
        }
        let team = p["team"].as_array().ok_or("Missing projected team")?;
        let party = seen.party.ok_or("Missing live party")?;
        assert_eq!(team.len(), party.iter().filter(|m| !m.egg).count());
        for saved in team {
            let slot = saved["slot"].as_u64().ok_or("Missing slot")? as usize;
            let member = &party[slot - 1];
            assert!(!member.egg && saved["species_index"] == member.species_index);
            assert!(
                saved["hp"] == member.hp
                    && saved["max_hp"] == member.max_hp
                    && saved["level"] == member.level
            );
            let moves = saved["moves"].as_array().ok_or("Missing saved moves")?;
            assert_eq!(
                moves.len(),
                member.moves.ids.iter().filter(|&&id| id != 0).count()
            );
            for (i, mv) in moves.iter().enumerate() {
                assert!(mv["id"] == member.moves.ids[i] && mv["pp"] == member.moves.pp[i]);
            }
        }
        assert!(refused(&dir, &["--json"]).contains("Close the session"));
        client.stop()?;
        assert!(fs::read(&save)? == source);
    }
    Ok(())
}

#[test]
#[ignore = "Requires private Yellow ROM and progress save"]
fn verified_revision_wins_over_blank_baseline_and_never_falls_back() -> Result<()> {
    let scratch = Scratch::new();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/yellow");
    let rom = env::var_os("POKEBRUTE_YELLOW_ROM")
        .map(PathBuf::from)
        .unwrap_or_else(|| fixtures.join("yellow.gb"));
    let save = env::var_os("POKEBRUTE_YELLOW_SAVE")
        .map(PathBuf::from)
        .unwrap_or_else(|| fixtures.join("progress.sav"));
    let dir = session::prepare(&rom, None, &scratch.0)?;
    assert!(refused(&dir, &["--json"]).contains("No saved progress"));
    // Publish an unmodified fixture through the store, on the test copy only.
    let bytes = fs::read(&save)?;
    let revision = session::Session::open(&dir)?.persist(game::cartridge_sram(&bytes)?)?;
    assert_eq!(revision, 1);
    let revisions = dir.join("revisions");
    let published = revisions.join("revision-00000000000000000001");
    let receipt = fs::read(published.join("receipt.json"))?;
    let plan = success(&dir, &["--json"])?;
    assert!(fs::read(published.join("receipt.json"))? == receipt);
    assert!(fs::read(published.join("save.sav"))? == game::cartridge_sram(&bytes)?);
    let pending = revisions.join(".pending-example");
    fs::create_dir(&pending)?;
    refused(&dir, &["--json"]);
    assert!(pending.is_dir());
    fs::remove_dir(&pending)?;
    assert!(success(&dir, &["--json"])? == plan);
    let broken = revisions.join("revision-00000000000000000002");
    fs::create_dir(&broken)?;
    refused(&dir, &["--json"]);
    assert!(!dir.join("recovery-acknowledged.json").exists());
    assert!(fs::read_dir(&broken)?.next().is_none());
    assert!(fs::read(&save)? == bytes);
    Ok(())
}

#[derive(PartialEq)]
struct GbaReading {
    place: game::leafgreen::Place,
    badges: u8,
    cleared: bool,
    party: Vec<game::gen3::Gen3PartyDetail>,
}

// The live pointers and paired samples are independent of the flash slot
// reconstruction. Compare ordinary overworld control only.
fn read_gba(driver: &WorkerDriver<'_>) -> Option<GbaReading> {
    let (place, badges, cleared, party) = match driver.game {
        Game::LeafGreen => {
            let live = game::leafgreen_live::decode_leafgreen_snapshot(driver.memory())?;
            if !live.control || !live.in_overworld {
                return None;
            }
            (live.place, live.badges, live.game_cleared, live.party)
        }
        Game::Emerald => {
            let live = game::emerald_live::decode_emerald_snapshot(driver.memory())?;
            if !live.control || !live.in_overworld {
                return None;
            }
            (live.place, live.badges, live.game_cleared, live.party)
        }
        _ => return None,
    };
    Some(GbaReading {
        place: place?,
        badges: badges?,
        cleared: cleared?,
        party: party?,
    })
}

fn continue_gba(driver: &mut WorkerDriver<'_>) -> Result<GbaReading> {
    use pokebrute::protocol::Segment;
    let (limit, accept) = if driver.game == Game::LeafGreen {
        (80, 20)
    } else {
        (60, 25)
    };
    for i in 0..limit {
        driver.play(&[
            Segment {
                keys: if i < accept { 1 } else { 2 },
                frames: 4,
            },
            Segment {
                keys: 0,
                frames: 24,
            },
        ])?;
        if let Some(first) = read_gba(driver) {
            driver.play(&[Segment { keys: 0, frames: 4 }])?;
            if read_gba(driver).as_ref() == Some(&first) {
                return Ok(first);
            }
        }
    }
    Err("No stable GBA Continue observation".into())
}

#[test]
#[ignore = "Requires private LeafGreen 1.0 and Emerald 1.0 progress saves, exact games and trusted bridge"]
fn gba_progress_agrees_with_native_continue() -> Result<()> {
    for (game, folder, rom) in [
        (Game::LeafGreen, "leafgreen", "leafgreen.gba"),
        (Game::Emerald, "emerald", "emerald.gba"),
    ] {
        let scratch = Scratch::new();
        let save = fixture(folder, "SAVE", "progress.sav");
        let source = fs::read(&save)?;
        let dir = session::prepare(&fixture(folder, "ROM", rom), Some(&save), &scratch.0)?;
        let p: Value = serde_json::from_str(&success(&dir, &["--json"])?)?;
        let jp = success(&dir, &["--language", "ja"])?;
        let leaf = game == Game::LeafGreen;
        assert!(jp.contains(if leaf {
            "カントーのバッジ"
        } else {
            "ホウエンのバッジ"
        }));
        assert!(jp.contains("セーブしたマップと座標"));
        assert!(!dir.join("writer.lock").exists());
        let mut client =
            Client::spawn_headless(Path::new(env!("CARGO_BIN_EXE_pokebrute")), &dir, &backend())?;
        let mut driver = WorkerDriver::start(&mut client)?;
        assert_eq!(driver.game, game);
        let live = continue_gba(&mut driver)?;
        let context = &p["context"];
        let position = &context["saved_position"];
        assert!(position["group"] == live.place.map.0 && position["map_id"] == live.place.map.1);
        assert!(position["x"] == live.place.x && position["y"] == live.place.y);
        assert!(
            context[if leaf {
                "kanto_badge_mask"
            } else {
                "hoenn_badge_mask"
            }] == live.badges
        );
        assert!(context["hall_of_fame"] == live.cleared);
        let team = p["team"].as_array().ok_or("Missing GBA team")?;
        assert!(!team.is_empty());
        assert_eq!(
            team.len(),
            live.party.iter().filter(|d| !d.member.egg).count()
        );
        for saved in team {
            let slot = saved["slot"].as_u64().ok_or("Missing GBA party slot")? as usize;
            let d = &live.party[slot - 1];
            assert!(!d.member.egg && saved["species_index"] == d.member.species_index);
            assert!(
                saved["level"] == d.member.level
                    && saved["hp"] == d.member.hp
                    && saved["max_hp"] == d.member.max_hp
            );
            let moves = saved["moves"].as_array().ok_or("Missing GBA moves")?;
            assert_eq!(moves.len(), d.moves.iter().filter(|&&id| id != 0).count());
            for (i, mv) in moves.iter().enumerate() {
                assert!(mv["id"] == d.moves[i] && mv["pp"] == d.pp[i]);
            }
        }
        client.stop()?;
        assert!(fs::read(&save)? == source);
    }
    Ok(())
}

#[test]
#[ignore = "Requires a private Yellow image and a saved game"]
fn checkpoint_bytes_need_a_publication_even_when_valid() -> Result<()> {
    let scratch = Scratch::new();
    let rom = fixture("yellow", "ROM", "yellow.gb");
    let path = fixture("yellow", "SAVE", "progress.sav");
    let bytes = fs::read(&path)?;
    let sram = game::cartridge_sram(&bytes)?;
    let parent = session::prepare(&rom, Some(&path), &scratch.0)?;
    let platform = game::Platform::GameBoy;
    let mut state = vec![0; platform.state_bytes()];
    state[..4].copy_from_slice(&platform.state_magic().to_le_bytes());
    state[8] = 0x80;
    let valid = game::make_valid_yellow_save();
    let id = session::Session::open(&parent)?.checkpoint("test", 10, "trial", &state, &valid)?;
    let (branch, _) = session::branch(&parent, &id, &scratch.0)?;
    assert!(Game::Yellow.inspect_save(&valid).is_ok());
    refused(&branch, &["--json"]);
    let expected = success(&parent, &["--json"])?;
    assert_eq!(session::Session::open(&branch)?.persist(sram)?, 1);
    assert_eq!(success(&branch, &["--json"])?, expected);
    assert!(fs::read(&path)? == bytes);
    Ok(())
}
