//! Unified multi-milestone run proof format (#147).
//!
//! Single-Pokemon proofs (`proof::Proof`, schema 1 and 2) remain untouched.
//! A `RunProof` (schema 3) covers a whole run from power-on with an ordered
//! list of milestones (each carrying its frame and memory hash, plus optional
//! SRAM hash and badge side-save metadata), any proven finds along the way,
//! and the final save. Non-replayable search metadata (copies played, restores,
//! layers, elapsed wall time) is stored strictly apart under `unverified_stats`
//! and never participates in replay verification.
//!
//! When an input changes in the middle of a run, `verify_run` fails and names
//! the exact first milestone whose memory (or SRAM) hash disagrees.

use crate::{
    Result,
    game::{self, Dvs, Game},
    proof::{Check, Inputs, MAX_BYTES, MAX_FRAMES, Machine, Saved},
    protocol::MAX_RUN_FRAMES,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Proof schema version for multi-milestone run proofs (v1 and v2 stay in `proof`).
pub const RUN_SCHEMA_VERSION: u32 = 3;

pub const RUN_SHOWS: &str = "On this ROM and engine, starting with start.sav and playing these inputs reproduces the recorded milestone and find memory hashes and any listed milestone and final SRAM hashes.";
pub const RUN_DOES_NOT_SHOW: &str = "Replay does not verify milestone labels, species, DVs, shininess, side saves, search counts, restores, layers, elapsed wall time, where start.sav came from, or that a human or real console played it.";

/// Side-branch in-game save kept at each badge because raw engine checkpoints
/// cannot resume across an engine update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BadgeSideSave {
    pub badge_count: u8,
    pub branch_session_id: String,
    pub save_sha256: String,
}

/// One milestone checked during replay from power-on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunMilestone {
    pub name: String,
    pub frame: u64,
    pub memory_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sram_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_side_save: Option<BadgeSideSave>,
}

/// One Pokemon find recorded inside a verified run proof.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProvenFind {
    pub milestone: String,
    pub frame: u64,
    pub species_index: u8,
    pub dvs: Dvs,
    pub shiny: bool,
    pub memory_sha256: String,
}

/// Metadata that replay from power-on cannot check. Kept strictly separate from
/// verified replay facts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunStats {
    pub copies_played: u64,
    pub restores: u64,
    pub layers: u32,
    pub wall_ms: u64,
    pub note: String,
}

impl Default for RunStats {
    fn default() -> Self {
        Self {
            copies_played: 0,
            restores: 0,
            layers: 0,
            wall_ms: 0,
            note: "Replay does not verify search counts, restores, layers, or elapsed wall time."
                .into(),
        }
    }
}

/// A full-run proof from power-on checked at every milestone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunProof {
    pub schema_version: u32,
    pub game_id: String,
    pub rom_sha256: String,
    pub engine: String,
    pub bridge_abi: u32,
    pub bridge_sha256: String,
    pub model: u8,
    pub clock_epoch_ms: i64,
    pub start_sha256: String,
    pub inputs: String,
    pub frames: u64,
    pub milestones: Vec<RunMilestone>,
    pub finds: Vec<ProvenFind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved: Option<Saved>,
    pub unverified_stats: RunStats,
    pub shows: String,
    pub does_not_show: String,
}

impl RunProof {
    /// Parse and validate structural invariants of a schema-3 run proof.
    pub fn read(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_BYTES {
            return Err("Run proof is larger than the allowed limit".into());
        }
        let proof: Self = serde_json::from_slice(bytes)?;
        proof.validate()?;
        Ok(proof)
    }

    pub fn validate(&self) -> Result<()> {
        self.validated_schedule().map(|_| ())
    }

    fn validated_schedule(&self) -> Result<Inputs> {
        if self.schema_version != RUN_SCHEMA_VERSION {
            return Err(format!(
                "Run proof schema version {} is not supported (expected {RUN_SCHEMA_VERSION})",
                self.schema_version
            )
            .into());
        }
        if self.frames > MAX_FRAMES {
            return Err("Run proof exceeds maximum frame limit".into());
        }
        let inputs = self.schedule()?;
        if inputs.frames() != self.frames {
            return Err("Run proof frame count does not match encoded inputs".into());
        }
        if self.milestones.is_empty() {
            return Err("Run proof must list at least one milestone".into());
        }
        let mut names = BTreeSet::new();
        let mut prev_frame: Option<u64> = None;
        for milestone in &self.milestones {
            if milestone.name.trim().is_empty() {
                return Err("Run proof milestone name cannot be empty".into());
            }
            if !names.insert(milestone.name.as_str()) {
                return Err(format!("Duplicate milestone name: {}", milestone.name).into());
            }
            if milestone.frame > self.frames {
                return Err(format!(
                    "Milestone '{}' frame {} exceeds proof length {}",
                    milestone.name, milestone.frame, self.frames
                )
                .into());
            }
            if let Some(prev) = prev_frame
                && milestone.frame <= prev
            {
                return Err(format!(
                    "Milestone '{}' frame {} is not strictly after previous frame {prev}",
                    milestone.name, milestone.frame
                )
                .into());
            }
            if milestone.memory_sha256.is_empty() {
                return Err(format!("Milestone '{}' lacks a memory hash", milestone.name).into());
            }
            prev_frame = Some(milestone.frame);
        }
        let mut finds = BTreeSet::new();
        for find in &self.finds {
            if find.frame > self.frames {
                return Err(format!(
                    "Find '{}' frame {} exceeds proof length {}",
                    find.milestone, find.frame, self.frames
                )
                .into());
            }
            if find.memory_sha256.is_empty() {
                return Err(format!("Find '{}' lacks a memory hash", find.milestone).into());
            }
            if find.milestone.trim().is_empty() || !finds.insert((find.frame, &find.milestone)) {
                return Err("Missing or duplicate find identifier at a frame".into());
            }
        }
        if self.saved.is_none()
            && prev_frame != Some(self.frames)
            && !self.finds.iter().any(|find| find.frame == self.frames)
        {
            return Err("Run ends after the last checked frame".into());
        }
        Ok(inputs)
    }

    pub fn schedule(&self) -> Result<Inputs> {
        Inputs::decode(&self.inputs)
    }
}

/// Captured hashes at one milestone frame during replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayedMilestone {
    pub name: String,
    pub frame: u64,
    pub memory_sha256: String,
    pub sram_sha256: String,
}

/// Captured hash at one find frame during replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayedFind {
    pub milestone: String,
    pub frame: u64,
    pub memory_sha256: String,
}

/// Output of replaying a `RunProof` from power-on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayedRun {
    // Bind verification to the actual button schedule, including the tail
    // after the final milestone. Counting frames alone cannot detect a swap.
    played: Inputs,
    pub model: u8,
    pub milestones: Vec<ReplayedMilestone>,
    pub finds: Vec<ReplayedFind>,
    pub end_memory_sha256: String,
    pub end_sram_sha256: String,
}

/// Details of one milestone mismatch reported by `verify_run`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MilestoneMismatch {
    pub index: usize,
    pub name: String,
    pub frame: u64,
    pub expected_memory_sha256: String,
    pub got_memory_sha256: String,
    pub sram_mismatch: bool,
}

/// Result of verifying a `RunProof` against a replayed run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunVerification {
    pub ok: bool,
    pub checks: Vec<Check>,
    pub first_failed_milestone: Option<MilestoneMismatch>,
    pub failed_milestones: Vec<MilestoneMismatch>,
}

/// Replay `inputs` from power-on in bounded chunks, hashing memory (and SRAM)
/// at every requested milestone frame and find frame.
pub fn replay_run(
    machine: &mut impl Machine,
    inputs: &Inputs,
    milestones: &[RunMilestone],
    finds: &[ProvenFind],
) -> Result<ReplayedRun> {
    let total = inputs.frames();
    if total > MAX_FRAMES
        || milestones.iter().any(|m| m.frame > total)
        || finds.iter().any(|f| f.frame > total)
    {
        return Err("Replay exceeds the frame limit or requests an unreachable sample".into());
    }
    // Group once so a proof with many samples does not trigger a full
    // scan of both lists at every stop.
    let mut stops = BTreeMap::<u64, (Vec<&RunMilestone>, Vec<&ProvenFind>)>::new();
    for milestone in milestones {
        stops.entry(milestone.frame).or_default().0.push(milestone);
    }
    for find in finds {
        stops.entry(find.frame).or_default().1.push(find);
    }
    let stop_frames: Vec<_> = stops.keys().copied().collect();

    let mut frame = 0u64;
    let mut stop_idx = 0usize;
    let mut milestone_hits: Vec<ReplayedMilestone> = Vec::with_capacity(milestones.len());
    let mut find_hits: Vec<ReplayedFind> = Vec::with_capacity(finds.len());
    let mut buf: Vec<u8> = Vec::with_capacity(MAX_RUN_FRAMES as usize);

    let capture = |machine: &mut dyn Machine,
                   at: u64,
                   milestone_hits: &mut Vec<ReplayedMilestone>,
                   find_hits: &mut Vec<ReplayedFind>|
     -> Result<()> {
        let (at_milestones, at_finds) = &stops[&at];
        let memory_hash = game::sha256(&machine.memory()?);
        if !at_milestones.is_empty() {
            let sram_hash = game::sha256(&machine.sram()?);
            for m in at_milestones {
                milestone_hits.push(ReplayedMilestone {
                    name: m.name.clone(),
                    frame: at,
                    memory_sha256: memory_hash.clone(),
                    sram_sha256: sram_hash.clone(),
                });
            }
        }
        for f in at_finds {
            find_hits.push(ReplayedFind {
                milestone: f.milestone.clone(),
                frame: at,
                memory_sha256: memory_hash.clone(),
            });
        }
        Ok(())
    };

    // Support a milestone recorded at frame 0 before any input runs.
    while stop_idx < stop_frames.len() && stop_frames[stop_idx] == frame {
        capture(machine, frame, &mut milestone_hits, &mut find_hits)?;
        stop_idx += 1;
    }

    for &(keys, count) in inputs.runs() {
        let mut left = u64::from(count);
        while left > 0 {
            let next_stop = stop_frames.get(stop_idx).copied().unwrap_or(total);
            let to_stop = next_stop.saturating_sub(frame);
            let room = u64::from(MAX_RUN_FRAMES) - buf.len() as u64;
            let step = left.min(room).min(to_stop.max(1));
            let take = if to_stop == 0 { 0 } else { step.min(to_stop) };
            buf.extend(std::iter::repeat_n(keys, take as usize));
            frame += take;
            left -= take;

            let hit_stop = stop_idx < stop_frames.len() && frame == stop_frames[stop_idx];
            if hit_stop || buf.len() == MAX_RUN_FRAMES as usize {
                if !buf.is_empty() {
                    machine.run(&buf)?;
                    buf.clear();
                }
                while stop_idx < stop_frames.len() && stop_frames[stop_idx] == frame {
                    capture(machine, frame, &mut milestone_hits, &mut find_hits)?;
                    stop_idx += 1;
                }
            }
        }
    }
    if !buf.is_empty() {
        machine.run(&buf)?;
        buf.clear();
    }
    let end_memory_sha256 = game::sha256(&machine.memory()?);
    let end_sram_sha256 = game::sha256(&machine.sram()?);
    let model = machine.model()?;
    Ok(ReplayedRun {
        played: inputs.clone(),
        model,
        milestones: milestone_hits,
        finds: find_hits,
        end_memory_sha256,
        end_sram_sha256,
    })
}

/// Compare a replayed run against every check in a `RunProof`, naming the
/// exact failing milestone(s) when any hash disagrees.
pub fn verify_run(
    proof: &RunProof,
    game: Game,
    start: &[u8],
    replayed: &ReplayedRun,
) -> RunVerification {
    let mut checks = vec![
        Check::new("game", &proof.game_id, game.id()),
        Check::new("ROM", &proof.rom_sha256, game.rom_sha256()),
        Check::new("clock", proof.clock_epoch_ms, crate::proof::CLOCK_EPOCH_MS),
        Check::new("console model", proof.model, replayed.model),
        Check::new(
            "milestone count",
            proof.milestones.len(),
            replayed.milestones.len(),
        ),
        Check::new("find count", proof.finds.len(), replayed.finds.len()),
    ];
    let (matches_recording, detail) = match proof.validated_schedule() {
        Ok(schedule) if schedule == replayed.played => (true, "matched".into()),
        Ok(_) => (false, "different inputs".into()),
        Err(error) => (false, error.to_string()),
    };
    checks.push(Check {
        name: "recording",
        ok: matches_recording,
        expected: "valid proof with the replayed inputs".into(),
        got: detail,
    });

    let blank = start == game.blank_save();
    let start_reads = match game.inspect_save(start) {
        Ok(_) => "reads".to_owned(),
        Err(_) if blank => "blank".to_owned(),
        Err(error) => error.to_string(),
    };
    checks.push(Check {
        name: "starting save is blank or reads",
        ok: matches!(start_reads.as_str(), "reads" | "blank"),
        expected: "reads or blank".into(),
        got: start_reads,
    });
    checks.push(Check::new(
        "starting save hash",
        &proof.start_sha256,
        game::sha256(start),
    ));

    let mut failed_milestones = Vec::new();
    for (index, expected) in proof.milestones.iter().enumerate() {
        let got = replayed
            .milestones
            .get(index)
            .filter(|m| m.name == expected.name && m.frame == expected.frame);
        let (got_mem, sram_ok) = match got {
            Some(hit) => {
                let sram_ok = expected
                    .sram_sha256
                    .as_deref()
                    .is_none_or(|want| want == hit.sram_sha256);
                (hit.memory_sha256.clone(), sram_ok)
            }
            None => ("missing".to_owned(), false),
        };
        let mem_ok = got_mem == expected.memory_sha256;
        checks.push(Check {
            name: "milestone",
            ok: mem_ok && sram_ok,
            expected: format!(
                "{}@{}: mem={}",
                expected.name, expected.frame, expected.memory_sha256
            ),
            got: format!(
                "{}@{}: mem={} sram_ok={sram_ok}",
                expected.name, expected.frame, got_mem
            ),
        });
        if !mem_ok || !sram_ok {
            failed_milestones.push(MilestoneMismatch {
                index,
                name: expected.name.clone(),
                frame: expected.frame,
                expected_memory_sha256: expected.memory_sha256.clone(),
                got_memory_sha256: got_mem,
                sram_mismatch: !sram_ok,
            });
        }
    }

    let replayed_finds: BTreeMap<_, _> = replayed
        .finds
        .iter()
        .map(|f| ((f.frame, &f.milestone), f.memory_sha256.as_str()))
        .collect();
    for find in &proof.finds {
        let got = replayed_finds.get(&(find.frame, &find.milestone)).copied();
        checks.push(Check {
            name: "find memory",
            ok: got == Some(find.memory_sha256.as_str()),
            expected: format!("{}@{}: {}", find.milestone, find.frame, find.memory_sha256),
            got: format!(
                "{}@{}: {}",
                find.milestone,
                find.frame,
                got.unwrap_or("missing")
            ),
        });
    }

    if let Some(saved) = &proof.saved {
        checks.push(Check::new(
            "memory at the end",
            &saved.memory_sha256,
            &replayed.end_memory_sha256,
        ));
        checks.push(Check::new(
            "final save",
            &saved.sram_sha256,
            &replayed.end_sram_sha256,
        ));
    }

    let ok = checks.iter().all(|c| c.ok);
    let first_failed_milestone = failed_milestones.first().cloned();
    RunVerification {
        ok,
        checks,
        first_failed_milestone,
        failed_milestones,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proof::CLOCK_EPOCH_MS;

    struct ToyMachine {
        frame: u64,
        hash: u64,
        sram_hash: u64,
    }

    impl ToyMachine {
        fn new(seed: u8) -> Self {
            Self {
                frame: 0,
                hash: u64::from(seed),
                sram_hash: u64::from(seed) ^ 0x55aa,
            }
        }
    }

    impl Machine for ToyMachine {
        fn run(&mut self, keys: &[u8]) -> Result<()> {
            for &k in keys {
                self.frame += 1;
                self.hash = self
                    .hash
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(u64::from(k) + 1);
                if k & 8 != 0 {
                    self.sram_hash = self.sram_hash.wrapping_add(self.hash);
                }
            }
            Ok(())
        }

        fn memory(&mut self) -> Result<Vec<u8>> {
            Ok(self.hash.to_le_bytes().to_vec())
        }

        fn sram(&mut self) -> Result<Vec<u8>> {
            Ok(self.sram_hash.to_le_bytes().to_vec())
        }

        fn model(&mut self) -> Result<u8> {
            Ok(0x80)
        }
    }

    fn build_sample_proof() -> (RunProof, Vec<u8>) {
        let start = game::blank_save();
        let mut inputs = Inputs::default();
        inputs.push(0, 10);
        inputs.push(1, 5); // 15
        inputs.push(16, 10); // 25
        inputs.push(2, 10); // 35
        inputs.push(8, 5); // 40 (save)

        let raw_milestones = vec![
            RunMilestone {
                name: "starter".into(),
                frame: 15,
                memory_sha256: "placeholder".into(),
                sram_sha256: None,
                badge_side_save: None,
            },
            RunMilestone {
                name: "zephyr_badge".into(),
                frame: 25,
                memory_sha256: "placeholder".into(),
                sram_sha256: None,
                badge_side_save: Some(BadgeSideSave {
                    badge_count: 1,
                    branch_session_id: "crystal-branch-badge-1".into(),
                    save_sha256: "side-save-hash-1".into(),
                }),
            },
            RunMilestone {
                name: "hive_badge".into(),
                frame: 35,
                memory_sha256: "placeholder".into(),
                sram_sha256: None,
                badge_side_save: Some(BadgeSideSave {
                    badge_count: 2,
                    branch_session_id: "crystal-branch-badge-2".into(),
                    save_sha256: "side-save-hash-2".into(),
                }),
            },
        ];
        let raw_finds = vec![ProvenFind {
            milestone: "route_31_shiny".into(),
            frame: 20,
            species_index: 16,
            dvs: Dvs::from_packed([0xaa, 0xaa]),
            shiny: true,
            memory_sha256: "placeholder".into(),
        }];

        let replayed = replay_run(
            &mut ToyMachine::new(start[0]),
            &inputs,
            &raw_milestones,
            &raw_finds,
        )
        .unwrap();
        let milestones = raw_milestones
            .into_iter()
            .zip(replayed.milestones.iter())
            .map(|(mut m, hit)| {
                m.memory_sha256.clone_from(&hit.memory_sha256);
                m.sram_sha256 = Some(hit.sram_sha256.clone());
                m
            })
            .collect();
        let finds = raw_finds
            .into_iter()
            .zip(replayed.finds.iter())
            .map(|(mut f, hit)| {
                f.memory_sha256.clone_from(&hit.memory_sha256);
                f
            })
            .collect();

        let proof = RunProof {
            schema_version: RUN_SCHEMA_VERSION,
            game_id: Game::Crystal.id().into(),
            rom_sha256: Game::Crystal.rom_sha256().into(),
            engine: "test-engine".into(),
            bridge_abi: 6,
            bridge_sha256: "bridge".into(),
            model: replayed.model,
            clock_epoch_ms: CLOCK_EPOCH_MS,
            start_sha256: game::sha256(&start),
            inputs: inputs.encode(),
            frames: inputs.frames(),
            milestones,
            finds,
            saved: Some(Saved {
                memory_sha256: replayed.end_memory_sha256,
                sram_sha256: replayed.end_sram_sha256,
            }),
            unverified_stats: RunStats {
                copies_played: 96,
                restores: 120,
                layers: 3,
                wall_ms: 42_000,
                ..RunStats::default()
            },
            shows: RUN_SHOWS.into(),
            does_not_show: RUN_DOES_NOT_SHOW.into(),
        };
        (proof, start)
    }

    #[test]
    fn valid_run_proof_passes_and_single_middle_input_flip_names_exact_milestone() {
        let (proof, start) = build_sample_proof();
        let encoded = serde_json::to_vec(&proof).unwrap();
        let parsed = RunProof::read(&encoded).unwrap();
        assert_eq!(parsed, proof);

        let inputs = parsed.schedule().unwrap();
        let replayed = replay_run(
            &mut ToyMachine::new(start[0]),
            &inputs,
            &parsed.milestones,
            &parsed.finds,
        )
        .unwrap();
        let verified = verify_run(&parsed, Game::Crystal, &start, &replayed);
        assert!(verified.ok, "{verified:?}");
        assert!(verified.first_failed_milestone.is_none());

        // Flip one input between "starter" (frame 15) and "zephyr_badge" (frame 25).
        let mut tampered = parsed.clone();
        tampered.inputs = tampered.inputs.replace("16:10", "32:10");
        assert!(tampered.validate().is_ok());
        let bad_inputs = tampered.schedule().unwrap();
        let bad_replay = replay_run(
            &mut ToyMachine::new(start[0]),
            &bad_inputs,
            &tampered.milestones,
            &tampered.finds,
        )
        .unwrap();
        let failed = verify_run(&tampered, Game::Crystal, &start, &bad_replay);
        assert!(!failed.ok);
        let first = failed
            .first_failed_milestone
            .expect("must name failing milestone");
        assert_eq!(first.index, 1);
        assert_eq!(first.name, "zephyr_badge");
        assert_eq!(first.frame, 25);
        assert_eq!(
            failed
                .failed_milestones
                .iter()
                .map(|m| m.name.as_str())
                .collect::<Vec<_>>(),
            vec!["zephyr_badge", "hive_badge"]
        );

        // Changing non-replayable stats does not affect replay verification.
        let mut different_stats = parsed;
        different_stats.unverified_stats.copies_played = 999;
        different_stats.unverified_stats.restores = 500;
        different_stats.unverified_stats.layers = 8;
        let still_ok = verify_run(&different_stats, Game::Crystal, &start, &replayed);
        assert!(still_ok.ok);
    }

    #[test]
    fn rejects_invalid_schema_order_and_duplicates() {
        let (proof, _) = build_sample_proof();

        let mut old_schema = proof.clone();
        old_schema.schema_version = 1;
        assert!(old_schema.validate().is_err());

        let mut unordered = proof.clone();
        unordered.milestones.swap(0, 1);
        assert!(unordered.validate().is_err());

        let mut dup = proof;
        dup.milestones[1].name = dup.milestones[0].name.clone();
        assert!(dup.validate().is_err());
    }

    #[test]
    fn verification_rejects_swapped_schedule_identity_or_samples() {
        let (proof, start) = build_sample_proof();
        let replayed = replay_run(
            &mut ToyMachine::new(start[0]),
            &proof.schedule().unwrap(),
            &proof.milestones,
            &proof.finds,
        )
        .unwrap();
        let accepts = |claim: &RunProof, replay: &ReplayedRun| {
            verify_run(claim, Game::Crystal, &start, replay).ok
        };
        assert!(accepts(&proof, &replayed));
        let changes: [fn(&mut RunProof); 8] = [
            |p| p.inputs = p.inputs.replace("8:5", "4:5"),
            |p| p.game_id = "different".into(),
            |p| p.rom_sha256.clear(),
            |p| p.clock_epoch_ms += 1,
            |p| p.schema_version += 1,
            |p| p.milestones.swap(0, 1),
            |p| p.finds.clear(),
            |p| {
                p.milestones.pop();
            },
        ];
        for change in changes {
            let mut changed = proof.clone();
            change(&mut changed);
            assert!(!accepts(&changed, &replayed), "{changed:?}");
        }
        let mut altered = replayed.clone();
        altered.milestones.swap(0, 1);
        assert!(!accepts(&proof, &altered));
        let mut missing = proof;
        missing.finds[0].memory_sha256 = "missing".into();
        let mut shifted = replayed;
        shifted.finds[0].frame += 1;
        assert!(!accepts(&missing, &shifted));
    }

    #[test]
    fn requires_checked_end_and_unambiguous_finds() {
        let (mut proof, _) = build_sample_proof();
        proof.saved = None;
        assert!(proof.validate().is_err());
        proof.milestones.last_mut().unwrap().frame = proof.frames;
        proof.validate().unwrap();
        proof.finds.push(proof.finds[0].clone());
        assert!(proof.validate().is_err());
        proof.finds[1].milestone = "   ".into();
        assert!(proof.validate().is_err());
    }

    #[test]
    fn rejects_unreachable_or_overlong_replay_before_any_input() {
        let (mut proof, start) = build_sample_proof();
        let mut machine = ToyMachine::new(start[0]);
        let mut inputs = proof.schedule().unwrap();
        proof.finds[0].frame = proof.frames + 1;
        assert!(replay_run(&mut machine, &inputs, &proof.milestones, &proof.finds).is_err());
        inputs.push(1, MAX_FRAMES as u32);
        assert!(replay_run(&mut machine, &inputs, &proof.milestones, &[]).is_err());
        assert_eq!(machine.frame, 0);
    }
}
