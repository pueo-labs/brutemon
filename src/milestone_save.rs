//! Turn a playable Crystal checkpoint into an independently bootable save.
//! Never publish the SRAM embedded in a checkpoint as a new milestone.
use pokebrute::{
    Result,
    client::Client,
    game::{self, Game},
    hunt::TeamProof,
    observation::{Observation, SCHEMA_VERSION, Scene},
    routine::{WorkerDriver, continue_saved_game},
    runner, session,
};
use std::path::Path;

fn check(obs: &Observation) -> Result<()> {
    if obs.game_id != Game::Crystal.id()
        || obs.schema_version != SCHEMA_VERSION
        || obs.scene != Scene::Overworld
        || obs.battle.is_some()
        || ["battle", "player", "location", "party"]
            .iter()
            .any(|k| obs.unknown.contains_key(*k))
        || obs.location.as_ref().and_then(|l| l.map_group).is_none()
        || !obs
            .story_facts
            .as_ref()
            .is_some_and(|f| f.johto_badges.is_some() && f.kanto_badges.is_some())
    {
        return Err("Expected a readable Crystal overworld, location and badges".into());
    }
    TeamProof::read(obs)?;
    Ok(())
}

fn compare(before: &Observation, after: &Observation, step: &str) -> Result<()> {
    check(after)?;
    let a = before
        .story_facts
        .as_ref()
        .ok_or("Missing original badges")?;
    let b = after.story_facts.as_ref().ok_or("Missing current badges")?;
    let changed = if before.player != after.player {
        "Trainer or money"
    } else if before.location != after.location {
        "Map or position"
    } else if before.party != after.party {
        "Ordered party"
    } else if a.johto_badges != b.johto_badges || a.kanto_badges != b.kanto_badges {
        "Badges"
    } else {
        return Ok(());
    };
    Err(format!("{changed} changed {step}. No milestone exported").into())
}

pub(crate) fn run(parent: &Path, id: &str, backend: &Path) -> Result<()> {
    let parent = session::require_session(parent)?;
    let source = session::Session::open(&parent)?;
    if source.game != Game::Crystal || source.recovery().is_some() {
        return Err("Choose an English Crystal 1.1 session without pending recovery".into());
    }
    let root = parent
        .parent()
        .ok_or("Session has no containing directory")?;
    let (branch, copy) = session::branch(&parent, id, root)?;
    drop(source);
    eprintln!(
        "Milestone branch {}",
        pokebrute::printable::printable(&branch.display().to_string())
    );
    let exe = std::env::current_exe()?;
    let (before, revision) = {
        let mut client = Client::spawn_headless(&exe, &branch, backend)?;
        let mut driver = WorkerDriver::start(&mut client)?;
        driver.restore(&copy)?;
        let before = runner::observe_checkpoint(&mut driver)?;
        check(&before)?;
        let initial = driver.flush()?;
        let settled = pokebrute::routine::settle(&mut driver, 2000)?;
        compare(&before, &settled, "while settling the checkpoint")?;
        if settled.frame <= before.frame {
            return Err("Stale milestone observation".into());
        }
        let saved = pokebrute::search::save_from_overworld(&mut driver, settled)?;
        compare(&before, &saved, "during the in-game save")?;
        let revision = driver.flush()?;
        if revision <= initial {
            return Err("No new in-game save was published".into());
        }
        client.stop()?;
        (before, revision)
    };
    {
        let mut client = Client::spawn_headless(&exe, &branch, backend)?;
        let mut driver = WorkerDriver::start(&mut client)?;
        let fresh = continue_saved_game(&mut driver, 8000)?;
        compare(&before, &fresh, "after a fresh Continue")?;
        client.stop()?;
    }
    let saved = session::Session::open(&branch)?;
    if saved.recovery().is_some()
        || saved.revision() != revision
        || saved.newest_save() != saved.save
    {
        return Err("Saved revision changed during reboot".into());
    }
    let path = saved.export_revision(revision)?;
    let receipt: serde_json::Value = game::read_json(
        &path.with_file_name("receipt.json"),
        65536,
        "export receipt",
    )?;
    let report = serde_json::json!({
        "branch":branch,"source_checkpoint":id,"checkpoint":copy,
        "revision":revision,"trainer_id":TeamProof::read(&before)?.trainer(),
        "location":before.location,"fresh_boot_verified":true,"export":path,"receipt":receipt
    });
    crate::write_out(format_args!("{report}"))
}
