//! Played Crystal milestone control. An observer and coach may add reports,
//! never input frames or changes to the session's saved data.
#[path = "support/scratch.rs"]
mod scratch;

use pokebrute::{
    run_proof::RunProof,
    session,
    world_state::{Cache, PREFIX},
};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

struct Episode {
    proof: RunProof,
    result: Value,
    save: Vec<u8>,
    watched: bool,
}

fn play(root: &Path, args: &[&str]) -> Episode {
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/crystal/crystal.gbc");
    let dir = session::prepare(&rom, None, root).unwrap();
    let executable = PathBuf::from(env!("CARGO_BIN_EXE_brutemon"));
    let output = Command::new(executable)
        .args(["episode", "--session"])
        .arg(&dir)
        .args(["--until", "poke-balls"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Episode failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    let mut views = Cache::default();
    let mut watched = false;
    let mut reports = Vec::new();
    for line in String::from_utf8_lossy(&output.stderr).lines() {
        if let Some(payload) = line.strip_prefix(PREFIX) {
            views.apply(payload.as_bytes()).unwrap();
            watched |= views.latest().is_some();
        }
        if let Some(payload) = line.strip_prefix("@advice ") {
            reports.push(serde_json::from_str::<Value>(payload).unwrap());
        }
    }
    if args.contains(&"--world-stream") {
        assert!(watched);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0], result["advice"][0]);
    } else {
        assert!(reports.is_empty());
    }
    Episode {
        proof: RunProof::read(&fs::read(dir.join("run-proof.json")).unwrap()).unwrap(),
        result,
        save: fs::read(dir.join("working.sav")).unwrap(),
        watched,
    }
}

fn compare(control: &Episode, observed: &Episode) {
    assert_eq!(observed.proof.frames, control.proof.frames);
    assert!(observed.proof.inputs == control.proof.inputs);
    assert!(observed.save == control.save);
    assert_eq!(observed.proof.milestones.len(), 1);
    assert_eq!(observed.proof.milestones, control.proof.milestones);
    assert_eq!(observed.result["losses"], control.result["losses"]);
}

#[test]
#[ignore = "Requires the private Crystal 1.1 fixture and POKEBRUTE_BACKEND"]
fn watching_and_asking_for_a_next_step_leave_play_and_proof_unchanged() {
    let root = scratch::Scratch::new();
    let control = play(&root.0, &[]);
    assert!(!control.watched);
    assert!(control.result.get("advice").is_none());
    let coached = play(&root.0, &["--world-stream", "--advisor", "script"]);
    compare(&control, &coached);
    let review = &coached.result["advice"][0];
    assert_eq!(review["authorizes_input"], false);
    assert_eq!(review["frame"], review["world"]["cursor"]["frame"]);
    assert_eq!(review["status"], "script");
    let index = review["choice"].as_u64().unwrap() as usize;
    assert_eq!(review["script_option"], index);
    assert_eq!(review["options"][index]["eligible"], true);
    assert_eq!(review["options"][index]["authorizes_input"], false);
}

#[test]
#[ignore = "Requires the private Crystal 1.1 fixture and POKEBRUTE_BACKEND"]
fn closed_and_unread_observer_pipes_do_not_prevent_checkpoint_publication() {
    use std::{
        process::Stdio,
        thread,
        time::{Duration, Instant},
    };

    let root = scratch::Scratch::new();
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/crystal/crystal.gbc");
    let mut previous: Option<RunProof> = None;
    for close in [true, false] {
        let dir = session::prepare(&rom, None, &root.0).unwrap();
        let summary = dir.join("advice-test-output.json");
        let mut child = Command::new(env!("CARGO_BIN_EXE_brutemon"))
            .args(["episode", "--session"])
            .arg(&dir)
            .args([
                "--until",
                "poke-balls",
                "--advisor",
                "script",
                "--world-stream",
            ])
            .stdout(fs::File::create(&summary).unwrap())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if close {
            drop(child.stderr.take());
        }
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(
                    status.success(),
                    "Episode could not publish with a blocked or closed observer"
                );
                break;
            }
            if start.elapsed() > Duration::from_secs(600) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("An unresponsive spectator stalled the command");
            }
            thread::sleep(Duration::from_millis(100));
        }
        let output: Value = serde_json::from_slice(&fs::read(summary).unwrap()).unwrap();
        assert_eq!(output["advice"][0]["status"], "script");
        let proof = RunProof::read(&fs::read(dir.join("run-proof.json")).unwrap()).unwrap();
        assert_eq!(proof.milestones.len(), 1);
        if let Some(first) = previous {
            assert_eq!(proof.milestones, first.milestones);
            assert!(proof.inputs == first.inputs);
        }
        previous = Some(proof);
    }
}
