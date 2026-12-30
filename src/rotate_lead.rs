use pokebrute::{
    Result,
    client::Client,
    game::Game,
    rotation,
    routine::{Driver, WorkerDriver},
    runner, session, training,
};
use serde_json::{Value, json};
use std::path::Path;

fn validate(limits: training::Limits, trips: u8) -> Result<()> {
    if !(1..=5).contains(&trips)
        || !(1..=60000).contains(&limits.budget)
        || !(1..=100).contains(&limits.level_cap)
        || limits.delay > 600
    {
        return Err(
            "Need 1 to 5 trips, 1 to 60000 frames, level cap 1 to 100 and delay 0 to 600".into(),
        );
    }
    Ok(())
}

pub(crate) fn run(
    parent: &Path,
    id: &str,
    backend: &Path,
    slot: u8,
    species: &str,
    series: Option<(training::Limits, u8)>,
) -> Result<()> {
    if let Some((limits, trips)) = series {
        validate(limits, trips)?;
    }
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
    let spawn = || Client::spawn_headless(&exe, &branch, backend);
    let mut c = spawn()?;
    let mut d = WorkerDriver::start(&mut c)?;
    d.restore(&copy)?;
    let mut start = runner::observe_checkpoint(&mut d)?;
    let mut trips = Vec::<Value>::new();
    let mut frames = 0;
    let mut verified = None;
    loop {
        let (end, report) = if let Some((limits, count)) = series {
            let begin = d.frames();
            let trip = training::run(
                &mut d,
                &start,
                slot,
                species,
                training::Limits {
                    budget: limits.budget - frames,
                    ..limits
                },
            );
            frames += d.frames() - begin;
            match trip {
                Ok((end, report)) => (end, Some(report)),
                Err(e) => {
                    let stopped = d.checkpoint("training-stop").map_err(|checkpoint_error| {
                        format!("{e}. Could not checkpoint the interruption: {checkpoint_error}")
                    })?;
                    eprintln!(
                        "{}",
                        json!({"session":branch,"checkpoint":stopped,"status":"stopped",
                        "last_verified_checkpoint":verified,"trips":trips,"requested_trips":count,
                        "frames":frames,"budget":limits.budget,"reason":e.to_string()})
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
        c = spawn()?;
        d = WorkerDriver::start(&mut c)?;
        d.restore(&checkpoint)?;
        start = runner::observe_checkpoint(&mut d)?;
        rotation::verify(&end, &start)?;
        let mut output = json!({"session":branch,"checkpoint":checkpoint,"from_slot":slot,"party":start.party,"reopened":true});
        if let (Some(mut report), Some((limits, count))) = (report, series) {
            let level = start
                .party
                .as_ref()
                .and_then(|team| team.get(usize::from(slot - 1)))
                .ok_or("Missing reopened reserve")?
                .level;
            output["training"] = report.clone();
            report["checkpoint"] = json!(checkpoint);
            trips.push(report);
            eprintln!("Verified training trip {} at {checkpoint}", trips.len());
            if level < limits.level_cap && trips.len() < usize::from(count) {
                verified = Some(checkpoint);
                if frames < limits.budget {
                    continue;
                }
                c.stop()?;
                eprintln!(
                    "{}",
                    json!({"session":branch,"checkpoint":verified,"status":"stopped",
                    "last_verified_checkpoint":verified,"trips":trips,"requested_trips":count,
                    "frames":frames,"budget":limits.budget,"reason":"Frame budget exceeded"})
                );
                return Err("Frame budget exceeded".into());
            }
            output["frames"] = json!(frames);
            output["budget"] = json!(limits.budget);
            output["requested_trips"] = json!(count);
            output["trips"] = json!(trips);
            output["stop_reason"] = json!(if level == limits.level_cap {
                "level_cap"
            } else {
                "trip_limit"
            });
        }
        c.stop()?;
        println!("{output}");
        return Ok(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn series_limits_are_checked_before_branching() {
        let base = training::Limits {
            level_cap: 100,
            delay: 600,
            budget: 60000,
        };
        assert!(validate(base, 5).is_ok());
        for count in [0, 6] {
            assert!(validate(base, count).is_err());
        }
        for bad in [
            training::Limits { delay: 601, ..base },
            training::Limits { budget: 0, ..base },
            training::Limits {
                budget: 60001,
                ..base
            },
            training::Limits {
                level_cap: 101,
                ..base
            },
        ] {
            assert!(validate(bad, 1).is_err());
        }
    }
}
