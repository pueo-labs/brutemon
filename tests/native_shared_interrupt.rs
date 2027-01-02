//! Cross-process interruption at observable boundaries. Only disposable
//! sessions are played. Private paths, observations and tokens stay local.
#[path = "support/scratch.rs"]
mod scratch;

use pokebrute::{
    client::Client,
    game::{self, Dvs},
    ledger::{Key, Ledger},
    observation::Observation,
    protocol::Segment,
    routine::{Driver, WorkerDriver, continue_saved_game},
    session::{self, Session},
    skill::{Milestone, SkillContext},
    world_state::{
        Cache, Cursor, Kind, PREFIX, Packet,
        decisions::{Context, Decision},
    },
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const EXE: &str = env!("CARGO_BIN_EXE_brutemon");
const WAIT: Duration = Duration::from_secs(180);

fn backend() -> PathBuf {
    std::env::var_os("POKEBRUTE_BACKEND")
        .expect("Set POKEBRUTE_BACKEND")
        .into()
}

fn fixture(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(".local/fixtures")
        .join(file)
}

struct Peer {
    child: Child,
    output: mpsc::Receiver<Value>,
}

impl Peer {
    fn start(root: &Path) -> Self {
        let mut child = Command::new(EXE)
            .arg("mcp")
            .env("POKEBRUTE_SESSIONS", root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (send, output) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if send.send(serde_json::from_str(&line).unwrap()).is_err() {
                    break;
                }
            }
        });
        Self { child, output }
    }

    fn send(&mut self, message: Value) {
        let input = self.child.stdin.as_mut().unwrap();
        writeln!(input, "{message}").unwrap();
        input.flush().unwrap();
    }

    fn begin(&mut self, id: u64, tool: &str, arguments: Value, progress: bool) {
        let mut meta = json!({"io.modelcontextprotocol/protocolVersion":"2026-07-28",
            "io.modelcontextprotocol/clientCapabilities":{}});
        if progress {
            meta["progressToken"] = json!("interrupted");
        }
        self.send(json!({"jsonrpc":"2.0","method":"tools/call","id":id,
            "params":{"_meta":meta,"name":tool,"arguments":arguments}}));
    }

    fn next(&self, deadline: Instant) -> Value {
        let reply = self
            .output
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("MCP response");
        assert!(reply["jsonrpc"] == "2.0");
        reply
    }

    fn call(&mut self, id: u64, tool: &str, arguments: Value) -> Value {
        self.begin(id, tool, arguments, false);
        let reply = self.next(Instant::now() + WAIT);
        assert!(reply["id"] == id, "unexpected result or late progress");
        assert!(reply["result"]["isError"] == false);
        reply["result"]["structuredContent"].clone()
    }

    // Ping is handled on the server's input thread after cancellation. A
    // notification already being written can precede the pong, never follow it.
    fn cancel(&mut self, id: u64) {
        self.send(
            json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":id}}),
        );
        self.send(
            json!({"jsonrpc":"2.0","method":"ping","id":"barrier","params":{"_meta":{
            "io.modelcontextprotocol/protocolVersion":"2026-07-28",
            "io.modelcontextprotocol/clientCapabilities":{}}}}),
        );
        let deadline = Instant::now() + WAIT;
        loop {
            let reply = self.next(deadline);
            if reply["id"] == "barrier" {
                assert!(reply["result"].is_object());
                return;
            }
            assert!(
                reply["method"] == "notifications/progress"
                    && reply["params"]["progressToken"] == "interrupted",
                "cancelled job returned a result"
            );
            if let Some(data) = reply["params"]["message"]
                .as_str()
                .and_then(|s| s.strip_prefix(PREFIX))
            {
                assert_ne!(
                    serde_json::from_str::<Packet>(data).unwrap().kind,
                    Kind::Closed,
                    "expected to interrupt the stream before its terminal packet"
                );
            }
        }
    }

    fn finish(mut self) {
        drop(self.child.stdin.take());
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(exit) = self.child.try_wait().unwrap() {
                assert!(exit.success());
                break;
            }
            assert!(Instant::now() < deadline, "MCP shutdown timed out");
            thread::sleep(Duration::from_millis(20));
        }
        assert!(
            matches!(
                self.output.recv_timeout(WAIT),
                Err(mpsc::RecvTimeoutError::Disconnected)
            ),
            "late MCP reply or progress after cancellation"
        );
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        // Give the server time to stop its own commands, even on test failure.
        let end = Instant::now() + Duration::from_secs(12);
        while self.child.try_wait().is_ok_and(|s| s.is_none()) && Instant::now() < end {
            thread::sleep(Duration::from_millis(20));
        }
        if self.child.try_wait().is_ok_and(|s| s.is_none()) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn reopened(dir: &Path) -> Session {
    let deadline = Instant::now() + WAIT;
    loop {
        match Session::open(dir) {
            Ok(session) => return session,
            Err(e) if e.to_string().contains("already owned") && Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(25))
            }
            Err(_) => panic!("session did not reopen cleanly after cancellation"),
        }
    }
}

#[track_caller]
fn cli(dir: &Path, args: &[&str]) -> Value {
    let run = Command::new(EXE)
        .args(["starter-search", "--session"])
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(run.status.success(), "starter CLI refused a valid request");
    serde_json::from_slice(&run.stdout).unwrap()
}

#[test]
#[ignore = "Needs private Crystal pre-starter progress and POKEBRUTE_BACKEND"]
fn cancelled_mcp_batch_keeps_charges_and_cli_resumes_from_the_surviving_ledger() {
    let root = scratch::Scratch::new();
    let rom = fixture("crystal/crystal.gbc");
    let save = fixture("crystal/progress.sav");
    let source = fs::read(&rom).unwrap();
    let original = fs::read(&save).unwrap();
    let dir = session::prepare(&rom, Some(&save), &root.0).unwrap();
    let initial = fs::read(dir.join("working.sav")).unwrap();
    let first = cli(&dir, &["--attempts", "1", "--target", "best"]);
    let checkpoint = first["report"]["base_checkpoint"].as_str().unwrap();
    let mut peer = Peer::start(&root.0);
    let mut request = json!({"session":dir,"attempts":4096,"target":"best","checkpoint":checkpoint,
        "workers":2,"admission":"fixed","share_allowance":true,"allowance":4097,"preview":true,"max_seconds":180});
    let quote = peer.call(1, "starter_search", request.clone());
    let token = quote["token"].as_str().unwrap();
    let ledger_id = quote["ledger"].as_str().unwrap();
    assert!(first["report"]["ledger"]["key"] == ledger_id);
    let path = dir.join("ledger").join(format!("{ledger_id}.jsonl"));
    let seed = fs::read(&path).unwrap();
    request.as_object_mut().unwrap().remove("preview");
    request["expect"] = json!(token);
    peer.begin(2, "starter_search", request, true);
    // Wait for both the reservation and a published line of new outcomes.
    // Do not assume how many attempts run before the signal reaches the child.
    let deadline = Instant::now() + WAIT;
    loop {
        if fs::metadata(&path).unwrap().len() > seed.len() as u64 {
            let bytes = fs::read(&path).unwrap();
            if bytes[seed.len()..].contains(&b'\n') {
                let charge = session::allowance::status(&dir, checkpoint).unwrap();
                assert_eq!(charge["charged"], 4096);
                break;
            }
        }
        while let Ok(message) = peer.output.try_recv() {
            assert!(
                message["method"] == "notifications/progress",
                "search ended before interruption"
            );
        }
        assert!(Instant::now() < deadline, "no published search progress");
        thread::sleep(Duration::from_millis(20));
    }
    peer.cancel(2);
    let lock = reopened(&dir);
    let surviving = fs::read(&path).unwrap();
    assert!(surviving.starts_with(&seed));
    let header: Value =
        serde_json::from_slice(surviving.split(|b| *b == b'\n').next().unwrap()).unwrap();
    let key: Key = serde_json::from_value(header["key"].clone()).unwrap();
    let played = Ledger::<Dvs>::open(&dir, &key).unwrap().played();
    let count = (0..=4096).filter(|&delay| played.contains(delay)).count();
    assert!((2..4097).contains(&count));
    let next_delay = played.span(0, 1).start;
    let page = peer.call(3, "session", json!({"session":dir,"receipts":"allowances"}));
    assert_eq!(page["entries"][0]["remaining"], 1);
    assert_eq!(page["authorizes_input"], false);
    assert_eq!(lock.revision(), 0);
    drop(lock);

    let args = [
        "--checkpoint",
        checkpoint,
        "--target",
        "best",
        "--attempts",
        "4096",
        "--workers",
        "2",
        "--admission",
        "fixed",
        "--share-allowance",
        "--allowance",
        "4097",
    ];
    let stale = Command::new(EXE)
        .args(["starter-search", "--session"])
        .arg(&dir)
        .args(args)
        .args(["--expect", token])
        .output()
        .unwrap();
    assert!(!stale.status.success() && String::from_utf8_lossy(&stale.stderr).contains("stale"));
    assert!(fs::read(&path).unwrap() == surviving);
    let tail = cli(&dir, &[&args[..], &["--preview"]].concat());
    assert_eq!(tail["batch"], 1);
    assert_eq!(tail["charged_before"], 4096);
    assert!(tail["history_sha256"] == game::sha256(&surviving));
    let final_spend = cli(
        &dir,
        &[&args[..], &["--expect", tail["token"].as_str().unwrap()]].concat(),
    );
    let report = &final_spend["report"];
    assert_eq!(report["attempts"][0]["delay"], next_delay);
    assert_eq!(report["ledger"]["new"], 1);
    assert_eq!(report["ledger"]["repeated"], 0);
    assert_eq!(report["ledger"]["conflicts"], 0);
    assert_eq!(report["ledger"]["cumulative"]["attempts"], count + 1);
    assert!(fs::read(&path).unwrap().starts_with(&surviving));
    let balance = peer.call(
        4,
        "session",
        json!({"session":dir,"allowance_checkpoint":checkpoint}),
    );
    assert_eq!(balance["charged"], 4097);
    assert_eq!(balance["remaining"], 0);
    peer.finish();
    assert_eq!(session::newest_revision(&dir).unwrap(), 0);
    assert!(fs::read(dir.join("working.sav")).unwrap() == initial);
    assert!(fs::read(rom).unwrap() == source);
    assert!(fs::read(save).unwrap() == original);
}

fn interrupted_view(dir: &Path) -> Vec<u8> {
    let mut peer = Peer::start(dir.parent().unwrap());
    peer.begin(
        7,
        "reach",
        json!({"session":dir,"until":"day-care","max_seconds":180,"world_stream":true}),
        true,
    );
    let deadline = Instant::now() + WAIT;
    let bytes = loop {
        let event = peer.next(deadline);
        assert!(
            event["method"] == "notifications/progress",
            "reach ended before a snapshot"
        );
        assert!(event["params"]["progressToken"] == "interrupted");
        if let Some(data) = event["params"]["message"]
            .as_str()
            .unwrap()
            .strip_prefix(PREFIX)
        {
            let packet: Packet = serde_json::from_str(data).unwrap();
            assert_eq!(packet.kind, Kind::Snapshot);
            assert!(!packet.authorizes_input);
            break data.as_bytes().to_owned();
        }
    };
    peer.cancel(7);
    let lock = reopened(dir);
    assert_eq!(lock.revision(), 0);
    let latest = peer.call(8, "session", json!({"session":dir,"receipts":"goal"}));
    assert!(latest["last"].is_null());
    assert_eq!(latest["authorizes_input"], false);
    peer.finish();
    bytes
}

// Use the exact supervisor turn for advice. A rate-limited display packet
// must never substitute for the paired observation used to build the menu.
fn boot(dir: &Path) -> (Client, Cursor, Observation, Vec<u8>) {
    let mut client = Client::spawn_headless(Path::new(EXE), dir, &backend()).unwrap();
    client.track_turns().unwrap();
    let mut driver = WorkerDriver::start(&mut client).unwrap();
    continue_saved_game(&mut driver, 8000).unwrap();
    let (sender, receiver) = mpsc::channel();
    driver
        .client
        .watch_world(move |packet| {
            sender
                .send(serde_json::to_vec(packet).unwrap())
                .map_err(|_| std::io::ErrorKind::BrokenPipe.into())
        })
        .unwrap();
    let observation = driver.run(&[Segment { keys: 0, frames: 4 }]).unwrap();
    let bytes = receiver.recv_timeout(WAIT).unwrap();
    let cursor = client.current_turn().unwrap();
    assert_eq!(cursor.frame, observation.frame);
    (client, cursor, observation, bytes)
}

#[test]
#[ignore = "Needs the private Crystal starter result and POKEBRUTE_BACKEND"]
fn interrupted_mcp_world_cannot_seed_a_new_worker_or_reuse_its_advice() {
    let root = scratch::Scratch::new();
    let rom = fixture("crystal/crystal.gbc");
    let save = fixture("crystal-shiny/shiny-cyndaquil.sav");
    let original = fs::read(&save).unwrap();
    let hash = game::sha256(&fs::read(&rom).unwrap());
    let dir = session::prepare(&rom, Some(&save), &root.0).unwrap();
    let initial = fs::read(dir.join("working.sav")).unwrap();
    let (mut earlier, old_turn, old_obs, _) = boot(&dir);
    earlier.stop().unwrap();
    assert!(earlier.current_turn().is_none());
    drop(earlier);

    let interrupted = interrupted_view(&dir);
    let mut old = Cache::default();
    old.apply(&interrupted).unwrap();
    let stream = old.latest().unwrap().cursor.stream_id.clone();
    let (mut worker, turn, obs, snapshot) = boot(&dir);
    let mut current = Cache::default();
    current.apply(&snapshot).unwrap();
    let view = current.latest().unwrap();
    assert!(view.cursor.stream_id != stream);
    assert!(view.cursor.stream_id != turn.stream_id);
    assert_eq!(view.cursor.frame, turn.frame);
    assert!(old.apply(&snapshot).is_err());
    assert!(old.latest().is_none());
    assert!(current.apply(&interrupted).is_err());
    assert!(current.latest().is_none());

    // Replay the old request locally now so an elapsed timeout cannot hide
    // an identity error. Both real workers returned the same frame and epoch.
    assert!(old_turn.stream_id != turn.stream_id);
    assert_eq!(old_turn.epoch, turn.epoch);
    assert_eq!(old_turn.frame, turn.frame);
    assert_eq!(old_turn.revision, turn.revision);
    assert_eq!(old_turn.sequence, turn.sequence);
    let skills = SkillContext {
        save_revision: Some(turn.revision),
        ..SkillContext::default()
    };
    let fresh = Context {
        cursor: &turn,
        observation: &obs,
        skills: &skills,
        goal: Milestone::ZephyrBadge,
        remaining_frames: 100_000,
    };
    let stale = Decision::capture(Context {
        cursor: &old_turn,
        observation: &old_obs,
        ..fresh
    })
    .unwrap();
    let live = Decision::capture(fresh).unwrap();
    assert!(stale.options() == live.options());
    let index = live
        .options()
        .iter()
        .position(|o| o["eligible"] == true)
        .unwrap();
    let reply = |decision: &Decision| {
        serde_json::to_vec(&json!({"decision_id":decision.decision_id(),"option_index":index}))
            .unwrap()
    };
    let old_reply = reply(&stale);
    assert!(
        stale
            .validate(fresh, &old_reply)
            .unwrap_err()
            .to_string()
            .contains("Stale skill suggestion")
    );
    let new_reply = reply(&live);
    let suggestion = live.validate(fresh, &new_reply).unwrap();
    assert!(!suggestion.authorizes_input);
    assert!(worker.current_turn().as_ref() == Some(&turn));
    worker.stop().unwrap();
    assert_eq!(session::newest_revision(&dir).unwrap(), 0);
    assert!(fs::read(dir.join("working.sav")).unwrap() == initial);
    assert!(fs::read(save).unwrap() == original);
    assert!(game::sha256(&fs::read(rom).unwrap()) == hash);
}
