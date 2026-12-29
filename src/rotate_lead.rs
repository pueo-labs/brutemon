use pokebrute::{
    Result, client::Client, game::Game, rotation, routine::WorkerDriver, runner, session,
};
use std::path::Path;

pub(crate) fn run(
    parent: &Path,
    id: &str,
    backend: &Path,
    slot: u8,
    species: &str,
    limits: Option<pokebrute::training::Limits>,
) -> Result<()> {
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
    let (end, report) = if let Some(limits) = limits {
        match pokebrute::training::run(&mut d, &start, slot, species, limits) {
            Ok((end, report)) => (end, Some(report)),
            Err(e) => {
                let stopped = d.checkpoint("training-stop")?;
                eprintln!(
                    "{}",
                    serde_json::json!({"session":branch,"checkpoint":stopped,"status":"stopped"})
                );
                c.stop()?;
                return Err(e);
            }
        }
    } else {
        (rotation::rotate(&mut d, &start, slot, species)?, None)
    };
    let checkpoint = d.checkpoint(if report.is_some() {
        "trained-reserve"
    } else {
        "rotated-lead"
    })?;
    c.stop()?;
    let mut c = Client::spawn_headless(&exe, &branch, backend)?;
    let mut d = WorkerDriver::start(&mut c)?;
    d.restore(&checkpoint)?;
    rotation::verify(&end, &runner::observe_checkpoint(&mut d)?)?;
    c.stop()?;
    let mut output = serde_json::json!({"session":branch,"checkpoint":checkpoint,"from_slot":slot,"party":end.party,"reopened":true});
    if let Some(report) = report {
        output["training"] = report;
    }
    println!("{output}");
    Ok(())
}
