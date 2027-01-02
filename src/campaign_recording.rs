//! Power-on input histories from the shrine through the Hall or a fresh game through the credits.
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

// A restore can discard inputs. Keep charged play and the actual
// power-on path separate, even when both counters happen to agree.
trait Walk: SearchDriver {
    fn commit_save(&mut self) -> Result<u64>;
    fn recording_frame(&self) -> Option<u64> {
        None
    }
}

impl Walk for WorkerDriver<'_> {
    fn commit_save(&mut self) -> Result<u64> {
        self.flush()
    }
}

impl Walk for Tape<'_, '_> {
    fn commit_save(&mut self) -> Result<u64> {
        self.flush()
    }
    fn recording_frame(&self) -> Option<u64> {
        Some(self.log().inputs.frames())
    }
}

pub(crate) struct Journey<'a> {
    pub planner: &'a Planner,
    pub goal: &'a str,
    pub budget: u64,
    pub policy: runner::CampaignPolicy,
    pub starter: pokebrute::search::CrystalStarter,
    pub restored: bool,
    pub saved: bool,
}

pub(crate) struct Reached {
    pub opening_frames: u64,
    pub report: runner::RunReport,
    pub endpoint: pokebrute::observation::Observation,
    pub hall_publication: Option<(u64, u64)>,
    recording: Option<(Recording, Inputs)>,
}

impl Journey<'_> {
    pub(crate) fn run(
        &self,
        worker: &mut WorkerDriver<'_>,
        checkpoints: &mut BTreeMap<String, String>,
        credits: bool,
    ) -> Result<Reached> {
        if !credits {
            return self.play(worker, checkpoints, &mut Recording::default());
        }
        if self.goal != "C25" || self.restored || self.saved || worker.frames != 0 {
            return Err("Recording needs a fresh campaign at power-on".into());
        }
        let mut tape = Recorder::new(worker);
        let mut record = Recording::default();
        let mut reached = self.play(&mut tape, checkpoints, &mut record)?;
        let inputs = tape
            .log()
            .whole(None)
            .ok_or("Missing part of the power-on input history")?;
        if inputs.frames() != reached.endpoint.frame || inputs.frames() > tape.frames() {
            return Err("Campaign recording does not match the Hall frame".into());
        }
        record.checkpoints.clone_from(checkpoints);
        reached.recording = Some((record, inputs));
        Ok(reached)
    }

    fn play(
        &self,
        d: &mut impl Walk,
        checkpoints: &mut BTreeMap<String, String>,
        record: &mut Recording,
    ) -> Result<Reached> {
        fn mark(
            d: &mut impl Walk,
            step: &str,
            marks: &mut Recording,
            ids: &mut BTreeMap<String, String>,
        ) -> Result<()> {
            if let Some(at) = d.recording_frame() {
                let memory = d.sampled().to_vec();
                if memory.is_empty() || at > d.frames() {
                    return Err(format!("Missing recording sample at {step}").into());
                }
                marks.marks.push((step.to_owned(), at, memory));
            }
            ids.insert(step.to_owned(), d.checkpoint(&format!("campaign-{step}"))?);
            Ok(())
        }
        let opening_frames = if self.restored {
            0
        } else if self.saved {
            let frames = runner::continue_shrine(d, self.budget)?;
            checkpoints.insert("start".to_owned(), d.checkpoint("campaign-shrine")?);
            frames
        } else {
            let frames = runner::enter_day_care(d, self.starter, self.budget)?;
            mark(d, "day-care", record, checkpoints)?;
            frames
        };
        let mut initial_revision = if self.goal == "C25" {
            Some(d.commit_save()?)
        } else {
            None
        };
        let mut hall_publication = None;
        let (endpoint, report) = runner::run_campaign_with_policy(
            d,
            self.planner,
            self.goal,
            self.budget
                .checked_sub(opening_frames)
                .ok_or("Campaign opening exceeded budget")?,
            self.policy,
            |d, step| {
                if step == "C24" && self.goal == "C25" {
                    initial_revision = Some(d.commit_save()?);
                }
                if step == "C25" {
                    let before = initial_revision.ok_or("Missing initial save revision")?;
                    let published = d.commit_save()?;
                    if published <= before {
                        return Err("Hall of Fame reached without a new save revision".into());
                    }
                    hall_publication = Some((before, published));
                }
                mark(d, step, record, checkpoints)
            },
        )?;
        Ok(Reached {
            opening_frames,
            report,
            endpoint,
            hall_publication,
            recording: None,
        })
    }
}

impl Reached {
    pub(crate) fn verify_ending(
        &self,
        branch: &Path,
        backend: &Path,
        rom: &[u8],
        credits: &pokebrute::credits::Report,
    ) -> Result<u64> {
        let (record, inputs) = self
            .recording
            .as_ref()
            .ok_or("Missing campaign recording")?;
        let bridge = Bridge::read(backend)?;
        let session = Session::open(branch)?;
        let start = Game::Crystal.blank_save();
        let proof = record.proof(&session, &bridge, &start, inputs, Some(credits))?;
        let schedule = proof.schedule()?;
        verify_and_publish(branch, backend, rom, &start, &proof, &schedule)?;
        Ok(proof.frames)
    }
}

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
        ending: Option<&pokebrute::credits::Report>,
    ) -> Result<RunProof> {
        if ending.is_some() {
            if start != Game::Crystal.blank_save()
                || self.marks.first().map(|m| m.0.as_str()) != Some("day-care")
                || self.marks.last().map(|m| m.0.as_str()) != Some("C25")
            {
                return Err("Missing blank start or first Hall sample".into());
            }
        } else if !self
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
        let mut inputs = inputs.clone();
        if let Some(credits) = ending {
            credits.append_recording(&mut rec, &mut inputs, session.newest_save())?;
        }
        let saved = Saved {
            memory_sha256: rec
                .milestones()
                .last()
                .ok_or("Missing final milestone")?
                .memory_sha256
                .clone(),
            sram_sha256: game::sha256(session.newest_save()),
        };
        rec.build_run_proof(
            Game::Crystal,
            &bridge.engine,
            bridge.abi,
            &bridge.sha256,
            model.ok_or("Missing model")?,
            start,
            &inputs,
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
    let proof = record.proof(&session, &bridge, &start, &inputs, None)?;
    runner::HallVerification::default().verify(
        &session,
        before,
        published,
        &hall,
        &std::env::current_exe()?,
        backend,
    )?;
    verify_and_publish(branch, backend, &rom, &start, &proof, &inputs)?;
    Ok(serde_json::json!({
        "branch":branch,"checkpoint":record.checkpoints["C25"],"checkpoints":record.checkpoints,
        "source_revision":revision,"conserve_road":conserve,"rest_road":rest_road,"total_frames":proof.frames,
        "approach":road,"report":league,"recording":branch.join("recording"),
        "replayed":true,"fresh_boot_verified":true
    }))
}

fn verify_and_publish(
    branch: &Path,
    backend: &Path,
    rom: &[u8],
    start: &[u8],
    proof: &RunProof,
    inputs: &Inputs,
) -> Result<()> {
    let mut machine = Runtime::open(backend, Game::Crystal.platform(), rom, start, true)?;
    let replay = run_proof::replay_run(&mut machine, inputs, &proof.milestones, &proof.finds)?;
    let verification = run_proof::verify_run(proof, Game::Crystal, start, &replay);
    if !verification.ok {
        let at = verification
            .first_failed_milestone
            .as_ref()
            .map_or_else(String::new, |m| {
                format!(" at {} (frame {})", m.name, m.frame)
            });
        let checks = verification
            .checks
            .iter()
            .filter(|c| !c.ok)
            .map(|c| c.name)
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!("Campaign replay refused{at}: {checks}").into());
    }
    publish(branch, proof, start)
}
