//! Exact-frame takeover from a replay or show into an isolated manual branch.
//!
//! Taking over captures the exact engine state, SRAM, and frame shown on
//! screen, loads them into an independent branch machine without mutating the
//! parent replay or session, logs every manual button input from that frame
//! onward so the branch can be proven from power-on too, and hands control back
//! from the resulting state.

use crate::{
    Result, game,
    proof::Inputs,
    protocol::MAX_RUN_FRAMES,
    replay::{InputCursor, PlaybackMode, ReplayMachine, ReplaySession},
};
use std::path::PathBuf;

/// Immutable provenance of the exact displayed frame where takeover occurred.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeoverOrigin {
    pub parent_session: Option<PathBuf>,
    pub parent_frame: u64,
    pub parent_inputs_sha256: String,
    pub state_sha256: String,
    pub save_sha256: String,
}

/// Captured state returned when handing control back after manual play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeoverHandoff {
    pub origin: TakeoverOrigin,
    pub frame: u64,
    /// Power-on prefix through `origin.parent_frame` followed by manual inputs.
    pub combined_inputs: Inputs,
    /// Only the inputs played by hand after takeover.
    pub manual_inputs: Inputs,
    pub state: Vec<u8>,
    pub save: Vec<u8>,
}

/// Owner badge label for replay vs active manual takeover.
pub fn owner_badge(taken_over: bool) -> &'static str {
    if taken_over {
        "YOU"
    } else {
        PlaybackMode::Replay.badge()
    }
}

/// Extract the exact first `count` frames from `inputs`.
pub fn prefix_inputs(inputs: &Inputs, count: u64) -> Inputs {
    let mut cursor = InputCursor::new(inputs);
    let mut left = count.min(inputs.frames());
    let mut prefix = Inputs::default();
    let mut scratch = Vec::new();
    while left > 0 {
        let take = left.min(u64::from(MAX_RUN_FRAMES)) as usize;
        let read = cursor.take(take, &mut scratch);
        if read == 0 {
            break;
        }
        for &keys in &scratch {
            prefix.push(keys, 1);
        }
        left -= read as u64;
    }
    prefix
}

/// Isolated manual-play branch started from the exact displayed frame of a
/// `ReplaySession`. The parent replay and its files are never modified.
pub struct TakeoverSession<M: ReplayMachine> {
    machine: M,
    origin: TakeoverOrigin,
    parent_prefix: Inputs,
    manual_inputs: Inputs,
    frame: u64,
}

impl<M: ReplayMachine> TakeoverSession<M> {
    /// Fork an isolated takeover branch from `target_frame` of `replay`.
    ///
    /// Materializes the exact state, SRAM, and pixels at `target_frame` from
    /// `replay` and loads them into a separate `target_machine` so the parent
    /// replay stays undisturbed at its own position.
    pub fn from_replay<R: ReplayMachine>(
        replay: &ReplaySession<R>,
        target_frame: u64,
        parent_inputs: &Inputs,
        parent_session: Option<PathBuf>,
        target_machine: M,
    ) -> Result<(Self, Option<Vec<u8>>)> {
        let (mut target_machine, pixels) =
            replay.fork_frame(target_frame, parent_inputs, target_machine)?;
        let parent_frame = target_frame;
        let branch_state = target_machine.save_state()?;
        let branch_save = target_machine.read_sram()?;
        let origin = TakeoverOrigin {
            parent_session,
            parent_frame,
            parent_inputs_sha256: game::sha256(parent_inputs.encode().as_bytes()),
            state_sha256: game::sha256(&branch_state),
            save_sha256: game::sha256(&branch_save),
        };
        let parent_prefix = prefix_inputs(parent_inputs, parent_frame);
        Ok((
            Self {
                machine: target_machine,
                origin,
                parent_prefix,
                manual_inputs: Inputs::default(),
                frame: parent_frame,
            },
            pixels,
        ))
    }

    /// Start an isolated takeover branch directly from captured state/SRAM
    /// bytes at `parent_frame`.
    pub fn from_snapshot(
        parent_frame: u64,
        parent_inputs: &Inputs,
        parent_session: Option<PathBuf>,
        branch_state: &[u8],
        branch_save: &[u8],
        mut target_machine: M,
    ) -> Result<Self> {
        let clamped = parent_frame.min(parent_inputs.frames());
        target_machine.load_state(branch_state, branch_save)?;
        let origin = TakeoverOrigin {
            parent_session,
            parent_frame: clamped,
            parent_inputs_sha256: game::sha256(parent_inputs.encode().as_bytes()),
            state_sha256: game::sha256(branch_state),
            save_sha256: game::sha256(branch_save),
        };
        let parent_prefix = prefix_inputs(parent_inputs, clamped);
        Ok(Self {
            machine: target_machine,
            origin,
            parent_prefix,
            manual_inputs: Inputs::default(),
            frame: clamped,
        })
    }

    pub fn origin(&self) -> &TakeoverOrigin {
        &self.origin
    }

    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn manual_inputs(&self) -> &Inputs {
        &self.manual_inputs
    }

    pub fn machine_mut(&mut self) -> &mut M {
        &mut self.machine
    }

    /// Play manual inputs on the isolated branch and record them so the branch
    /// remains provable from power-on.
    pub fn play_manual(&mut self, keys: u8, frames: u16, video: bool) -> Result<Option<Vec<u8>>> {
        if frames == 0 {
            return Ok(None);
        }
        let buf = vec![keys; usize::from(frames)];
        let pixels = self.machine.run_frames(&buf, video)?;
        self.manual_inputs.push(keys, u32::from(frames));
        self.frame = self.frame.saturating_add(u64::from(frames));
        Ok(pixels)
    }

    /// Hand control back from the current post-takeover state, returning both
    /// the standalone manual log and the full combined power-on schedule.
    pub fn hand_back(mut self) -> Result<TakeoverHandoff> {
        let mut combined_inputs = self.parent_prefix.clone();
        combined_inputs.extend(&self.manual_inputs);
        let state = self.machine.save_state()?;
        let save = self.machine.read_sram()?;
        Ok(TakeoverHandoff {
            origin: self.origin,
            frame: self.frame,
            combined_inputs,
            manual_inputs: self.manual_inputs,
            state,
            save,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::Marker;
    use std::time::Instant;

    /// Deterministic mock machine whose state, SRAM, and pixels depend on the
    /// exact frame number and full input history.
    #[derive(Clone, Default)]
    struct HashMachine {
        frame: u64,
        acc: u64,
        run_calls: usize,
        load_calls: usize,
        fail_run: bool,
        fail_load: bool,
    }

    impl HashMachine {
        fn digest(&self) -> Vec<u8> {
            let mut out = Vec::with_capacity(16);
            out.extend_from_slice(&self.frame.to_le_bytes());
            out.extend_from_slice(&self.acc.to_le_bytes());
            out
        }

        fn frame_pixels(&self) -> Vec<u8> {
            let b0 = (self.frame & 0xff) as u8;
            let b1 = ((self.frame >> 8) & 0xff) as u8;
            let b2 = (self.acc & 0xff) as u8;
            [b0, b1, b2, 255].repeat(4)
        }
    }

    impl ReplayMachine for HashMachine {
        fn run_frames(&mut self, keys: &[u8], video: bool) -> Result<Option<Vec<u8>>> {
            self.run_calls += 1;
            for &key in keys {
                self.frame += 1;
                self.acc = self
                    .acc
                    .wrapping_mul(1_099_511_628_211)
                    .wrapping_add(u64::from(key) + 1);
            }
            if self.fail_run {
                return Err("synthetic run failure".into());
            }
            Ok(video.then(|| self.frame_pixels()))
        }

        fn configure_audio(&mut self, _rate: u32) -> Result<()> {
            Ok(())
        }

        fn read_audio(&mut self, _max_frames: usize) -> Vec<i16> {
            Vec::new()
        }

        fn read_memory(&mut self) -> Result<Vec<u8>> {
            Ok(self.digest())
        }

        fn read_sram(&mut self) -> Result<Vec<u8>> {
            Ok(self.digest())
        }

        fn save_state(&mut self) -> Result<Vec<u8>> {
            Ok(self.digest())
        }

        fn load_state(&mut self, state: &[u8], _save: &[u8]) -> Result<()> {
            self.load_calls += 1;
            if self.fail_load {
                self.frame = 99;
                return Err("synthetic load failure".into());
            }
            self.frame = u64::from_le_bytes(state[0..8].try_into().unwrap());
            self.acc = u64::from_le_bytes(state[8..16].try_into().unwrap());
            Ok(())
        }

        fn model(&mut self) -> Result<u8> {
            Ok(0x80)
        }
    }

    #[test]
    fn takeover_preserves_nonzero_parent_and_cache_even_if_target_fails() {
        let mut inputs = Inputs::default();
        inputs.push(1, 3);
        inputs.push(2, 5);
        inputs.push(16, 5);
        let markers = vec![
            Marker {
                label: "Cached".into(),
                frame: 4,
            },
            Marker {
                label: "Uncached".into(),
                frame: 9,
            },
        ];
        let mut parent = ReplaySession::new(HashMachine::default(), &inputs, markers).unwrap();
        parent.step(4, true, false).unwrap();
        parent.step(2, true, false).unwrap();
        let saved_frame = parent.frame();
        assert_eq!(saved_frame, 6);
        let saved_cache = parent.captured_frames();
        assert_eq!(saved_cache, vec![0, 4]);
        let saved_state = parent.machine_mut().save_state().unwrap();
        let saved_save = parent.machine_mut().read_sram().unwrap();
        let saved_runs = parent.machine_mut().run_calls;
        let saved_loads = parent.machine_mut().load_calls;

        // Cached, uncached before/after current frame, and the final frame.
        for target in [4, 5, 6, 9, 13] {
            let (mut branch, pixels) = TakeoverSession::from_replay(
                &parent,
                target,
                &inputs,
                None,
                HashMachine::default(),
            )
            .unwrap();
            let mut truth = HashMachine::default();
            let mut cursor = InputCursor::new(&inputs);
            let mut keys = Vec::new();
            cursor.take(target as usize, &mut keys);
            truth.run_frames(&keys, true).unwrap();
            assert_eq!(branch.frame(), target);
            assert_eq!(branch.origin().parent_frame, target);
            assert_eq!(branch.origin().state_sha256, game::sha256(&truth.digest()));
            assert_eq!(branch.origin().save_sha256, game::sha256(&truth.digest()));
            assert_eq!(branch.machine_mut().save_state().unwrap(), truth.digest());
            assert_eq!(branch.machine_mut().read_sram().unwrap(), truth.digest());
            assert_eq!(pixels, Some(truth.frame_pixels()));
            assert_parent_unchanged(
                &mut parent,
                saved_frame,
                &saved_cache,
                &saved_state,
                &saved_save,
                saved_runs,
                saved_loads,
            );
        }

        for (target, machine, message) in [
            (
                4,
                HashMachine {
                    fail_load: true,
                    ..Default::default()
                },
                "synthetic load failure",
            ),
            (
                9,
                HashMachine {
                    fail_run: true,
                    ..Default::default()
                },
                "synthetic run failure",
            ),
        ] {
            let error = TakeoverSession::from_replay(&parent, target, &inputs, None, machine)
                .err()
                .unwrap();
            assert_eq!(error.to_string(), message);
            assert_parent_unchanged(
                &mut parent,
                saved_frame,
                &saved_cache,
                &saved_state,
                &saved_save,
                saved_runs,
                saved_loads,
            );
        }

        let mut wrong = Inputs::default();
        wrong.push(8, 13);
        assert_eq!(wrong.frames(), inputs.frames());
        let wrong_inputs = TakeoverSession::from_replay(
            &parent,
            4,
            &wrong,
            None,
            HashMachine::default(),
        )
        .err()
        .unwrap();
        assert!(wrong_inputs.to_string().contains("inputs do not match"));
        let wrong_frame = TakeoverSession::from_replay(
            &parent,
            14,
            &inputs,
            None,
            HashMachine::default(),
        )
        .err()
        .unwrap();
        assert!(wrong_frame.to_string().contains("outside the parent replay"));
        assert_parent_unchanged(
            &mut parent,
            saved_frame,
            &saved_cache,
            &saved_state,
            &saved_save,
            saved_runs,
            saved_loads,
        );

        // The parent resumes its own original schedule, not the branch's.
        parent.step(3, true, false).unwrap();
        let mut truth = HashMachine::default();
        let mut cursor = InputCursor::new(&inputs);
        let mut keys = Vec::new();
        cursor.take(9, &mut keys);
        truth.run_frames(&keys, false).unwrap();
        assert_eq!(parent.frame(), 9);
        assert_eq!(parent.machine_mut().save_state().unwrap(), truth.digest());
    }

    fn assert_parent_unchanged(
        parent: &mut ReplaySession<HashMachine>,
        frame: u64,
        cache: &[u64],
        state: &[u8],
        save: &[u8],
        runs: usize,
        loads: usize,
    ) {
        assert_eq!(parent.frame(), frame);
        assert_eq!(parent.captured_frames(), cache);
        assert_eq!(parent.machine_mut().save_state().unwrap(), state);
        assert_eq!(parent.machine_mut().read_sram().unwrap(), save);
        assert_eq!(parent.machine_mut().run_calls, runs);
        assert_eq!(parent.machine_mut().load_calls, loads);
    }

    #[test]
    fn twenty_random_replay_moments_branch_on_exact_frame_and_preserve_parent() {
        let mut inputs = Inputs::default();
        for seg in 0..40u8 {
            inputs.push((seg * 3) & 0x0f, 15 + u32::from(seg % 7));
        }
        let total = inputs.frames();
        let markers = vec![
            Marker {
                label: "Start".into(),
                frame: 0,
            },
            Marker {
                label: "Mid".into(),
                frame: total / 2,
            },
        ];

        // Deterministic pseudo-random spread of 20 distinct moments.
        let mut rng = 0x5eed_cafe_1234_5678u64;
        let mut moments = Vec::new();
        while moments.len() < 20 {
            rng = rng
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let frame = (rng >> 32) % total;
            if !moments.contains(&frame) {
                moments.push(frame);
            }
        }

        let mut parent = ReplaySession::new(HashMachine::default(), &inputs, markers).unwrap();
        let parent_before_state = parent.machine_mut().save_state().unwrap();
        let parent_before_frame = parent.frame();

        let fake_parent_dir = PathBuf::from("synthetic-parent-session");
        for &target_frame in &moments {
            let started = Instant::now();
            let (mut branch, pixels) = TakeoverSession::from_replay(
                &parent,
                target_frame,
                &inputs,
                Some(fake_parent_dir.clone()),
                HashMachine::default(),
            )
            .unwrap();
            let badge = owner_badge(true);
            let badge_elapsed = started.elapsed();
            assert_eq!(badge, "YOU");
            assert!(
                badge_elapsed.as_millis() < 100,
                "takeover badge took {badge_elapsed:?}"
            );

            // Independently compute the ground-truth state at target_frame from frame 0.
            let mut truth = HashMachine::default();
            let prefix = prefix_inputs(&inputs, target_frame);
            let mut cursor = InputCursor::new(&prefix);
            let mut keys = Vec::new();
            while cursor.take(64, &mut keys) > 0 {
                truth.run_frames(&keys, false).unwrap();
            }
            assert_eq!(branch.frame(), target_frame);
            assert_eq!(branch.origin().parent_frame, target_frame);
            assert_eq!(branch.machine_mut().save_state().unwrap(), truth.digest());
            assert_eq!(branch.machine_mut().read_sram().unwrap(), truth.digest());
            assert_eq!(pixels, Some(truth.frame_pixels()));

            // Parent replay was not disturbed by the branch.
            assert_eq!(parent.frame(), parent_before_frame);
            assert_eq!(
                parent.machine_mut().save_state().unwrap(),
                parent_before_state
            );

            // Play manual inputs, hand back, and prove combined inputs replay identically.
            branch.play_manual(1, 5, true).unwrap();
            branch.play_manual(16, 8, false).unwrap();
            let handoff = branch.hand_back().unwrap();
            assert_eq!(handoff.frame, target_frame + 13);
            assert_eq!(handoff.manual_inputs.frames(), 13);
            assert_eq!(handoff.combined_inputs.frames(), target_frame + 13);

            let mut verified = HashMachine::default();
            let mut vcursor = InputCursor::new(&handoff.combined_inputs);
            while vcursor.take(64, &mut keys) > 0 {
                verified.run_frames(&keys, false).unwrap();
            }
            assert_eq!(verified.digest(), handoff.state);
            assert_eq!(verified.digest(), handoff.save);
            assert_eq!(owner_badge(false), "REPLAY");
        }
    }

    #[test]
    fn prefix_inputs_matches_exact_frame_count_and_preserves_order() {
        let mut inputs = Inputs::default();
        inputs.push(1, 10);
        inputs.push(2, 20);
        inputs.push(4, 30);

        let p = prefix_inputs(&inputs, 15);
        assert_eq!(p.frames(), 15);
        assert_eq!(p.runs(), &[(1, 10), (2, 5)]);
    }
}
