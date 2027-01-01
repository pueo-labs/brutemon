//! An owned native worker dies with both pipes open. No Stop or EOF flush.
#[path = "support/scratch.rs"]
mod scratch;

use pokebrute::{
    client::Client,
    control::Owner,
    protocol::{self, Command, Reply, Segment},
    session::{
        self,
        goals::{self, Report, Request, State},
    },
};
use std::{
    fs,
    io::{BufReader, Write},
    path::{Path, PathBuf},
    process::{Command as Process, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

const EXE: &str = env!("CARGO_BIN_EXE_brutemon");
const OWNER: Owner = Owner::Manual;

fn request(action: &str, from: Option<&Report>) -> Request {
    Request {
        action: action.into(),
        level: (action == "start").then_some(100),
        expect: from.map(|r| r.token.clone()),
    }
}

fn advance(epoch: u64) -> Command {
    Command::Run {
        segments: vec![Segment {
            keys: 0,
            frames: 120,
        }],
        epoch,
        owner: OWNER,
        video: false,
        observe: true,
    }
}

fn checked(reply: Reply) -> Reply {
    assert!(reply.header.error.is_none());
    assert!(reply.header.save_error.is_none());
    assert!(reply.header.recovery.is_none());
    assert_eq!(reply.header.revision, 0);
    reply
}

fn interrupt(dir: &Path, backend: &Path, paused: &Report) -> (String, Reply) {
    // Client::drop closes stdin and gives the worker time to publish. Keep
    // pipes open instead and terminate only this child's process handle.
    let mut cmd = Process::new(EXE);
    cmd.env_clear();
    for key in [
        "SystemRoot",
        "WINDIR",
        "TEMP",
        "TMP",
        "TMPDIR",
        "LANG",
        "LC_ALL",
    ] {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    let mut child = cmd
        .arg("worker")
        .arg("--session")
        .arg(dir)
        .arg("--backend")
        .arg(backend)
        .args(["--video", "off"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    thread::scope(|scope| {
        let (stop, signal) = mpsc::channel();
        let reaper = scope.spawn(move || {
            let requested = signal.recv_timeout(Duration::from_secs(30));
            let killed = child.kill();
            let status = child.wait().unwrap();
            assert!(requested.is_ok(), "Worker test interrupted or timed out");
            killed.unwrap();
            assert!(!status.success());
        });
        let mut send = |cmd| {
            serde_json::to_writer(&mut input, &cmd).unwrap();
            input.write_all(b"\n").unwrap();
            input.flush().unwrap();
            checked(protocol::read_reply(&mut output).unwrap())
        };
        let control = send(Command::Control { owner: OWNER });
        assert_eq!(control.header.game_id, paused.game_id);
        let epoch = control.header.epoch;
        let first = send(advance(epoch));
        assert_eq!(first.header.frame, 120);
        let checkpoint = send(Command::Checkpoint {
            owner: OWNER,
            epoch,
            label: "goal-interruption".into(),
        })
        .header
        .checkpoint
        .unwrap();
        let after = send(advance(epoch));
        assert_eq!(after.header.frame, 240);
        assert!(!after.memory.is_empty());
        let locked = goals::run(dir, request("resume", Some(paused))).unwrap_err();
        assert!(locked.to_string().contains("already owned"));
        stop.send(()).unwrap();
        reaper.join().unwrap();
        (checkpoint, after)
    })
}

#[test]
#[ignore = "Requires private Yellow and LeafGreen fixtures and POKEBRUTE_BACKEND"]
fn abrupt_worker_exit_preserves_paused_goal_and_checkpoint() {
    let backend =
        PathBuf::from(std::env::var_os("POKEBRUTE_BACKEND").expect("set POKEBRUTE_BACKEND"));
    for file in ["yellow.gb", "leafgreen.gba"] {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".local/fixtures")
            .join(file.split('.').next().unwrap());
        let rom = fixture.join(file);
        let save = fixture.join("progress.sav");
        let original = fs::read(&save).unwrap();
        let rom_hash = pokebrute::game::sha256(&fs::read(&rom).unwrap());
        let scratch = scratch::Scratch::new();
        let dir = session::prepare(&rom, Some(&save), &scratch.0).unwrap();
        let status = || goals::run(&dir, request("status", None)).unwrap();
        let idle = status();
        let active = goals::run(&dir, request("start", Some(&idle))).unwrap();
        let paused = goals::run(&dir, request("pause", Some(&active))).unwrap();
        assert_eq!(paused.state, State::Paused);
        let (checkpoint, after) = interrupt(&dir, &backend, &paused);
        assert!(status() == paused);
        assert!(goals::run(&dir, request("resume", Some(&active))).is_err());
        assert!(status() == paused);

        let mut worker = Client::spawn_headless(Path::new(EXE), &dir, &backend).unwrap();
        let fresh = checked(worker.request(Command::Control { owner: OWNER }).unwrap());
        assert_eq!(fresh.header.frame, 0);
        let epoch = fresh.header.epoch;
        let restored = checked(
            worker
                .request(Command::Restore {
                    checkpoint,
                    owner: OWNER,
                    epoch,
                    instead_of: None,
                })
                .unwrap(),
        );
        assert_eq!(restored.header.frame, 120);
        assert!(restored.header.epoch > epoch);
        let stale = worker.request(advance(epoch)).unwrap();
        assert!(stale.header.error.is_some());
        assert_eq!(stale.header.frame, restored.header.frame);
        let replay = checked(worker.request(advance(restored.header.epoch)).unwrap());
        assert_eq!(after.header.frame, replay.header.frame);
        assert!(
            after.memory == replay.memory,
            "{file} paired snapshots diverged"
        );
        worker.stop().unwrap();
        drop(worker);

        assert!(status() == paused);
        let resume = request("resume", Some(&paused));
        let resumed = goals::run(&dir, resume.clone()).unwrap();
        assert_eq!(resumed.events, 3);
        assert_eq!(resumed.state, State::Active);
        assert!(!resumed.authorizes_input);
        assert!(goals::run(&dir, resume).unwrap() == resumed);
        assert!(status() == resumed);
        assert_eq!(session::newest_revision(&dir).unwrap(), 0);
        assert!(session::Session::open(&dir).unwrap().newest_save() == original);
        assert!(fs::read(save).unwrap() == original);
        assert!(pokebrute::game::sha256(&fs::read(rom).unwrap()) == rom_hash);
    }
}
