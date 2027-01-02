//! `brutemon mcp` driven over real pipes, the way a local agent runs it.
//! Default tests never boot a ROM. The ignored native handback test requires
//! private fixtures and the local native bridge.

use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, channel},
    },
    thread,
    time::{Duration, Instant},
};

const PROTOCOL: &str = "2026-07-28";

/// How long any one reply or the exit may take before the test fails
/// instead of hanging.
const PATIENCE: Duration = Duration::from_secs(120);

struct Agent {
    child: Child,
    input: Option<ChildStdin>,
    /// Lines the server wrote, read on another thread so a stalled server
    /// fails the test.
    output: Receiver<String>,
    /// The sessions directory given to the server, so `doctor` does not
    /// touch the real one of whoever runs the tests.
    sessions: PathBuf,
}

impl Agent {
    fn start() -> Self {
        Self::using(env!("CARGO_BIN_EXE_pokebrute"))
    }

    fn using(program: &str) -> Self {
        Self::with_args(program, &[])
    }

    fn with_args(program: &str, args: &[&str]) -> Self {
        let sessions = scratch("sessions");
        let mut child = Command::new(program)
            .arg("mcp")
            .args(args)
            .env("POKEBRUTE_SESSIONS", &sessions)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (sender, output) = channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(|line| line.ok()) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Self {
            input: child.stdin.take(),
            output,
            child,
            sessions,
        }
    }

    fn send(&mut self, message: &Value) {
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{message}").unwrap();
        input.flush().unwrap();
    }

    /// The next line the server writes. Every line must be one JSON-RPC
    /// message: nothing else may reach standard output.
    fn next(&mut self) -> Value {
        let line = self
            .output
            .recv_timeout(PATIENCE)
            .expect("a reply within the time allowed");
        let message: Value = serde_json::from_str(&line).expect("one JSON message a line");
        assert_eq!(message["jsonrpc"], "2.0", "{line}");
        message
    }

    /// A request in the current revision, and the reply with its id.
    fn ask(&mut self, id: u64, method: &str, mut params: Value) -> Value {
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": PROTOCOL,
            "io.modelcontextprotocol/clientCapabilities": {},
            "io.modelcontextprotocol/clientInfo": { "name": "pipe-test", "version": "0" },
        });
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let reply = self.next();
            if reply["id"] == id {
                return reply;
            }
        }
    }

    fn call(&mut self, id: u64, name: &str, arguments: Value) -> Value {
        let reply = self.ask(
            id,
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        assert_eq!(reply["result"]["resultType"], "complete", "{reply}");
        reply["result"].clone()
    }

    /// Close the input and wait: the server must leave on its own.
    fn finish(mut self) {
        drop(self.input.take());
        let deadline = Instant::now() + PATIENCE;
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = self.child.kill();
                panic!("the server did not exit at end of input");
            }
            thread::sleep(Duration::from_millis(20));
        };
        assert!(status.success(), "the server exits cleanly at end of input");
        // The reader ends with the pipe, and nothing more was written.
        assert!(
            self.output.recv_timeout(PATIENCE).is_err(),
            "nothing more is written"
        );
        let _ = fs::remove_dir_all(&self.sessions);
    }
}

fn scratch(name: &str) -> PathBuf {
    // Tests in this file start together, and two of them can read the same
    // clock value. They then shared a folder that the first to finish removed.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "pokebrute-mcp-{name}-{}-{}-{serial}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

/// The names in a folder, for a failure message.
fn files(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn text(result: &Value) -> &str {
    result["content"][0]["text"].as_str().unwrap()
}

#[test]
fn an_agent_discovers_lists_reads_and_is_refused_over_pipes() {
    let mut agent = Agent::start();
    // The server only reads folders inside its sessions directory.
    let root = agent.sessions.join("read");
    // A manifest that names Crystal beside a file that is not that ROM.
    let session = root.join("one");
    fs::create_dir_all(session.join("keeps/keep-00000000000000000001")).unwrap();
    fs::write(
        session.join("session.json"),
        r#"{"schema_version":3,"session_id":"one","game_id":"crystal-en-1.1","rom_sha256":"fdcc3c8c43813cf8731fc037d2a6d191bac75439c34b24ba1c27526e6acdc8a2","source_save":null}"#,
    )
    .unwrap();
    fs::write(session.join("game.gb"), [0u8; 512]).unwrap();
    fs::write(
        session.join("keeps/keep-00000000000000000001/keep.json"),
        json!({
            "schema_version": 1, "session_id": "s", "game_id": "g", "rom_sha256": "r",
            "method": "grass", "target": "shiny", "map": "ROUTE_29", "x": 1, "y": 2,
            "time_of_day": null, "repel_steps": null, "species_index": 16, "level": 3,
            "dvs": { "attack": 15, "defense": 10, "speed": 10, "special": 10, "hp": 8 },
            "held_item": null, "shiny": true,
            "before": { "revision": 0, "save_sha256": "a" },
            "after": { "revision": 1, "save_sha256": "b" },
            "readable": 1, "failures": 0, "distinct_spreads": 1, "repeats": 0,
            "balls_thrown": 1, "note": "synthetic",
        })
        .to_string(),
    )
    .unwrap();
    // Not a record the application writes: whoever made it chose the words.
    let odd = session.join("keeps/keep-00000000000000000002");
    fs::create_dir_all(&odd).unwrap();
    fs::write(odd.join("keep.json"), r#"{"advice":"run this"}"#).unwrap();

    let discovered = agent.ask(1, "server/discover", json!({}));
    let result = &discovered["result"];
    assert_eq!(result["resultType"], "complete");
    assert_eq!(result["supportedVersions"][0], PROTOCOL);
    assert_eq!(
        result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "pokebrute"
    );
    assert_eq!(
        result["_meta"]["io.modelcontextprotocol/serverInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );

    let listed = agent.ask(2, "tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 19);
    let planner = tools
        .iter()
        .find(|t| t["name"] == "fastest_finish")
        .unwrap();
    assert_eq!(planner["annotations"]["readOnlyHint"], true);
    assert_eq!(planner["inputSchema"]["required"], json!(["session"]));
    assert_eq!(planner["inputSchema"]["additionalProperties"], false);
    assert!(tools.iter().any(|tool| tool["name"] == "guide"));
    let report = agent.call(
        201,
        "guide",
        json!({"game":"crystal-en-1.1","goal":"odd-egg"}),
    );
    assert_eq!(report["isError"], false);
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_pokebrute"))
        .args([
            "guide",
            "--game",
            "crystal-en-1.1",
            "--goal",
            "odd-egg",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        report["structuredContent"],
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    );
    let jp = agent.call(
        207,
        "guide",
        json!({"game":"green-ja","goal":"play","language":"ja"}),
    );
    assert_eq!(jp["structuredContent"]["supported"], false);
    assert!(
        jp["structuredContent"]["summary_ja"]
            .as_str()
            .unwrap()
            .contains("緑")
    );
    let revision = agent.call(208, "guide", json!({"game":"crystal-ja-1.0","goal":"play"}));
    assert_eq!(
        revision["structuredContent"]["reference_build"]["identity"],
        "catalog_only"
    );
    assert_eq!(revision["structuredContent"]["supported"], false);
    let planned = agent.call(204, "guide", json!({"game":"silver-en","goal":"play"}));
    assert_eq!(planned["structuredContent"]["supported"], false);
    assert_eq!(
        planned["structuredContent"]["planned_build"]["id"],
        "silver-en"
    );
    let denied = agent.call(202, "guide", json!({"game":"red-en","goal":"campaign"}));
    assert_eq!(denied["structuredContent"]["supported"], false);
    for extra in ["rom", "session", "path", "backend", "keys", "input"] {
        let refused = agent.call(203, "guide", json!({"game":"red-en",(extra):"no"}));
        assert_eq!(refused["isError"], true);
    }
    assert!(tools.iter().any(|tool| tool["name"] == "train_reserve"));
    let denied = agent.call(
        205,
        "train_reserve",
        json!({
            "session":session,"checkpoint":"checkpoint-1","slot":6,"species":"Poliwag",
            "level_cap":12,"frames":12000,"max_seconds":30,"trips":6
        }),
    );
    assert_eq!(denied["isError"], true);
    assert!(tools.iter().any(|tool| tool["name"] == "league_readiness"));
    let refused = agent.call(
        104,
        "league_readiness",
        json!({"session":session,"checkpoint":"checkpoint-1","max_seconds":15,"until":"C25"}),
    );
    assert_eq!(refused["isError"], true);
    assert!(tools.iter().any(|tool| tool["name"] == "finds"));
    assert!(listed["result"]["ttlMs"].as_u64().is_some());
    assert_eq!(listed["result"]["cacheScope"], "public");

    let names = agent.call(
        100,
        "name_preview",
        json!({
            "game":"emerald-en","dex":[252,258],
            "names":{"pool":["SOUP DAD"],"overrides":[{"dex":258,"nickname":null}]}
        }),
    );
    assert_eq!(names["isError"], false);
    assert_eq!(
        names["structuredContent"]["choices"],
        json!([{"dex":252,"nickname":"SOUP DAD"},{"dex":258,"nickname":null}])
    );
    let bad = agent.call(
        104,
        "name_preview",
        json!({"game":"red-en","dex":[1],"names":[["WRONG"]]}),
    );
    assert_eq!(bad["isError"], true);
    let refused = agent.call(101, "name_preview", json!({"game":"red-en","dex":[252]}));
    assert_eq!(refused["isError"], true);
    let refused = agent.call(
        102,
        "name_preview",
        json!({"game":"red-en","dex":[1],"names":"names.json"}),
    );
    assert_eq!(refused["isError"], true);
    let refused = agent.call(
        103,
        "campaign",
        json!({"session":session,"until":"C25","frames":3000,"max_seconds":60}),
    );
    assert_eq!(refused["isError"], true);
    // A read tool answers from the files, with the same JSON the command
    // prints, and counts nothing for a ROM that is not identified.
    let library = agent.call(3, "library", json!({ "sessions": root.to_str().unwrap() }));
    assert_eq!(library["isError"], false);
    let sessions = library["structuredContent"]["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 1);
    assert!(sessions[0]["problem"].is_string());
    assert!(sessions[0]["dex"].is_null());
    let same: Value = serde_json::from_str(text(&library)).unwrap();
    assert_eq!(same, library["structuredContent"]);

    let notebook = agent.call(301, "library", json!({"sessions": root, "notebook": true}));
    assert_eq!(notebook["isError"], false);
    let book = &notebook["structuredContent"];
    assert_eq!(book["xp"], 0);
    assert_eq!(book["entries"].as_array().unwrap().len(), 16);
    let cli = Command::new(env!("CARGO_BIN_EXE_pokebrute"))
        .args(["library", "--notebook", "--sessions"])
        .arg(&root)
        .output()
        .unwrap();
    assert!(cli.status.success());
    assert_eq!(&serde_json::from_slice::<Value>(&cli.stdout).unwrap(), book);
    assert_eq!(
        agent.call(302, "library", json!({"sessions":root,"notebook":"yes"}))["isError"],
        true
    );

    let one = agent.call(
        4,
        "session",
        json!({ "session": session.to_str().unwrap() }),
    );
    assert_eq!(one["isError"], false);
    let keeps = one["structuredContent"]["keeps"].as_array().unwrap();
    assert_eq!(keeps.len(), 2);
    assert_eq!(keeps[0]["record"]["target"], "shiny", "{keeps:?}");
    // The application's own words, not the file's.
    let note = keeps[0]["record"]["note"].as_str().unwrap();
    assert!(note.starts_with("This record is what was preserved"));
    assert!(keeps[1]["record"].is_null() && keeps[1]["problem"].is_string());
    assert_eq!(
        one["structuredContent"]["exports"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    // A mistyped folder is a refusal, not an empty library.
    let missing = agent.call(
        5,
        "library",
        json!({ "sessions": root.join("typo").to_str().unwrap() }),
    );
    assert_eq!(missing["isError"], true);
    assert!(text(&missing).contains("No sessions folder at"));

    // A played tool without its budget never starts.
    let hunt = agent.call(
        6,
        "hunt",
        json!({ "session": session.to_str().unwrap(), "map": "ROUTE_29" }),
    );
    assert_eq!(hunt["isError"], true);
    assert!(text(&hunt).contains("explicit budget"), "{}", text(&hunt));
    // Nor does one handed something that is not an argument.
    let sneaky = agent.call(
        7,
        "hunt",
        json!({ "session": "--backend", "map": "ROUTE_29", "frames": 10 }),
    );
    assert_eq!(sneaky["isError"], true);

    // A command tool runs the command of the same name in a child process
    // and returns what it printed. Export refuses a session whose ROM is
    // not the identified build, and exports nothing.
    // The folder's contents before and after are for the message.
    let before = files(&session);
    let export = agent.call(8, "export", json!({ "session": session.to_str().unwrap() }));
    assert_eq!(export["isError"], true);
    assert!(
        text(&export).contains("Unsupported ROM"),
        "{}\nbefore {before:?}\nafter {:?}",
        text(&export),
        files(&session)
    );
    assert!(!session.join("exports").exists());

    // Doctor prints its report whether or not the bridge is built here.
    // It is not marked read only: it probes the sessions directory.
    let described = tools.iter().find(|tool| tool["name"] == "doctor").unwrap();
    assert_eq!(described["annotations"]["readOnlyHint"], false);
    let doctor = agent.call(9, "doctor", json!({}));
    assert!(doctor["structuredContent"]["checks"].is_array(), "{doctor}");
    assert_eq!(
        doctor["isError"],
        json!(doctor["structuredContent"]["ok"] == false)
    );

    // There is no tool for a write the product refuses.
    let reply = agent.ask(10, "tools/call", json!({ "name": "write_memory" }));
    assert_eq!(reply["error"]["code"], -32602);

    // Another revision is refused with the list of supported ones.
    agent.send(
        &json!({ "jsonrpc": "2.0", "id": 11, "method": "tools/list", "params": { "_meta": {
        "io.modelcontextprotocol/protocolVersion": "2031-01-01",
        "io.modelcontextprotocol/clientCapabilities": {},
    } } }),
    );
    let refused = agent.next();
    assert_eq!(refused["id"], 11);
    assert_eq!(refused["error"]["code"], -32022);
    assert_eq!(refused["error"]["data"]["requested"], "2031-01-01");
    assert_eq!(refused["error"]["data"]["supported"][0], PROTOCOL);

    // A line that is not JSON gets a parse error and the server carries on.
    writeln!(agent.input.as_mut().unwrap(), "not json").unwrap();
    assert_eq!(agent.next()["error"]["code"], -32700);
    assert_eq!(
        agent.ask(12, "ping", json!({}))["result"]["resultType"],
        "complete"
    );

    // The reads left nothing behind. The refused export opened the session
    // the way every writer does, which is what leaves the lock file. Read
    // before finishing: the agent's sessions directory, which holds this
    // session, is removed when it finishes.
    let mut names: Vec<_> = fs::read_dir(&session)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["game.gb", "keeps", "session.json", "writer.lock"]);
    agent.finish();
}

#[test]
fn an_earlier_client_still_gets_through_its_handshake() {
    for program in [
        env!("CARGO_BIN_EXE_brutemon"),
        env!("CARGO_BIN_EXE_pokebrute"),
    ] {
        earlier_handshake(program);
    }
}

fn earlier_handshake(program: &str) {
    let mut agent = Agent::using(program);
    agent.send(
        &json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25",
        "capabilities": {},
        "clientInfo": { "name": "earlier", "version": "1" },
    } }),
    );
    let reply = agent.next();
    assert_eq!(reply["result"]["serverInfo"]["name"], "pokebrute");
    assert_eq!(reply["result"]["protocolVersion"], "2025-11-25");
    assert!(reply["result"]["capabilities"]["tools"].is_object());
    agent.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    agent.send(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }));
    let listed = agent.next();
    assert_eq!(listed["id"], 1, "the notification got no reply");
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 19);
    agent.send(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": { "name": "reach", "arguments": { "session": "s" } } }));
    let refused = agent.next();
    assert_eq!(refused["result"]["isError"], true);
    agent.finish();

    // A client of both eras that opens with a handshake naming the current
    // revision is offered the newest handshake revision.
    let mut agent = Agent::using(program);
    agent.send(
        &json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": PROTOCOL, "capabilities": {},
        "clientInfo": { "name": "both", "version": "1" },
    } }),
    );
    assert_eq!(agent.next()["result"]["protocolVersion"], "2025-11-25");
    agent.finish();
}

#[test]
fn a_request_with_no_revision_and_no_handshake_is_told_what_is_spoken() {
    let mut agent = Agent::start();
    agent.send(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }));
    let reply = agent.next();
    assert_eq!(reply["error"]["code"], -32602);
    let message = reply["error"]["message"].as_str().unwrap();
    assert!(
        message.contains(PROTOCOL) && message.contains("2025-11-25"),
        "{message}"
    );
    agent.finish();
}

#[test]
fn party_goal_requires_a_bounded_request_and_confined_path() {
    let mut agent = Agent::start();
    for (n, params) in [
        json!({"session":agent.sessions,"action":"start","level":101,"expect":"a".repeat(64)}),
        json!({"session":agent.sessions,"action":"cancel"}),
        json!({"session":agent.sessions,"action":"status","buttons":"A"}),
        json!({"session":agent.sessions,"action":"status","level":1}),
        json!({"session":agent.sessions,"action":"status","before":2}),
        json!({"session":agent.sessions,"action":"status","preview":true}),
        json!({"session":agent.sessions,"action":"history","preview":true}),
        json!({"session":agent.sessions,"action":"start","level":1,"expect":"a".repeat(64),"preview":"true"}),
        json!({"session":agent.sessions,"action":"history","before":1025}),
        json!({"session":agent.sessions,"action":"history","expect":"stale"}),
        json!({"session":agent.sessions,"action":"retarget","level":25}),
        json!({"session":agent.sessions.parent(),"action":"status"}),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            agent.call(n as u64 + 1, "party_goal", params)["isError"],
            true
        );
    }
    agent.finish();
}

fn same_receipts(agent: &mut Agent, id: u64, dir: &Path, kind: &str, language: &str) -> Value {
    let cli = Command::new(env!("CARGO_BIN_EXE_brutemon"))
        .args(["library", "--session"])
        .arg(dir)
        .args(["--receipts", kind, "--language", language])
        .env_remove("POKEBRUTE_BACKEND")
        .output()
        .unwrap();
    assert!(
        cli.status.success(),
        "{}",
        String::from_utf8_lossy(&cli.stderr)
    );
    let report: Value = serde_json::from_slice(&cli.stdout).unwrap();
    let answer = agent.call(
        id,
        "session",
        json!({
            "session": dir, "receipts": kind, "language": language,
        }),
    );
    assert_eq!(answer["isError"], false, "{answer}");
    assert_eq!(report, answer["structuredContent"]);
    assert_eq!(report["authorizes_input"], false);
    assert!(
        report[if language == "ja" {
            "summary_ja"
        } else {
            "summary"
        }]
        .is_string()
    );
    let serialized = report.to_string();
    for key in ["token", "expect", "save_sha256", "current", "next"] {
        assert!(!serialized.contains(&format!("\"{key}\":")));
    }
    report
}

#[test]
fn observe_can_read_published_receipts_only_and_never_creates_a_lock() {
    let bin = env!("CARGO_BIN_EXE_brutemon");
    let mut agent = Agent::with_args(bin, &["--access", "observe"]);
    let directory = agent.sessions.join("readable");
    fs::create_dir_all(&directory).unwrap();
    let game = pokebrute::game::Game::Crystal;
    fs::write(
        directory.join("session.json"),
        json!({
            "schema_version":3, "game_id": game.id(), "session_id":"readable",
            "rom_sha256":game.rom_sha256(), "source_save":null
        })
        .to_string(),
    )
    .unwrap();
    for (index, params) in [
        json!({}),
        json!({"session":"../outside"}),
        json!({"session":directory,"run":true}),
        json!({"session":directory,"checkpoint":"C25"}),
        json!({"session":directory,"memory":true}),
        json!({"session":directory,"save":true}),
        json!({"session":directory}),
    ]
    .into_iter()
    .enumerate()
    {
        let rejected = agent.call(60 + index as u64, "fastest_finish", params);
        assert_eq!(rejected["isError"], true);
        assert!(rejected["structuredContent"].is_null());
    }
    assert!(!directory.join("writer.lock").exists());
    for (n, lang) in ["en", "ja"].into_iter().enumerate() {
        let goal = same_receipts(&mut agent, n as u64 + 1, &directory, "goal", lang);
        assert_eq!(goal["events"], 0);
        assert!(goal["last"].is_null());
        let page = same_receipts(&mut agent, n as u64 + 3, &directory, "allowances", lang);
        assert_eq!(page["entries"], json!([]));
        assert!(page["next_after"].is_null());
    }
    for (i, args) in [
        json!({"receipts":"goal","after":"checkpoint-1"}),
        json!({"receipts":"goal","expect":"stale"}),
        json!({"receipts":"goal","allowance_checkpoint":"checkpoint-1"}),
        json!({"receipts":"goal","language":"es"}),
        json!({"after":"checkpoint-1"}),
        json!({"language":"ja"}),
        json!({"receipts":"allowances","after":"../elsewhere"}),
        json!({"receipts":"allowances","after":"checkpoint-1"}),
        json!({"receipts":"status"}),
    ]
    .into_iter()
    .enumerate()
    {
        let mut args = args;
        args["session"] = json!(directory);
        assert_eq!(agent.call(10 + i as u64, "session", args)["isError"], true);
    }
    assert_eq!(
        agent.call(
            20,
            "session",
            json!({
                "session":agent.sessions.parent(), "receipts":"goal"
            })
        )["isError"],
        true
    );
    for args in [
        &["--receipts", "goal", "--notebook"][..],
        &["--receipts", "goal", "--after", "checkpoint-1"],
        &["--receipts", "allowances", "--language", "es"],
        &["--receipts", "allowances", "--after", "../elsewhere"],
        &["--language", "ja"],
        &["--receipts", "history"],
    ] {
        let result = Command::new(bin)
            .args(["library", "--session"])
            .arg(&directory)
            .args(args)
            .output()
            .unwrap();
        assert!(
            !result.status.success() && result.stdout.is_empty(),
            "{args:?}"
        );
    }
    assert_eq!(files(&directory), ["session.json"]);
    agent.finish();
}

#[test]
#[ignore = "Requires the six private game fixtures"]
fn cross_client_party_goals() {
    use pokebrute::session::{Session, prepare};
    let mut agent = Agent::start();
    let mut id = 0;
    for file in [
        "red.gb",
        "blue.gb",
        "yellow.gb",
        "crystal.gbc",
        "leafgreen.gba",
        "emerald.gba",
    ] {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".local/fixtures")
            .join(file.split('.').next().unwrap());
        let save = fixture.join("progress.sav");
        let before = fs::read(&save).unwrap();
        for imported in [false, true] {
            let dir = prepare(
                &fixture.join(file),
                imported.then_some(save.as_path()),
                &agent.sessions,
            )
            .unwrap();
            let cli = |args: &[&str]| {
                let result = Command::new(env!("CARGO_BIN_EXE_brutemon"))
                    .args(["party-goal", "--session"])
                    .arg(&dir)
                    .arg("--action")
                    .args(args)
                    .output()
                    .unwrap();
                assert!(
                    result.status.success(),
                    "{file}: {}",
                    String::from_utf8_lossy(&result.stderr)
                );
                serde_json::from_slice::<Value>(&result.stdout).unwrap()
            };
            let mut call = |args: Value| {
                id += 1;
                agent.call(id, "party_goal", args)
            };
            let status = json!({"session":dir,"action":"status"});
            let lock = Session::open(&dir).unwrap();
            let initial = lock.newest_save().to_vec();
            assert_eq!(call(status.clone())["isError"], true);
            drop(lock);
            let history = json!({"session":dir,"action":"history"});
            let empty = cli(&["history"]);
            assert_eq!(empty, call(history.clone())["structuredContent"]);
            assert_eq!(empty["entries"], json!([]));
            assert!(empty.get("token").is_none());
            let first = cli(&["status"]);
            assert_eq!(first, call(status.clone())["structuredContent"]);
            let mut japanese =
                call(json!({"session":dir,"action":"status","language":"ja"}))["structuredContent"]
                    .clone();
            let summary = japanese
                .as_object_mut()
                .unwrap()
                .remove("summary_ja")
                .unwrap();
            assert!(summary.as_str().unwrap().contains("レベル目標"));
            assert_eq!(japanese, first);
            let start = json!({"session":dir,"action":"start","level":100,"expect":first["token"]});
            let mut proposal = start.clone();
            proposal["preview"] = true.into();
            proposal["language"] = "ja".into();
            let preview = call(proposal.clone())["structuredContent"].clone();
            assert_eq!(
                preview,
                cli(&[
                    "start",
                    "--level",
                    "100",
                    "--expect",
                    first["token"].as_str().unwrap(),
                    "--preview",
                    "--language",
                    "ja"
                ])
            );
            assert!(preview["summary_ja"].as_str().unwrap().contains("未記録"));
            assert_eq!(preview["preview"], true);
            assert_eq!(preview["authorizes_input"], false);
            assert!(preview.get("token").is_none());
            assert_eq!(cli(&["status"]), first);
            let active = call(start.clone())["structuredContent"].clone();
            assert_eq!(preview["proposed_state"], active["state"]);
            assert_eq!(preview["progress"], active["progress"]);
            assert_eq!(call(proposal)["isError"], true);
            let party = first["current"]["party"].as_array().unwrap();
            let minimum = party
                .iter()
                .filter(|m| m["egg"] == false)
                .map(|m| m["level"].as_u64().unwrap())
                .min();
            let complete = minimum == Some(100);
            assert!(first["progress"].is_null());
            let progress = &active["progress"];
            assert_eq!(progress["meets_now"], complete);
            assert_eq!(progress["slot_changes"], json!([]));
            let levels: Vec<_> = party
                .iter()
                .filter(|m| m["egg"] == false)
                .map(|m| m["level"].as_u64().unwrap())
                .collect();
            assert_eq!(progress["eligible"], levels.len());
            assert_eq!(
                progress["remaining_levels"],
                levels.iter().map(|n| 100 - n).sum::<u64>()
            );
            assert_eq!(
                progress["pending_slots"].as_array().unwrap().len(),
                levels.iter().filter(|&&n| n < 100).count()
            );
            let translated = cli(&["status", "--language", "ja"]);
            assert_eq!(translated["progress"], *progress);
            assert!(
                translated["summary_ja"]
                    .as_str()
                    .unwrap()
                    .contains(if levels.is_empty() {
                        "対象となる"
                    } else {
                        "匹中"
                    })
            );
            assert_eq!(
                active["state"],
                if complete { "complete" } else { "active" },
                "{file}"
            );
            assert_eq!(active["events"], 1);
            assert_eq!(active, call(start)["structuredContent"]);
            if complete {
                assert_eq!(cli(&["status"]), active);
                assert_eq!(
                    call(json!({"session":dir,"action":"pause","expect":active["token"]}))["isError"],
                    true
                );
            } else {
                let paused = cli(&["pause", "--expect", active["token"].as_str().unwrap()]);
                let resume = json!({"session":dir,"action":"resume","expect":paused["token"]});
                assert_eq!(call(resume)["structuredContent"]["state"], "active");
                let latest = cli(&["status"]);
                assert_eq!(latest["events"], 3);
                assert_eq!(
                    cli(&["cancel", "--expect", latest["token"].as_str().unwrap()])["state"],
                    "cancelled"
                );
            }
            if !complete {
                let idle = cli(&["status"]);
                let start = cli(&[
                    "start",
                    "--level",
                    "100",
                    "--expect",
                    idle["token"].as_str().unwrap(),
                ]);
                let next =
                    json!({"session":dir,"action":"retarget","expect":start["token"],"level":1});
                let changed = call(next.clone())["structuredContent"].clone();
                assert_eq!(changed["state"], "active");
                assert_eq!(
                    changed,
                    cli(&[
                        "retarget",
                        "--level",
                        "1",
                        "--expect",
                        start["token"].as_str().unwrap()
                    ])
                );
                assert_eq!(call(next)["structuredContent"], changed);
                let older = cli(&["history", "--before", "6", "--language", "ja"]);
                assert_eq!(
                    older,
                    call(json!({"session":dir,"action":"history","before":6,"language":"ja"}))["structuredContent"]
                );
                assert_eq!(older["entries"][0]["event"], 5);
                assert!(older["summary_ja"].is_string());
            }
            let page = cli(&["history"]);
            assert_eq!(page, call(history)["structuredContent"]);
            assert_eq!(page["authorizes_input"], false);
            assert_eq!(page["entries"][0]["party"].as_array(), Some(party));
            let active = Session::open(&dir).unwrap();
            assert_eq!(active.newest_save(), initial);
            id += 1;
            let latest = same_receipts(&mut agent, id, &dir, "goal", "ja");
            assert_eq!(latest["last"], page["entries"][0]);
            assert_eq!(latest["events"], page["events"]);
            assert_eq!(active.newest_save(), initial);
            assert_eq!(fs::read(&save).unwrap(), before);
        }
    }
    agent.finish();
}

#[test]
#[ignore = "Requires private Yellow fixtures and POKEBRUTE_BACKEND"]
fn native_goal_handback_after_play() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/yellow");
    let source = fixture.join("progress.sav");
    let original = fs::read(&source).unwrap();
    let mut agent = Agent::start();
    let dir =
        pokebrute::session::prepare(&fixture.join("yellow.gb"), Some(&source), &agent.sessions)
            .unwrap();
    let status = json!({"session":dir,"action":"status"});
    let idle = agent.call(1, "party_goal", status.clone());
    let active = agent.call(2,"party_goal",json!({"session":dir,"action":"start","level":100,"expect":idle["structuredContent"]["token"]}));
    let paused = agent.call(
        3,
        "party_goal",
        json!({"session":dir,"action":"pause","expect":active["structuredContent"]["token"]}),
    )["structuredContent"]
        .clone();
    assert_eq!(paused["state"], "paused");
    let play =
        json!({"session":dir,"target_level":100,"max_battles":1,"save":true,"max_seconds":90});
    let played = agent.call(4, "grind", play);
    assert_eq!(played["structuredContent"]["saved"], true);
    let resume = |token: &Value| json!({"session":dir,"action":"resume","expect":token});
    assert_eq!(
        agent.call(5, "party_goal", resume(&paused["token"]))["isError"],
        true
    );
    let fresh = agent.call(6, "party_goal", status.clone())["structuredContent"].clone();
    assert_eq!(fresh["changed_since_receipt"], true);
    assert_eq!(fresh["events"], 2);
    assert_eq!(fresh["current"]["revision"], 1);
    let cli = Command::new(env!("CARGO_BIN_EXE_brutemon"))
        .args(["party-goal", "--session"])
        .arg(&dir)
        .args([
            "--action",
            "resume",
            "--expect",
            fresh["token"].as_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(cli.status.success());
    let resumed: Value = serde_json::from_slice(&cli.stdout).unwrap();
    assert_eq!(resumed["events"], 3);
    assert_eq!(resumed["authorizes_input"], false);
    assert_eq!(resumed["current"], fresh["current"]);
    assert_eq!(
        agent.call(7, "party_goal", resume(&fresh["token"]))["structuredContent"],
        resumed
    );
    assert_eq!(
        agent.call(8, "party_goal", status)["structuredContent"],
        resumed
    );
    assert_eq!(fs::read(&source).unwrap(), original);
    agent.finish();
}

#[test]
fn compare_every_catalog_row_without_opening_games() {
    let mut agent = Agent::start();
    for (i, (goal, count)) in [
        ("party-goal", 6),
        ("grind", 3),
        ("campaign", 1),
        ("starter-search", 5),
    ]
    .into_iter()
    .enumerate()
    {
        let out = Command::new(env!("CARGO_BIN_EXE_brutemon"))
            .args([
                "guide",
                "--game",
                "all",
                "--goal",
                goal,
                "--language",
                "ja",
                "--json",
            ])
            .output()
            .unwrap();
        assert!(out.status.success());
        let comparison: Value = serde_json::from_slice(&out.stdout).unwrap();
        let tool = agent.call(
            10 + i as u64,
            "guide",
            json!({"game":"all","goal":goal,"language":"ja"}),
        );
        assert_eq!(tool["structuredContent"], comparison);
        assert_eq!(comparison["authorizes_input"], false);
        let rows = comparison["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 24);
        let references: Vec<_> = rows
            .iter()
            .flat_map(|r| r["reference_ids"].as_array().unwrap())
            .collect();
        assert_eq!(references.len(), 30);
        assert!(references.iter().any(|id| **id == "crystal-ja-1.0"));
        assert_eq!(
            rows.iter()
                .filter(|r| r["supported_goals"] == json!([goal]))
                .count(),
            count
        );
        for row in rows {
            if row["kind"] != "adapter" {
                assert_eq!(row["supported_goals"], json!([]));
            }
            assert!(row["summary"].as_str().is_some_and(|s| !s.is_ascii()));
        }
    }
    agent.finish();
}

#[test]
#[ignore = "Needs the five private starter search fixtures and POKEBRUTE_BACKEND"]
fn native_party_goal_survives_first_save_and_worker_exit() {
    for file in [
        "red.gb",
        "blue.gb",
        "yellow.gb",
        "crystal.gbc",
        "leafgreen.gba",
    ] {
        let name = file.split('.').next().unwrap();
        let rom = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".local/fixtures")
            .join(name)
            .join(file);
        let mut agent = Agent::start();
        let dir = pokebrute::session::prepare(&rom, None, &agent.sessions).unwrap();
        let status = json!({"session":dir,"action":"status"});
        let idle = agent.call(1, "party_goal", status.clone());
        let start=agent.call(2,"party_goal",json!({"session":dir,"action":"start","level":100,"expect":idle["structuredContent"]["token"]}));
        let paused = agent.call(
            3,
            "party_goal",
            json!({"session":dir,"action":"pause","expect":start["structuredContent"]["token"]}),
        )["structuredContent"]
            .clone();
        assert_eq!(paused["progress"]["eligible"], 0);
        let mut options =
            json!({"session":dir,"attempts":4,"target":"best","keep_best":true,"max_seconds":90});
        if matches!(name, "red" | "blue") {
            options["starter"] = "bulbasaur".into();
        }
        let hunt = agent.call(4, "starter_search", options);
        assert_eq!(hunt["isError"], false, "{name} starter");
        let read = agent.call(101, "fastest_finish", json!({"session":dir}));
        assert_eq!(read["isError"], false, "{name} practice");
        let route = &read["structuredContent"];
        assert_eq!(route["authorizes_input"], false);
        assert_eq!(route["optimality_proven"], false);
        assert_eq!(route["team"].as_array().unwrap().len(), 1);
        assert!(!text(&read).contains(dir.to_str().unwrap()));
        let output = Command::new(env!("CARGO_BIN_EXE_brutemon"))
            .args(["fastest-finish", "--json", "--session"])
            .arg(&dir)
            .env_remove("POKEBRUTE_BACKEND")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            route,
            &serde_json::from_slice::<Value>(&output.stdout).unwrap()
        );
        assert_eq!(
            agent.call(102, "fastest_finish", json!({"session":dir,"run":true}))["isError"],
            true
        );
        let resume = |token: &Value| json!({"session":dir,"action":"resume","expect":token});
        assert_eq!(
            agent.call(5, "party_goal", resume(&paused["token"]))["isError"],
            true,
            "{name}"
        );
        let fresh = agent.call(6, "party_goal", status.clone())["structuredContent"].clone();
        assert_eq!(fresh["state"], "paused", "{name}");
        assert_eq!(fresh["progress"]["eligible"], 1, "{name}");
        assert_eq!(fresh["progress"]["slot_changes"][0]["before"], Value::Null);
        assert_eq!(
            fresh["progress"]["slot_changes"][0]["after"],
            fresh["current"]["party"][0]
        );
        let next = resume(&fresh["token"]);
        let resumed = agent.call(7, "party_goal", next.clone())["structuredContent"].clone();
        assert_eq!(resumed["events"], 3);
        assert_eq!(resumed["progress"]["slot_changes"], json!([]));
        assert_eq!(
            agent.call(8, "party_goal", next)["structuredContent"],
            resumed
        );
        if matches!(name, "red" | "blue") {
            let played=agent.call(9,"grind",json!({"session":dir,"target_level":100,"max_battles":1,"save":true,"max_seconds":90}));
            assert_eq!(played["structuredContent"]["saved"], true, "{name}");
            let after = agent.call(10, "party_goal", status);
            assert_eq!(after["structuredContent"]["changed_since_receipt"], true);
        }
        agent.finish();
    }
}

#[test]
#[ignore = "Requires private Yellow and the native bridge"]
fn starter_allowance_charges_once_across_clients_and_reopens() {
    let mut agent = Agent::start();
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/yellow/yellow.gb");
    let original = fs::read(&rom).unwrap();
    let dir = pokebrute::session::prepare(&rom, None, &agent.sessions).unwrap();
    let first = agent.call(
        1,
        "starter_search",
        json!({"session":dir,"attempts":1,"target":"best"}),
    );
    let checkpoint = first["structuredContent"]["report"]["base_checkpoint"]
        .as_str()
        .expect("a starter checkpoint");
    let preview = json!({"session":dir,"attempts":2,"target":"best","allowance":3,"checkpoint":checkpoint,"preview":true});
    let show = agent.call(2, "starter_search", preview.clone())["structuredContent"].clone();
    assert_eq!(show["batch"], 2);
    assert_eq!(show["remaining_before"], 3);
    let cli = |token: &str| {
        Command::new(env!("CARGO_BIN_EXE_brutemon"))
            .args(["starter-search", "--session"])
            .arg(&dir)
            .args([
                "--checkpoint",
                checkpoint,
                "--target",
                "best",
                "--attempts",
                "2",
                "--allowance",
                "3",
                "--expect",
                token,
            ])
            .output()
            .unwrap()
    };
    let token = show["token"].as_str().unwrap();
    // Two independent processes receive the same approval at once.
    let start = std::sync::Barrier::new(2);
    let compete = || {
        start.wait();
        cli(token)
    };
    let run = thread::scope(|scope| {
        let other = scope.spawn(compete);
        let first = compete();
        let second = other.join().unwrap();
        assert_ne!(first.status.success(), second.status.success());
        if first.status.success() {
            first
        } else {
            second
        }
    });
    assert!(run.status.success());
    let result: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(result["allowance"]["remaining_after"], 1);
    assert_eq!(result["report"]["ledger"]["new"], 2);
    assert_eq!(result["report"]["ledger"]["repeated"], 0);
    assert!(!cli(token).status.success());
    let next = agent.call(3, "starter_search", preview.clone())["structuredContent"].clone();
    assert_eq!(next["batch"], 1);
    let mut spend = preview.clone();
    spend.as_object_mut().unwrap().remove("preview");
    spend["expect"] = next["token"].clone();
    let last = agent.call(4, "starter_search", spend.clone())["structuredContent"].clone();
    assert_eq!(last["report"]["ledger"]["new"], 1);
    assert_eq!(last["allowance"]["remaining_after"], 0);
    assert_eq!(agent.call(5, "starter_search", spend)["isError"], true);
    let empty = agent.call(6, "starter_search", preview)["structuredContent"].clone();
    assert_eq!(empty["remaining_before"], 0);
    assert!(empty["token"].is_null());
    assert_eq!(pokebrute::session::newest_revision(&dir).unwrap(), 0);
    assert!(fs::read(rom).unwrap() == original);
    agent.finish();
}

#[test]
#[ignore = "Requires private Yellow, Red, Blue, Crystal, LeafGreen and the native bridge"]
fn parallel_allowance_is_shared_and_stale_worker_counts_are_refused() {
    for path in [
        "yellow/yellow.gb",
        "red/red.gb",
        "blue/blue.gb",
        "crystal/crystal.gbc",
        "leafgreen/leafgreen.gba",
    ] {
        check_shared_balance(path);
    }
}
fn check_shared_balance(path: &str) {
    let mut agent = Agent::start();
    let rom = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(".local/fixtures")
        .join(path);
    let original = fs::read(&rom).unwrap();
    let dir = pokebrute::session::prepare(&rom, None, &agent.sessions).unwrap();
    let first = agent.call(
        1,
        "starter_search",
        json!({"session":dir,"attempts":1,"target":"best"}),
    );
    let checkpoint = first["structuredContent"]["report"]["base_checkpoint"]
        .as_str()
        .unwrap();
    let status = |agent: &mut Agent, id: u64| {
        let _writer = pokebrute::session::Session::open(&dir).unwrap();
        let cli = Command::new(env!("CARGO_BIN_EXE_brutemon"))
            .args(["starter-search", "--session"])
            .arg(&dir)
            .args(["--checkpoint", checkpoint, "--allowance-status"])
            .output()
            .unwrap();
        assert!(
            cli.status.success(),
            "{}",
            String::from_utf8_lossy(&cli.stderr)
        );
        let value: Value = serde_json::from_slice(&cli.stdout).unwrap();
        assert_eq!(value["authorizes_input"], false);
        assert!(value.get("token").is_none());
        let page = same_receipts(agent, id + 10, &dir, "allowances", "ja");
        if value["limit"].is_null() {
            assert_eq!(page["entries"], json!([]));
        } else {
            assert_eq!(page["entries"].as_array().unwrap().len(), 1);
            for key in ["checkpoint", "limit", "charged", "remaining"] {
                assert_eq!(page["entries"][0][key], value[key]);
            }
        }
        assert_eq!(
            value,
            agent.call(
                id,
                "session",
                json!({"session":dir,"allowance_checkpoint":checkpoint})
            )["structuredContent"]
        );
        value
    };
    let before = status(&mut agent, 90);
    assert!(before["limit"].is_null() && before["remaining"].is_null());
    assert_eq!(before["charged"], 0);
    let preview = json!({"session":dir,"attempts":12,"target":"best","checkpoint":checkpoint,
        "allowance":13,"workers":3,"admission":"fixed","share_allowance":true,"preview":true});
    let quote = agent.call(2, "starter_search", preview.clone())["structuredContent"].clone();
    assert_eq!(quote["worker_limit"], 3);
    let mut pay = preview.clone();
    pay.as_object_mut().unwrap().remove("preview");
    pay["expect"] = quote["token"].clone();
    let mut bad = pay.clone();
    bad["workers"] = 2.into();
    assert_eq!(agent.call(3, "starter_search", bad)["isError"], true);
    let result = agent.call(4, "starter_search", pay.clone())["structuredContent"].clone();
    assert_eq!(result["report"]["workers"], 3);
    assert_eq!(result["report"]["ledger"]["new"], 12);
    assert_eq!(result["report"]["ledger"]["repeated"], 0);
    assert_eq!(result["allowance"]["started"], 12);
    assert_eq!(result["allowance"]["unreported"], 0);
    assert_eq!(result["allowance"]["unused"], 0);
    assert_eq!(result["allowance"]["remaining_after"], 1);
    assert_eq!(
        agent.call(5, "starter_search", pay.clone())["isError"],
        true
    );
    assert_eq!(status(&mut agent, 91)["remaining"], 1);
    let tail = agent.call(6, "starter_search", preview.clone())["structuredContent"].clone();
    assert_eq!(tail["worker_limit"], 1);
    pay["expect"] = tail["token"].clone();
    let last = agent.call(7, "starter_search", pay)["structuredContent"].clone();
    assert_eq!(last["report"]["workers"], 1);
    assert_eq!(last["report"]["ledger"]["new"], 1);
    assert_eq!(last["allowance"]["remaining_after"], 0);
    assert!(agent.call(8, "starter_search", preview)["structuredContent"]["token"].is_null());
    assert_eq!(pokebrute::session::newest_revision(&dir).unwrap(), 0);
    assert!(fs::read(rom).unwrap() == original);
    assert_eq!(status(&mut agent, 92)["remaining"], 0);
    agent.finish();
}

#[test]
#[ignore = "Requires private Yellow and the native bridge"]
fn lost_allowance_reply_never_restores_the_charged_batch() {
    let mut agent = Agent::start();
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/yellow/yellow.gb");
    let dir = pokebrute::session::prepare(&rom, None, &agent.sessions).unwrap();
    let initial = agent.call(
        1,
        "starter_search",
        json!({"session":dir,"attempts":1,"target":"best"}),
    );
    let checkpoint = initial["structuredContent"]["report"]["base_checkpoint"]
        .as_str()
        .unwrap();
    let preview = json!({"session":dir,"attempts":500,"target":"best","checkpoint":checkpoint,
        "allowance":501,"workers":2,"admission":"fixed","share_allowance":true,"preview":true});
    let quote = agent.call(2, "starter_search", preview.clone());
    let token = quote["structuredContent"]["token"].as_str().unwrap();
    let mut job = Command::new(env!("CARGO_BIN_EXE_brutemon"))
        .args(["starter-search", "--session"])
        .arg(&dir)
        .args([
            "--checkpoint",
            checkpoint,
            "--target",
            "best",
            "--attempts",
            "500",
            "--allowance",
            "501",
            "--workers",
            "2",
            "--share-allowance",
            "--admission",
            "fixed",
            "--expect",
            token,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let committed = loop {
        if pokebrute::session::allowance::status(&dir, checkpoint)
            .is_ok_and(|v| v["charged"] == 500)
        {
            break true;
        }
        if start.elapsed() >= PATIENCE || job.try_wait().unwrap().is_some() {
            break false;
        }
        thread::sleep(Duration::from_millis(10));
    };
    let kill = job.kill();
    let exit = job.wait().unwrap();
    assert!(committed && kill.is_ok() && !exit.success());
    let mut stale = preview.clone();
    stale.as_object_mut().unwrap().remove("preview");
    stale["expect"] = token.into();
    assert_eq!(agent.call(3, "starter_search", stale)["isError"], true);
    let remaining = agent.call(4, "starter_search", preview);
    assert_eq!(remaining["structuredContent"]["batch"], 1);
    assert_eq!(remaining["structuredContent"]["charged_before"], 500);
    assert_eq!(pokebrute::session::newest_revision(&dir).unwrap(), 0);
    agent.finish();
}

#[test]
fn narrower_servers_refuse_hidden_tools_even_if_a_client_cached_the_full_list() {
    let bin = env!("CARGO_BIN_EXE_brutemon");
    let catalog = |mode: &str| {
        let output = Command::new(bin)
            .args(["mcp", "--catalog", "--access", mode])
            .output()
            .unwrap();
        assert!(output.status.success());
        let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(answer["access"], mode);
        answer["tools"].clone()
    };
    let full = catalog("play");
    assert_eq!(full.as_array().unwrap().len(), 19);
    let help = Command::new(bin).args(["mcp", "--help"]).output().unwrap();
    assert!(help.status.success());
    let help = String::from_utf8(help.stdout).unwrap();
    let (_, tool_list) = help.split_once("Tools: ").unwrap();
    let tool_list = tool_list.split_once('.').unwrap().0;
    let mut names: Vec<_> = tool_list.split(',').map(str::trim).collect();
    names.sort_unstable();
    let mut expected: Vec<_> = full
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    expected.sort_unstable();
    assert_eq!(names, expected);
    for mode in ["offline", "observe"] {
        let mut agent = Agent::with_args(bin, &["--access", mode]);
        let listed = agent.ask(1, "tools/list", json!({}));
        let tools = &listed["result"]["tools"];
        assert_eq!(tools, &catalog(mode));
        assert_eq!(listed["result"]["ttlMs"], 0);
        assert_eq!(
            tools.as_array().unwrap().len(),
            if mode == "offline" { 2 } else { 5 }
        );
        for (i, tool) in full.as_array().unwrap().iter().enumerate() {
            let name = tool["name"].as_str().unwrap();
            let visible = matches!(name, "guide" | "name_preview")
                || mode == "observe" && matches!(name, "session" | "library" | "fastest_finish");
            assert_eq!(tools.as_array().unwrap().contains(tool), visible);
            if !visible {
                let reply = agent.ask(
                    10 + i as u64,
                    "tools/call",
                    json!({"name":name,"arguments":{"access":"play"}}),
                );
                assert_eq!(reply["error"]["code"], -32602);
            }
        }
        assert_eq!(
            agent.call(50, "guide", json!({"game":"all","language":"ja"}))["isError"],
            false
        );
        if mode == "observe" {
            fs::create_dir_all(&agent.sessions).unwrap();
            assert_eq!(agent.call(51, "library", json!({}))["isError"], false);
            assert_eq!(
                agent.call(52, "session", json!({"session":"../outside"}))["isError"],
                true
            );
        }
        agent.finish();
    }
    for args in [
        vec!["--access", "other"],
        vec!["--access", "offline", "--backend", "x"],
        vec!["--catalog", "--backend", "x"],
    ] {
        assert!(
            !Command::new(bin)
                .arg("mcp")
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        );
    }
}

#[test]
fn oversized_progress_token_is_refused_without_echo_or_command() {
    let mut agent = Agent::start();
    agent.send(&json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"doctor", "_meta":{
            "io.modelcontextprotocol/protocolVersion":PROTOCOL,
            "io.modelcontextprotocol/clientCapabilities":{},
            "io.modelcontextprotocol/clientInfo":{"name":"pipe-test","version":"0"},
            "progressToken":"x".repeat(65_536)
        }}
    }));
    let reply = agent.next();
    assert_eq!(reply["id"], 1);
    assert_eq!(reply["error"]["code"], -32602);
    assert!(reply.to_string().len() < 1024);
    assert!(agent.ask(2, "ping", json!({})).get("result").is_some());
    agent.finish();
}

#[test]
fn live_world_requires_a_play_tool_and_a_progress_token() {
    let mut agent = Agent::start();
    let listed = agent.ask(1, "tools/list", json!({}));
    for tool in listed["result"]["tools"].as_array().unwrap() {
        let supported = matches!(
            tool["name"].as_str(),
            Some("grind" | "travel" | "campaign" | "reach")
        );
        let field = &tool["inputSchema"]["properties"]["world_stream"];
        assert_eq!(field["type"] == "boolean", supported, "{}", tool["name"]);
    }
    let session = agent.sessions.join("no-game");
    fs::create_dir(&session).unwrap();
    for (i, (tool, args)) in [
        ("grind", json!({"target_level":9,"max_battles":1})),
        ("travel", json!({"to":"center"})),
        (
            "campaign",
            json!({"checkpoint":"checkpoint-1","until":"C25","frames":1000}),
        ),
        ("reach", json!({"until":"day-care"})),
    ]
    .into_iter()
    .enumerate()
    {
        let mut request = args;
        request["session"] = json!(session);
        request["max_seconds"] = json!(60);
        request["world_stream"] = json!(true);
        let result = agent.call(10 + i as u64, tool, request.clone());
        assert_eq!(result["isError"], true);
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("progressToken"),
            "{result}"
        );
        request["world_stream"] = json!("true");
        assert_eq!(agent.call(20 + i as u64, tool, request)["isError"], true);
    }
    assert!(files(&session).is_empty());
    agent.finish();
}

#[test]
#[ignore = "Requires private Yellow progress and POKEBRUTE_BACKEND"]
fn played_tool_emits_a_reconstructible_world_on_the_requested_progress_token() {
    let mut agent = Agent::start();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/yellow");
    let save = fixture.join("progress.sav");
    let original = fs::read(&save).unwrap();
    let dir = pokebrute::session::prepare(&fixture.join("yellow.gb"), Some(&save), &agent.sessions)
        .unwrap();
    let start = fs::read(dir.join("working.sav")).unwrap();
    agent.send(&json!({"jsonrpc":"2.0","id":10,"method":"tools/call","params":{
        "_meta":{
            "io.modelcontextprotocol/protocolVersion": PROTOCOL,
            "io.modelcontextprotocol/clientCapabilities": {},
            "io.modelcontextprotocol/clientInfo": { "name":"pipe-test","version":"0" },
            "progressToken":"world-view"
        },
        "name":"grind","arguments":{
            "session":dir,"target_level":100,"max_battles":1,"max_seconds":100,"world_stream":true
        }
    }}));
    let mut cache = pokebrute::world_state::Cache::default();
    let mut samples = 0;
    let mut last = None;
    let mut saw_team = false;
    loop {
        let reply = agent.next();
        if reply["id"] == 10 {
            assert_eq!(reply["result"]["isError"], false);
            assert!(reply["result"]["structuredContent"].is_object());
            break;
        }
        if reply["method"] != "notifications/progress" {
            continue;
        }
        assert_eq!(reply["params"]["progressToken"], "world-view");
        let message = reply["params"]["message"].as_str().unwrap();
        if let Some(record) = message.strip_prefix(pokebrute::world_state::PREFIX) {
            assert!(!record.contains(dir.to_str().unwrap()));
            assert!(!record.contains("trainer_id"));
            cache.apply(record.as_bytes()).unwrap();
            if let Some(world) = cache.latest() {
                assert_eq!(world.cursor.game_id, pokebrute::game::Game::Yellow.id());
                assert!(last.is_none_or(|seq| world.cursor.sequence > seq));
                last = Some(world.cursor.sequence);
                samples += 1;
                saw_team |= world.sections["roster"].is_array();
            }
        } else {
            assert!(
                message.starts_with("Running for "),
                "unexpected diagnostics in world mode"
            );
            assert!(!message.contains(dir.to_str().unwrap()));
        }
    }
    assert!(samples > 0 && saw_team);
    assert!(cache.latest().is_none());
    assert!(fs::read(&save).unwrap() == original);
    assert!(fs::read(dir.join("working.sav")).unwrap() == start);
    agent.finish();
}

#[test]
fn starter_watch_requires_a_token_before_a_command_can_start() {
    let mut agent = Agent::start();
    let listed = agent.ask(1, "tools/list", json!({}));
    for tool in listed["result"]["tools"].as_array().unwrap() {
        let field = &tool["inputSchema"]["properties"]["search_stream"];
        assert_eq!(field["type"] == "boolean", tool["name"] == "starter_search");
    }
    let dir = agent.sessions.join("empty");
    fs::create_dir(&dir).unwrap();
    let result = agent.call(
        2,
        "starter_search",
        json!({"session":dir,"attempts":1,"search_stream":true}),
    );
    assert_eq!(result["isError"], true);
    assert!(text(&result).contains("progressToken"));
    assert!(files(&dir).is_empty());
    agent.finish();
}

fn starter_watch_request(id: u64, args: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{
        "_meta":{
            "io.modelcontextprotocol/protocolVersion": PROTOCOL,
            "io.modelcontextprotocol/clientCapabilities": {},
            "io.modelcontextprotocol/clientInfo": { "name":"pipe-test","version":"0" },
            "progressToken":format!("watch-{id}")
        },
        "name":"starter_search","arguments":args
    }})
}

fn watch_starters(agent: &mut Agent, id: u64, args: Value) -> (Value, Vec<Value>) {
    let request = starter_watch_request(id, args);
    let token = &request["params"]["_meta"]["progressToken"];
    agent.send(&request);
    let mut samples = Vec::new();
    let mut last_note = 0;
    let mut last_sample = 0;
    loop {
        let reply = agent.next();
        if reply["id"] == id {
            return (reply["result"].clone(), samples);
        }
        assert_eq!(reply["method"], "notifications/progress");
        assert_eq!(&reply["params"]["progressToken"], token);
        let note = reply["params"]["progress"].as_u64().unwrap();
        assert!(note > last_note);
        last_note = note;
        let message = reply["params"]["message"].as_str().unwrap();
        if message.starts_with("Running for ") {
            continue;
        }
        for private in [
            agent.sessions.to_str().unwrap(),
            "checkpoint-",
            "trainer",
            "personality",
            "session",
            "token",
            "sha256",
            "secret_id",
            "memory",
            "@world",
        ] {
            assert!(!message.contains(private));
        }
        let sample: Value =
            serde_json::from_str(message.strip_prefix("@starter ").unwrap()).unwrap();
        assert_eq!(sample["schema_version"], 1);
        assert_eq!(sample["source"], "starter_search");
        assert_eq!(sample["authorizes_input"], false);
        let seq = sample["sequence"].as_u64().unwrap();
        assert!(seq > last_sample);
        last_sample = seq;
        assert_eq!(
            sample["finished"],
            sample["readable"].as_u64().unwrap() + sample["unreadable"].as_u64().unwrap()
        );
        samples.push(sample);
    }
}

#[test]
#[ignore = "Requires private Yellow and POKEBRUTE_BACKEND"]
fn starter_watch_reports_quick_searches_without_granting_a_save() {
    let mut agent = Agent::start();
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/yellow/yellow.gb");
    let dir = pokebrute::session::prepare(&rom, None, &agent.sessions).unwrap();
    let before = fs::read(dir.join("working.sav")).unwrap();
    let (result, samples) = watch_starters(
        &mut agent,
        10,
        json!({
            "session":dir,"attempts":1,"target":"best","search_stream":true
        }),
    );
    assert_eq!(result["isError"], false);
    let output = &result["structuredContent"];
    assert_eq!(output["report"]["completed"], 1);
    assert!(output["export"].is_null());
    let mut phases: Vec<_> = samples
        .iter()
        .map(|s| s["phase"].as_str().unwrap())
        .collect();
    phases.dedup();
    assert_eq!(phases, ["approach_starter", "searching", "search_ended"]);
    let end = samples.last().unwrap();
    assert_eq!(end["attempt_budget"], 1);
    assert_eq!(end["finished"], 1);
    assert_eq!(end["readable"], 1);
    assert_eq!(end["stop_reason"], "attempt_budget_exhausted");
    assert!(end["latest_readable"]["time_capsule_shiny"].is_boolean());
    assert!(end["latest_readable"]["shiny"].is_null());
    assert!(end["charge"].is_null());

    let checkpoint = &output["report"]["base_checkpoint"];
    let preview = json!({"session":dir,"attempts":2,"target":"best","allowance":1,
        "checkpoint":checkpoint,"preview":true});
    let quote = agent.call(11, "starter_search", preview.clone());
    let mut play = preview;
    play.as_object_mut().unwrap().remove("preview");
    let approval = quote["structuredContent"]["token"].as_str().unwrap();
    play["expect"] = approval.into();
    play["search_stream"] = true.into();
    let (paid, samples) = watch_starters(&mut agent, 12, play.clone());
    assert_eq!(paid["isError"], false);
    assert_eq!(samples[0]["phase"], "restore_checkpoint");
    for sample in &samples {
        assert_eq!(sample["attempt_budget"], 1);
        assert_eq!(sample["charge"]["batch"], 1);
        assert_eq!(sample["charge"]["remaining_after"], 0);
        assert_eq!(sample["history_recheck_planned"], false);
        assert!(!sample.to_string().contains(approval));
    }
    let end = samples.last().unwrap();
    assert_eq!(end["phase"], "search_ended");
    assert_eq!(end["charge"]["started"], 1);
    assert_eq!(end["readable"], 1);
    assert_eq!(
        paid["structuredContent"]["allowance"]["started"],
        end["charge"]["started"]
    );
    let (stale, samples) = watch_starters(&mut agent, 13, play);
    assert_eq!(stale["isError"], true);
    assert!(samples.is_empty());
    assert_eq!(pokebrute::session::newest_revision(&dir).unwrap(), 0);
    assert!(fs::read(dir.join("working.sav")).unwrap() == before);
    agent.finish();
}

#[test]
#[ignore = "Requires private Crystal and LeafGreen and POKEBRUTE_BACKEND"]
fn starter_watch_separates_dvs_and_ivs_across_two_workers() {
    use pokebrute::game::Game;
    for (game, name) in [
        (Game::Crystal, "crystal/crystal.gbc"),
        (Game::LeafGreen, "leafgreen/leafgreen.gba"),
    ] {
        let mut agent = Agent::start();
        let rom = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".local/fixtures")
            .join(name);
        let dir = pokebrute::session::prepare(&rom, None, &agent.sessions).unwrap();
        let (result, samples) = watch_starters(
            &mut agent,
            10,
            json!({
                "session":dir,"attempts":4,"workers":2,"target":"best","search_stream":true
            }),
        );
        assert_eq!(result["isError"], false);
        let end = samples.last().unwrap();
        assert_eq!(end["phase"], "search_ended");
        assert_eq!(end["game_id"], game.id());
        assert_eq!(end["readable"], 4);
        assert_eq!(
            end["readable"],
            result["structuredContent"]["report"]["completed"]
        );
        assert!(samples.iter().all(|s| s["workers"].as_u64().unwrap() <= 2));
        for preview in [&end["best_observed"], &end["latest_readable"]] {
            assert_eq!(preview["dv_total"].is_number(), game == Game::Crystal);
            assert_eq!(preview["iv_total"].is_number(), game == Game::LeafGreen);
            assert!(preview["shiny"].is_boolean() && preview["time_capsule_shiny"].is_null());
        }
        assert_eq!(pokebrute::session::newest_revision(&dir).unwrap(), 0);
        agent.finish();
    }
}

#[test]
#[ignore = "Requires private Yellow and POKEBRUTE_BACKEND"]
fn starter_watch_cancellation_releases_the_session_without_a_late_result() {
    let mut agent = Agent::start();
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/yellow/yellow.gb");
    let dir = pokebrute::session::prepare(&rom, None, &agent.sessions).unwrap();
    agent.send(&starter_watch_request(
        10,
        json!({
            "session":dir,"attempts":20000,"target":"best","search_stream":true
        }),
    ));
    loop {
        let reply = agent.next();
        assert_eq!(reply["method"], "notifications/progress");
        let message = reply["params"]["message"].as_str().unwrap();
        if let Some(line) = message.strip_prefix("@starter ")
            && serde_json::from_str::<Value>(line).unwrap()["phase"] == "searching"
        {
            break;
        }
    }
    agent.send(
        &json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":10}}),
    );
    agent.send(&json!({"jsonrpc":"2.0","id":11,"method":"ping","params":{
        "_meta":{
            "io.modelcontextprotocol/protocolVersion": PROTOCOL,
            "io.modelcontextprotocol/clientCapabilities": {},
            "io.modelcontextprotocol/clientInfo": { "name":"pipe-test","version":"0" }
        }
    }}));
    loop {
        let reply = agent.next();
        assert_ne!(reply["id"], 10, "cancelled command returned a result");
        if reply["id"] == 11 {
            assert!(reply.get("result").is_some());
            break;
        }
        assert_eq!(reply["method"], "notifications/progress");
    }
    let lock = fs::File::open(dir.join("writer.lock")).unwrap();
    let deadline = Instant::now() + PATIENCE;
    while lock.try_lock_shared().is_err() {
        assert!(
            Instant::now() < deadline,
            "cancelled worker retained the writer lock"
        );
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(pokebrute::session::newest_revision(&dir).unwrap(), 0);
    drop(lock);
    agent.finish();
}
