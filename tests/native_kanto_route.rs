//! The public parser and path checks need no ROM or native bridge. Private
//! tests run the same CLI that players get, then cold boot each published
//! revision in a different session with only its SRAM.
use pokebrute::{
    Result,
    client::Client,
    game::Game,
    kanto_badge::MAX_FRAMES,
    observation::Scene,
    routine::{self, WorkerDriver},
    session,
    world_state::{PREFIX, Packet},
};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};
#[path = "support/scratch.rs"]
mod scratch;

const EXE: &str = env!("CARGO_BIN_EXE_pokebrute");
fn command() -> Command {
    let mut cmd = Command::new(EXE);
    cmd.arg("kanto-badge");
    cmd
}
#[test]
fn rejects_existing_games_and_bad_budgets_before_creating_anything() {
    let tmp = scratch::Scratch::new();
    let library = tmp.0.join("games");
    for (args, expected) in [
        (&[][..], "requires --new-game"),
        (&["--new-game", "--save", "backup"], "Unknown option"),
        (&["--new-game", "--session", "old"], "Unknown option"),
        (&["--new-game", "false"], "Unexpected argument"),
        (&["--new-game", "--new-game"], "Duplicate option"),
        (&["--new-game", "--frames", "0"], "Use --frames"),
        (&["--new-game", "--frames", "240001"], "Use --frames"),
        (&["--new-game", "--frames", "NaN"], "Use --frames"),
    ] {
        let output = command()
            .args(args)
            .arg("--rom")
            .arg(tmp.0.join("missing"))
            .arg("--sessions")
            .arg(&library)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected));
        assert!(!library.exists());
    }
}
#[test]
fn refuses_a_session_or_nested_path_as_a_library() -> Result<()> {
    let tmp = scratch::Scratch::new();
    let root = &tmp.0;
    fs::write(root.join("session.json"), b"existing")?;
    let check = |dir: &Path| -> Result<()> {
        let output = command()
            .args(["--new-game", "--rom"])
            .arg(root.join("missing"))
            .arg("--sessions")
            .arg(dir)
            .arg("--backend")
            .arg(EXE)
            .output()?;
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("outside any existing session"));
        Ok(())
    };
    check(root)?;
    check(&root.join("other/library"))?;
    #[cfg(unix)]
    {
        let alias = scratch::Scratch::new();
        std::os::unix::fs::symlink(root, alias.0.join("alias"))?;
        check(&alias.0.join("alias/lib"))?;
    }
    assert_eq!(fs::read_dir(root)?.count(), 1);
    Ok(())
}

fn pilot(game: Game, name: &str) -> Result<()> {
    let tmp = scratch::Scratch::new();
    let rom = env::var_os(format!("POKEBRUTE_{}_ROM", name.to_ascii_uppercase()))
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(".local/fixtures/{name}/{name}.gb"))
        });
    // Keep the original session under its own writer lock throughout.
    let source = session::prepare(&rom, None, &tmp.0)?;
    let guard = session::Session::open(&source)?;
    let library = tmp.0.join("games");
    let mut cmd = command();
    cmd.args(["--new-game", "--json", "--rom"])
        .arg(source.join("game.gb"))
        .arg("--sessions")
        .arg(&library)
        .arg("--backend")
        .arg(backend());
    if game == Game::Blue {
        cmd.arg("--world-stream");
    }
    let output = cmd.output()?;
    assert!(output.status.success(), "Kanto CLI failed for {game:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(report["game_id"], game.id());
    assert_eq!(report["boulder_badge"], true);
    let logs = std::str::from_utf8(&output.stderr)?;
    for event in [
        "parcel_collected",
        "parcel_delivered",
        "forest_trainer_won",
        "trained",
    ] {
        assert!(logs.contains(event));
    }
    let mut streamed = false;
    for row in logs.lines().filter_map(|line| line.strip_prefix(PREFIX)) {
        let packet: Packet = serde_json::from_str(row)?;
        assert_eq!(packet.cursor.game_id, game.id());
        assert!(!packet.authorizes_input);
        streamed = true;
    }
    assert_eq!(streamed, game == Game::Blue);
    let (recovery, frames, maps) = match game {
        Game::Blue => (Some("poison"), 114957, &[51, 1, 1, 2, 54][..]),
        Game::Red => (Some("trainer_loss"), 161327, &[51, 1, 1, 2, 54][..]),
        Game::Yellow => (None, 184887, &[51, 2, 56, 13, 2, 54][..]),
        _ => return Err("Unexpected game".into()),
    };
    assert_eq!(report["frames"], frames);
    assert!(frames <= MAX_FRAMES);
    assert_eq!(report["blackout"].as_str(), recovery);
    assert_eq!(
        report["balls_bought"],
        if game == Game::Yellow { 8 } else { 0 }
    );
    assert_eq!(report["cold_continues"], maps.len());
    assert!(report["training_wins"].as_u64().is_some_and(|w| w > 0));
    let id = report["session_id"].as_str().ok_or("Missing session ID")?;
    let dir = library.join(id);
    assert_eq!(dir.parent(), Some(library.as_path()));
    assert_eq!(fs::read_dir(&library)?.count(), 1);
    let stored = session::Session::open(&dir)?;
    assert_eq!(game, stored.game);
    assert!(stored.recovery().is_none());
    assert!(stored.manifest.source_save.is_none() && stored.manifest.parent.is_none());
    assert_eq!(stored.revision(), maps.len() as u64);
    assert_eq!(report["revision"], stored.revision());
    let mut trainer = None;
    for (i, map) in maps.iter().enumerate() {
        let bytes = stored.revision_save(i as u64 + 1)?;
        let summary = game.inspect_save(&bytes)?;
        let path = tmp.0.join(format!("{i}.sav"));
        session::write_new(&path, &bytes)?;
        let isolated = session::prepare(&rom, Some(&path), &tmp.0)?;
        let mut c = Client::spawn_headless(Path::new(EXE), &isolated, &backend())?;
        let mut d = WorkerDriver::start(&mut c)?;
        assert_eq!(d.game, game);
        let o = routine::continue_saved_game(&mut d, 8000)?;
        assert_eq!(o.scene, Scene::Overworld);
        assert_eq!(routine::position(&o).map(|p| p.0), Some(*map));
        let p = o.player.ok_or("Missing player")?;
        assert_eq!(p.badges, u8::from(i + 1 == maps.len()));
        assert!(*trainer.get_or_insert(p.trainer_id) == p.trainer_id);
        let live = o.party.ok_or("Missing party")?;
        assert_eq!(live.len(), summary.party.len());
        assert!(
            live.iter()
                .zip(&summary.party)
                .all(|(a, b)| a.species_index == b.species_index
                    && a.hp == b.hp
                    && a.max_hp == b.max_hp
                    && a.level == b.level
                    && a.dvs == b.dvs)
        );
        c.stop()?;
    }
    assert!(guard.rom == fs::read(source.join("game.gb"))?);
    assert!(guard.save == fs::read(source.join("working.sav"))?);
    assert_eq!(guard.revision(), 0);
    Ok(())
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

#[test]
#[ignore = "Requires the private Yellow ROM and trusted native bridge"]
fn yellow_parcel_recruit_and_boulder_badge() -> Result<()> {
    pilot(Game::Yellow, "yellow")
}
#[test]
#[ignore = "Requires the private Blue ROM and trusted native bridge"]
fn blue_parcel_recovery_and_boulder_badge() -> Result<()> {
    pilot(Game::Blue, "blue")
}
#[test]
#[ignore = "Requires the private Red ROM and trusted native bridge"]
fn red_parcel_recovery_and_boulder_badge() -> Result<()> {
    pilot(Game::Red, "red")
}

#[test]
fn unknown_rom_cannot_create_a_play_session() -> Result<()> {
    let tmp = scratch::Scratch::new();
    let rom = tmp.0.join("unknown.gb");
    let library = tmp.0.join("library");
    fs::write(&rom, b"no identity")?;
    let output = command()
        .args(["--new-game", "--rom"])
        .arg(&rom)
        .arg("--sessions")
        .arg(&library)
        .arg("--backend")
        .arg(EXE)
        .output()?;
    assert!(!output.status.success() && output.stdout.is_empty());
    assert!(!library.exists());
    assert_eq!(fs::read(&rom)?, b"no identity");
    Ok(())
}

#[test]
#[ignore = "Requires the private Blue ROM and trusted native bridge"]
fn cross_boot_limit_keeps_the_last_revision_without_claiming_the_badge() -> Result<()> {
    let tmp = scratch::Scratch::new();
    let rom = env::var_os("POKEBRUTE_BLUE_ROM")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/blue/blue.gb")
        });
    let output = command()
        .args(["--new-game", "--json", "--frames", "38000", "--rom"])
        .arg(&rom)
        .arg("--sessions")
        .arg(&tmp.0)
        .arg("--backend")
        .arg(backend())
        .output()?;
    assert!(!output.status.success() && output.stdout.is_empty());
    let logs = std::str::from_utf8(&output.stderr)?;
    assert!(logs.contains("Kanto frame limit reached"));
    assert!(logs.contains("Forest"));
    verify_first_blue_save(&tmp.0)
}

fn verify_first_blue_save(dir: &Path) -> Result<()> {
    let entries = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
    assert_eq!(entries.len(), 1);
    let stored = session::Session::open(&entries[0].path())?;
    assert!(stored.recovery().is_none());
    assert_eq!(stored.revision(), 1);
    let save = stored.revision_save(1)?;
    let plan = pokebrute::fast_finish::plan(Game::Blue, &save)?;
    assert_eq!(plan.context.kanto_badge_mask, Some(0));
    assert_eq!(plan.context.map, Some("VIRIDIAN_FOREST"));
    Ok(())
}

#[test]
#[ignore = "Requires the private Blue ROM and trusted native bridge"]
fn cancellation_after_a_save_preserves_only_the_first_stage() -> Result<()> {
    use pokebrute::kanto_badge::{Request, Stage, new_game};
    use std::sync::atomic::{AtomicBool, Ordering};
    static STOP: AtomicBool = AtomicBool::new(false);
    let tmp = scratch::Scratch::new();
    let rom = env::var_os("POKEBRUTE_BLUE_ROM")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/blue/blue.gb")
        });
    let request = Request {
        rom: &rom,
        sessions: &tmp.0,
        program: Path::new(EXE),
        backend: &backend(),
        frames: MAX_FRAMES,
        world: None,
        cancelled: || STOP.load(Ordering::Relaxed),
    };
    let result = new_game(request, |progress| {
        if progress.stage == Stage::Forest && progress.event == "starting" {
            STOP.store(true, Ordering::Relaxed);
        }
    });
    assert!(STOP.load(Ordering::Relaxed));
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Kanto run interrupted")
    );
    verify_first_blue_save(&tmp.0)
}
