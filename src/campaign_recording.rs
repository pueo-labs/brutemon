//! A single power-on from a Crystal shrine save through the Hall revision.
use crate::{find::Bridge, runtime::Runtime};
use pokebrute::{
    Result,
    client::Client,
    episode::EpisodeRecorder,
    game::{self, Game},
    hunt::TeamProof,
    observation::Observation,
    preparation::Planner,
    proof::{Inputs, Recorder, Saved},
    routine::{Driver, WorkerDriver, continue_saved_game},
    run_proof::{self, RunProof},
    runner,
    search::SearchDriver,
    session::{self, Session, durable},
};
use std::{collections::BTreeMap, fs, path::Path};

type Tape<'a, 'b> = Recorder<'a, WorkerDriver<'b>>;

#[derive(Default)]
struct Recording {
    marks: Vec<(String, u64, Vec<u8>)>,
    checkpoints: BTreeMap<String, String>,
}

impl Recording {
    fn capture(&mut self, d: &mut Tape<'_, '_>, step: &str) -> Result<()> {
        let frame = d
            .log()
            .whole(None)
            .ok_or("Missing continuous input history")?
            .frames();
        let memory = d.sampled().to_vec();
        if memory.is_empty() || frame != d.frames() {
            return Err("Missing sample or discontinuous campaign frame".into());
        }
        let id = d.checkpoint(&format!("campaign-{step}"))?;
        self.checkpoints.insert(step.to_owned(), id);
        self.marks.push((step.to_owned(), frame, memory));
        Ok(())
    }

    fn proof(
        &self,
        session: &Session,
        bridge: &Bridge,
        start: &[u8],
        inputs: &Inputs,
    ) -> Result<RunProof> {
        if !self
            .marks
            .iter()
            .map(|m| m.0.as_str())
            .eq(["C22", "C23", "C24", "C25"])
        {
            return Err("Incomplete shrine to Hall recording".into());
        }
        let mut rec = EpisodeRecorder::new();
        let mut model = None;
        for (name, frame, mem) in &self.marks {
            let cp = session.load_checkpoint(&self.checkpoints[name], &bridge.engine)?;
            if cp.receipt.frame != *frame
                || model
                    .replace(cp.receipt.model)
                    .is_some_and(|v| v != cp.receipt.model)
            {
                return Err(format!("Frame or model changed at {name}").into());
            }
            if name == "C25"
                && (cp.save != session.newest_save()
                    || cp.receipt.save_revision != session.revision())
            {
                return Err("Hall checkpoint disagrees with published save".into());
            }
            rec.record_milestone(name, *frame, mem, &cp.save, None)?;
        }
        let end = rec.milestones().last().ok_or("Missing Hall milestone")?;
        if inputs.frames() != end.frame {
            return Err("Recording continued past the Hall".into());
        }
        let saved = Saved {
            memory_sha256: end.memory_sha256.clone(),
            sram_sha256: game::sha256(session.newest_save()),
        };
        rec.build_run_proof(
            Game::Crystal,
            &bridge.engine,
            bridge.abi,
            &bridge.sha256,
            model.ok_or("Missing model")?,
            start,
            inputs,
            vec![],
            Some(saved),
        )
    }
}

fn reboot(session: &Session, backend: &Path, hall: &Observation) -> Result<()> {
    let copy = session::branch_revision(
        session,
        &session::branch_name(session.game)?,
        session.revision(),
    )?;
    let result = (|| -> Result<()> {
        let mut worker = Client::spawn_headless(&std::env::current_exe()?, &copy, backend)?;
        let home = continue_saved_game(&mut WorkerDriver::start(&mut worker)?, 8000)?;
        worker.stop()?;
        if home.location.as_ref().and_then(|l| l.map.as_deref()) != Some("NEW_BARK_TOWN")
            || home
                .story_facts
                .as_ref()
                .and_then(|f| f.flag("entered_hall_of_fame"))
                != Some(true)
            || home
                .player
                .as_ref()
                .ok_or("Unread returning trainer")?
                .trainer_id
                != hall
                    .player
                    .as_ref()
                    .ok_or("Unread Hall trainer")?
                    .trainer_id
            || TeamProof::read(&home)? != TeamProof::read(hall)?
        {
            return Err("Reopened Hall team or location mismatch".into());
        }
        Ok(())
    })();
    session::remove_branch(&copy)?;
    result
}

fn publish(branch: &Path, proof: &RunProof, start: &[u8]) -> Result<()> {
    let pending = branch.join("recording-pending");
    fs::create_dir(&pending)?;
    durable::write_new(&pending.join("start.sav"), start)?;
    durable::write_new(
        &pending.join("run-proof.json"),
        &serde_json::to_vec_pretty(proof)?,
    )?;
    durable::sync_directory(&pending)?;
    durable::rename(&pending, &branch.join("recording"))
}

pub(crate) fn run(
    branch: &Path,
    backend: &Path,
    revision: u64,
    budget: u64,
    conserve: bool,
) -> Result<serde_json::Value> {
    let rom = game::read_bounded(&branch.join("game.gb"), game::MAX_ROM_SIZE, "ROM")?;
    let planner = Planner::from_rom(&rom)?;
    let bridge = Bridge::read(backend)?;
    let start = Session::open(branch)?.save.clone();
    let mut client = Client::spawn_headless(&std::env::current_exe()?, branch, backend)?;
    let mut worker = WorkerDriver::start(&mut client)?;
    if conserve {
        worker.conserve_victory_road()?;
    }
    let mut d = Recorder::new(&mut worker);
    let mut record = Recording::default();
    let play = (|| -> Result<_> {
        runner::continue_shrine(&mut d, budget)?;
        record.capture(&mut d, "C22")?;
        let left = budget.saturating_sub(d.frames());
        let (_, road) =
            runner::run_campaign(&mut d, &planner, "C23", left, |d, id| record.capture(d, id))?;
        let mut before = d.flush()?;
        let left = budget.saturating_sub(d.frames());
        let (end, league) = runner::run_campaign(&mut d, &planner, "C25", left, |d, id| {
            if id == "C24" {
                before = d.flush()?;
            }
            if id == "C25" && d.flush()? <= before {
                return Err("Missing new Hall revision".into());
            }
            record.capture(d, id)
        })?;
        let inputs = d.log().whole(None).ok_or("Unrecorded campaign inputs")?;
        Ok((road, league, end, inputs))
    })();
    let (road, league, hall, inputs) = play.map_err(|err| {
        crate::report_road_stop(err.as_ref());
        let stopped = d.checkpoint("campaign-stopped");
        format!(
            "{err}. Stop {stopped:?}. Checkpoints {:?}",
            record.checkpoints
        )
    })?;
    client.stop()?;
    let session = Session::open(branch)?;
    if session.recovery().is_some() {
        return Err("Campaign save requires recovery".into());
    }
    runner::verify_hall_save(&hall, session.newest_save())?;
    let proof = record.proof(&session, &bridge, &start, &inputs)?;
    reboot(&session, backend, &hall)?;
    let mut machine = Runtime::open(backend, Game::Crystal.platform(), &rom, &start, true)?;
    let replay = run_proof::replay_run(&mut machine, &inputs, &proof.milestones, &proof.finds)?;
    let verification = run_proof::verify_run(&proof, Game::Crystal, &start, &replay);
    if !verification.ok {
        return Err(format!(
            "Campaign replay refused: {:?}",
            verification
                .checks
                .iter()
                .filter(|c| !c.ok)
                .collect::<Vec<_>>()
        )
        .into());
    }
    publish(branch, &proof, &start)?;
    Ok(serde_json::json!({
        "branch":branch,"checkpoint":record.checkpoints["C25"],"checkpoints":record.checkpoints,
        "source_revision":revision,"conserve_road":conserve,"total_frames":proof.frames,
        "approach":road,"report":league,"recording":branch.join("recording"),
        "replayed":true,"fresh_boot_verified":true
    }))
}
