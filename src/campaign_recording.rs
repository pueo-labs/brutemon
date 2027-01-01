//! A single power-on from a Crystal shrine save through the Hall revision.
use crate::{find::Bridge, runtime::Runtime};
use pokebrute::{
    Result,
    client::Client,
    episode::EpisodeRecorder,
    game::{self, Game},
    preparation::Planner,
    proof::{Inputs, Recorder, Saved},
    routine::{Driver, WorkerDriver},
    run_proof::{self, RunProof},
    runner,
    search::SearchDriver,
    session::{Session, durable},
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
    rest_road: bool,
    world_stream: bool,
) -> Result<serde_json::Value> {
    let rom = game::read_bounded(&branch.join("game.gb"), game::MAX_ROM_SIZE, "ROM")?;
    let planner = Planner::from_rom(&rom)?;
    let bridge = Bridge::read(backend)?;
    let start = Session::open(branch)?.save.clone();
    let mut client = Client::spawn_headless(&std::env::current_exe()?, branch, backend)?;
    crate::attach_world(&mut client, world_stream)?;
    let mut worker = WorkerDriver::start(&mut client)?;
    if conserve {
        worker.conserve_victory_road()?;
    }
    let mut d = Recorder::new(&mut worker);
    let mut record = Recording::default();
    // A later League stop must not drop the completed approach measurements.
    let mut approach = None;
    let play = (|| -> Result<_> {
        runner::continue_shrine(&mut d, budget)?;
        record.capture(&mut d, "C22")?;
        let left = budget.saturating_sub(d.frames());
        let (_, road) = runner::run_campaign_with_policy(
            &mut d,
            &planner,
            "C23",
            left,
            runner::CampaignPolicy {
                league_pp: None,
                rest_road,
                ..Default::default()
            },
            |d, id| record.capture(d, id),
        )?;
        approach = Some(road);
        let mut before = d.flush()?;
        let mut published = None;
        let left = budget.saturating_sub(d.frames());
        let (end, league) = runner::run_campaign(&mut d, &planner, "C25", left, |d, id| {
            if id == "C24" {
                before = d.flush()?;
            }
            if id == "C25" {
                let revision = d.flush()?;
                if revision <= before {
                    return Err("Missing new Hall revision".into());
                }
                published = Some(revision);
            }
            record.capture(d, id)
        })?;
        let inputs = d.log().whole(None).ok_or("Unrecorded campaign inputs")?;
        Ok((
            league,
            end,
            inputs,
            before,
            published.ok_or("Missing Hall revision")?,
        ))
    })();
    let (league, hall, inputs, before, published) = play.map_err(|err| {
        crate::report_road_stop(
            err.as_ref(),
            approach.as_ref().and_then(|r| r.victory_road.as_ref()),
        );
        let stopped = d.checkpoint("campaign-stopped");
        format!(
            "{err}. Stop {stopped:?}. Checkpoints {:?}",
            record.checkpoints
        )
    })?;
    let road = approach.ok_or("Missing C23 approach report")?;
    client.stop()?;
    let session = Session::open(branch)?;
    let proof = record.proof(&session, &bridge, &start, &inputs)?;
    runner::HallVerification::default().verify(
        &session,
        before,
        published,
        &hall,
        &std::env::current_exe()?,
        backend,
    )?;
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
        "source_revision":revision,"conserve_road":conserve,"rest_road":rest_road,"total_frames":proof.frames,
        "approach":road,"report":league,"recording":branch.join("recording"),
        "replayed":true,"fresh_boot_verified":true
    }))
}
