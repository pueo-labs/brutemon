use pokebrute::{
    Result, client::Client, game::Game, rotation, routine::WorkerDriver, runner, session,
};
use std::path::Path;

pub(crate) fn run(parent: &Path, id: &str, backend: &Path, slot: u8, species: &str) -> Result<()> {
    let parent = session::require_session(parent)?;
    let source = session::Session::open(&parent)?;
    if source.game != Game::Crystal || source.recovery().is_some() || !(2..=6).contains(&slot) {
        return Err("Choose a healthy Crystal session and reserve slot 2 through 6".into());
    }
    let root = parent.parent().ok_or("Missing session parent")?;
    let (branch, copy) = session::branch(&parent, id, root)?;
    drop(source);
    eprintln!(
        "Rotation branch {}",
        pokebrute::printable::printable(&branch.display().to_string())
    );
    let exe = std::env::current_exe()?;
    let mut c = Client::spawn_headless(&exe, &branch, backend)?;
    let mut d = WorkerDriver::start(&mut c)?;
    d.restore(&copy)?;
    let start = runner::observe_checkpoint(&mut d)?;
    let end = rotation::rotate(&mut d, &start, slot, species)?;
    let checkpoint = d.checkpoint("rotated-lead")?;
    c.stop()?;
    let mut c = Client::spawn_headless(&exe, &branch, backend)?;
    let mut d = WorkerDriver::start(&mut c)?;
    d.restore(&checkpoint)?;
    rotation::verify(&end, &runner::observe_checkpoint(&mut d)?)?;
    c.stop()?;
    println!(
        "{}",
        serde_json::json!({"session":branch,"checkpoint":checkpoint,"from_slot":slot,"party":end.party,"reopened":true})
    );
    Ok(())
}
