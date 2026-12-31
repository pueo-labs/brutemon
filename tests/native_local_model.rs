//! Real loopback-only local Ollama benchmark alongside 12 Crystal 1.1 workers
//! (#169) and against the Crystal 1.1 common-horizon `DecisionTable` (#170, #171).
//!
//! Uses only an already-running loopback endpoint (`127.0.0.1`, `[::1]`, or
//! `localhost`). Never installs, downloads, or calls any cloud service, and
//! never writes ROMs or game memory.
//!
//! The `DecisionTable` rows transcribe the exact measured Crystal 1.1
//! common-horizon `hive_badge` (`HORIZON_FRAMES = 60,000`) pilot results from
//! `docs/measurements.md` section 10 (`6` decisions x `8` waits = `288`
//! playouts). The unit test verifies `script_regret` and `random_regret`
//! reproduce that section cleanly without needing a ROM or model server.

use pokebrute::{
    client::Client,
    control::Owner,
    eval::{
        DECISION_TABLE_SCHEMA, DecisionRecord, DecisionTable, HorizonScore, MAX_REPLY_LATENCY_MS,
        OptionOutcome, PROMOTION_MARGIN_POINTS, Split, evaluate_random, evaluate_scripted,
    },
    game::Game,
    local_model::{
        DEFAULT_MAX_RESPONSE_BYTES, DEFAULT_REQUIRED_RUNS, LocalBackend, LocalEndpoint,
        LocalModelConfig, ModelPermission, ModelTimingRun, choose_skill_or_script,
        evaluate_decision_table_loopback, evaluate_model_budget,
    },
    protocol::{Command, Segment},
    search::CrystalStarter,
    session,
    skill::{Gym, Milestone, Reason, Skill},
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Barrier, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Instant,
};

const WORKER_COUNT: usize = 12;
const CHUNK_FRAMES: u16 = 60;
const CHUNKS_PER_RUN: usize = 100; // 6,000 frames/worker = 72,000 frames/run
const TARGET_MILESTONE: &str = "hive_badge";
const HORIZON_FRAMES: u64 = 60_000;
const DEFAULT_OLLAMA_URL: &str = "http://127.0.0.1:11434/api/generate";
const DEFAULT_OLLAMA_MODEL: &str = "qwen3.6:35b";

#[path = "support/scratch.rs"]
mod scratch;
use scratch::Scratch;

fn crystal_rom() -> PathBuf {
    std::env::var_os("POKEBRUTE_CRYSTAL_ROM")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/crystal/crystal.gbc")
        })
}

fn native_backend() -> PathBuf {
    std::env::var_os("POKEBRUTE_BACKEND")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let directory = if cfg!(windows) {
                "build/native/Release"
            } else {
                "build/native"
            };
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(directory)
                .join(format!(
                    "{}pokebrute_runtime{}",
                    std::env::consts::DLL_PREFIX,
                    std::env::consts::DLL_SUFFIX
                ))
        })
}

fn measured_horizon_outcome(
    option_index: usize,
    skill: Skill,
    milestone_clean_wins: u32,
    mean_frames: u64,
    efficiency_score_bps: i64,
) -> OptionOutcome {
    let trials = 8u32;
    let milestone_clean_bps = ((u64::from(milestone_clean_wins) * 10_000 + u64::from(trials) / 2)
        / u64::from(trials)) as i64;
    OptionOutcome {
        option_index,
        skill,
        trials,
        wins: milestone_clean_wins,
        losses: trials.saturating_sub(milestone_clean_wins),
        mean_frames,
        score_bps: efficiency_score_bps,
        horizon: Some(HorizonScore {
            target_milestone: TARGET_MILESTONE.into(),
            horizon_frames: HORIZON_FRAMES,
            option_clean_wins: milestone_clean_wins,
            milestone_clean_wins,
            milestone_clean_bps,
            efficiency_score_bps,
        }),
    }
}

fn post_well_skills(starter: CrystalStarter) -> [Skill; 7] {
    [
        Skill::StoryTo {
            milestone: Milestone::TmHeadbutt,
            starter,
        },
        Skill::BeatGym { gym: Gym::Azalea },
        Skill::Travel {
            destination: "VIOLET_CITY".into(),
        },
        Skill::Travel {
            destination: "ROUTE_32".into(),
        },
        Skill::Travel {
            destination: "AZALEA_TOWN".into(),
        },
        Skill::Save,
        Skill::HandBack {
            reason: Reason::TargetNotMet,
        },
    ]
}

fn gym_door_skills(starter: CrystalStarter) -> [Skill; 5] {
    [
        Skill::StoryTo {
            milestone: Milestone::TmHeadbutt,
            starter,
        },
        Skill::BeatGym { gym: Gym::Azalea },
        Skill::Travel {
            destination: "AZALEA_TOWN".into(),
        },
        Skill::Save,
        Skill::HandBack {
            reason: Reason::TargetNotMet,
        },
    ]
}

/// Real Crystal 1.1 common-horizon (`hive_badge`, `60,000` frames) table
/// transcribed from `docs/measurements.md` section 10 (`6` decisions x `8`
/// fixed waits = `288` playouts).
fn section_10_crystal_decision_table() -> DecisionTable {
    let pw_chik = post_well_skills(CrystalStarter::Chikorita);
    let pw_cynd = post_well_skills(CrystalStarter::Cyndaquil);
    let pw_toto = post_well_skills(CrystalStarter::Totodile);
    let gd_chik = gym_door_skills(CrystalStarter::Chikorita);
    let gd_cynd = gym_door_skills(CrystalStarter::Cyndaquil);
    let gd_toto = gym_door_skills(CrystalStarter::Totodile);

    let decisions = vec![
        DecisionRecord {
            id: "azalea-post-well-chikorita-0".into(),
            run_id: "pilot-run-0-0".into(),
            starter: "chikorita".into(),
            frame: 280_000,
            state_summary: "azalea-post-well starter=chikorita badges=1".into(),
            split: Split::Open,
            script_option: 1,
            options: vec![
                measured_horizon_outcome(0, pw_chik[0].clone(), 0, 76_126, 0),
                measured_horizon_outcome(1, pw_chik[1].clone(), 0, 77_373, 0),
                measured_horizon_outcome(2, pw_chik[2].clone(), 1, 70_000, 1_151),
                measured_horizon_outcome(3, pw_chik[3].clone(), 0, 76_000, 0),
                measured_horizon_outcome(4, pw_chik[4].clone(), 0, 76_000, 0),
                measured_horizon_outcome(5, pw_chik[5].clone(), 0, 76_905, 0),
                measured_horizon_outcome(6, pw_chik[6].clone(), 0, 78_219, 0),
            ],
        },
        DecisionRecord {
            id: "azalea-post-well-cyndaquil-1".into(),
            run_id: "pilot-run-0-1".into(),
            starter: "cyndaquil".into(),
            frame: 280_000,
            state_summary: "azalea-post-well starter=cyndaquil badges=1".into(),
            split: Split::Sealed,
            script_option: 1,
            options: vec![
                measured_horizon_outcome(0, pw_cynd[0].clone(), 8, 17_870, 9_404),
                measured_horizon_outcome(1, pw_cynd[1].clone(), 8, 20_548, 9_315),
                measured_horizon_outcome(2, pw_cynd[2].clone(), 8, 22_500, 9_250),
                measured_horizon_outcome(3, pw_cynd[3].clone(), 8, 20_370, 9_321),
                measured_horizon_outcome(4, pw_cynd[4].clone(), 8, 21_720, 9_276),
                measured_horizon_outcome(5, pw_cynd[5].clone(), 8, 20_766, 9_307),
                measured_horizon_outcome(6, pw_cynd[6].clone(), 8, 20_838, 9_305),
            ],
        },
        DecisionRecord {
            id: "azalea-post-well-totodile-2".into(),
            run_id: "pilot-run-0-2".into(),
            starter: "totodile".into(),
            frame: 280_000,
            state_summary: "azalea-post-well starter=totodile badges=1".into(),
            split: Split::Sealed,
            script_option: 1,
            options: vec![
                measured_horizon_outcome(0, pw_toto[0].clone(), 2, 64_954, 2_305),
                measured_horizon_outcome(1, pw_toto[1].clone(), 7, 28_767, 7_890),
                measured_horizon_outcome(2, pw_toto[2].clone(), 2, 64_000, 2_319),
                measured_horizon_outcome(3, pw_toto[3].clone(), 2, 64_500, 2_309),
                measured_horizon_outcome(4, pw_toto[4].clone(), 3, 59_000, 3_479),
                measured_horizon_outcome(5, pw_toto[5].clone(), 4, 58_645, 4_618),
                measured_horizon_outcome(6, pw_toto[6].clone(), 2, 60_536, 2_297),
            ],
        },
        DecisionRecord {
            id: "azalea-gym-door-chikorita-0".into(),
            run_id: "pilot-run-1-0".into(),
            starter: "chikorita".into(),
            frame: 284_811,
            state_summary: "azalea-gym-door starter=chikorita badges=1".into(),
            split: Split::Open,
            script_option: 1,
            options: vec![
                measured_horizon_outcome(0, gd_chik[0].clone(), 0, 80_186, 0),
                measured_horizon_outcome(1, gd_chik[1].clone(), 0, 78_723, 0),
                measured_horizon_outcome(2, gd_chik[2].clone(), 0, 76_000, 0),
                measured_horizon_outcome(3, gd_chik[3].clone(), 0, 76_713, 0),
                measured_horizon_outcome(4, gd_chik[4].clone(), 0, 72_831, 0),
            ],
        },
        DecisionRecord {
            id: "azalea-gym-door-cyndaquil-1".into(),
            run_id: "pilot-run-1-1".into(),
            starter: "cyndaquil".into(),
            frame: 284_811,
            state_summary: "azalea-gym-door starter=cyndaquil badges=1".into(),
            split: Split::Sealed,
            script_option: 1,
            options: vec![
                measured_horizon_outcome(0, gd_cynd[0].clone(), 8, 17_649, 9_411),
                measured_horizon_outcome(1, gd_cynd[1].clone(), 8, 19_470, 9_351),
                measured_horizon_outcome(2, gd_cynd[2].clone(), 8, 19_500, 9_350),
                measured_horizon_outcome(3, gd_cynd[3].clone(), 8, 20_924, 9_302),
                measured_horizon_outcome(4, gd_cynd[4].clone(), 8, 19_395, 9_353),
            ],
        },
        DecisionRecord {
            id: "azalea-gym-door-totodile-2".into(),
            run_id: "pilot-run-1-2".into(),
            starter: "totodile".into(),
            frame: 284_811,
            state_summary: "azalea-gym-door starter=totodile badges=1".into(),
            split: Split::Sealed,
            script_option: 1,
            options: vec![
                measured_horizon_outcome(0, gd_toto[0].clone(), 4, 58_112, 4_629),
                measured_horizon_outcome(1, gd_toto[1].clone(), 7, 36_837, 7_926),
                measured_horizon_outcome(2, gd_toto[2].clone(), 3, 55_000, 3_434),
                measured_horizon_outcome(3, gd_toto[3].clone(), 3, 51_675, 3_469),
                measured_horizon_outcome(4, gd_toto[4].clone(), 2, 63_562, 2_269),
            ],
        },
    ];

    DecisionTable {
        schema_version: DECISION_TABLE_SCHEMA,
        game_id: Game::Crystal.id().into(),
        description: "Measured Crystal 1.1 common-horizon (hive_badge) table from docs/measurements.md section 10"
            .into(),
        fixed_waits: vec![0, 17, 34, 51, 68, 85, 102, 119],
        decisions,
    }
}

fn spawn_twelve_workers(scratch: &Path, rom: &Path, backend: &Path) -> Vec<(Client, u64)> {
    let exe = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    let mut workers = Vec::with_capacity(WORKER_COUNT);
    for i in 0..WORKER_COUNT {
        let dir = scratch.join(format!("w-{i}"));
        fs::create_dir_all(&dir).unwrap();
        let sess = session::prepare(rom, None, &dir).unwrap();
        let mut client = Client::spawn_headless(exe, &sess, backend).unwrap();
        let reply = client
            .request(Command::Control {
                owner: Owner::Agent,
            })
            .unwrap();
        assert!(
            reply.header.error.is_none(),
            "control error: {:?}",
            reply.header.error
        );
        let epoch = reply.header.epoch;
        // Step one boot chunk so every worker starts warmed up in the same state.
        let boot = client
            .request(Command::Run {
                segments: vec![Segment {
                    keys: 0,
                    frames: CHUNK_FRAMES,
                }],
                epoch,
                owner: Owner::Agent,
                video: false,
                observe: false,
            })
            .unwrap();
        assert!(
            boot.header.error.is_none(),
            "boot error: {:?}",
            boot.header.error
        );
        workers.push((client, epoch));
    }
    workers
}

fn run_workers_phase(workers: &mut [(Client, u64)]) -> (f64, usize) {
    let total_frames = (WORKER_COUNT * CHUNKS_PER_RUN * usize::from(CHUNK_FRAMES)) as f64;
    let barrier = Barrier::new(WORKER_COUNT);
    let started = Instant::now();
    let kills = thread::scope(|scope| {
        let handles: Vec<_> = workers
            .iter_mut()
            .map(|(client, epoch)| {
                let epoch = *epoch;
                let barrier = &barrier;
                scope.spawn(move || -> usize {
                    barrier.wait();
                    for _ in 0..CHUNKS_PER_RUN {
                        match client.request(Command::Run {
                            segments: vec![Segment {
                                keys: 0,
                                frames: CHUNK_FRAMES,
                            }],
                            epoch,
                            owner: Owner::Agent,
                            video: false,
                            observe: false,
                        }) {
                            Ok(reply) if reply.header.error.is_none() => {}
                            Ok(reply) => {
                                eprintln!("worker run error: {:?}", reply.header.error);
                                return 1;
                            }
                            Err(err) => {
                                eprintln!("worker ipc error: {err}");
                                return 1;
                            }
                        }
                    }
                    0
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or(1)).sum()
    });
    let elapsed = started.elapsed().as_secs_f64().max(1e-9);
    (total_frames / elapsed, kills)
}

#[test]
fn section_10_crystal_decision_table_matches_measured_regrets() {
    let table = section_10_crystal_decision_table();
    let (milestone, horizon) = table.require_common_horizon().unwrap();
    assert_eq!(milestone, TARGET_MILESTONE);
    assert_eq!(horizon, HORIZON_FRAMES);

    let open = evaluate_scripted(&table, Split::Open).unwrap();
    let sealed = evaluate_scripted(&table, Split::Sealed).unwrap();
    let random = evaluate_random(&table, Split::Sealed, 1).unwrap();
    assert_eq!(open.decisions, 2);
    assert_eq!(sealed.decisions, 4);
    assert_eq!(sealed.inert_decisions, 0);
    assert!(
        (sealed.mean_regret_points - 0.37).abs() < 0.01,
        "expected script_regret ~0.37, got {:.4}",
        sealed.mean_regret_points
    );
    assert!(
        (random.mean_regret_points - 22.59).abs() < 0.01,
        "expected random_regret ~22.59, got {:.4}",
        random.mean_regret_points
    );
}

#[test]
#[ignore = "Requires local loopback Ollama server, Crystal 1.1 ROM, and built native bridge"]
fn ollama_beside_twelve_crystal_workers_and_decision_table_gate() {
    let url = std::env::var("POKEBRUTE_LOCAL_MODEL_URL")
        .unwrap_or_else(|_| DEFAULT_OLLAMA_URL.to_owned());
    let model = std::env::var("POKEBRUTE_LOCAL_MODEL_NAME")
        .unwrap_or_else(|_| DEFAULT_OLLAMA_MODEL.to_owned());
    let endpoint = LocalEndpoint::parse(&url).unwrap();
    let warm_cfg = LocalModelConfig {
        endpoint: endpoint.clone(),
        backend: LocalBackend::OllamaGenerate,
        model: model.clone(),
        timeout_ms: 90_000,
        max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
        user_approved_local_server: true,
    };

    let table = section_10_crystal_decision_table();
    let sealed_records: Vec<DecisionRecord> = table
        .split_records(Split::Sealed)
        .into_iter()
        .cloned()
        .collect();

    // 1. Cold warmup (recorded separately from paired steady-state runs).
    let warmup =
        choose_skill_or_script(ModelPermission::Choose, &warm_cfg, &sealed_records[0], None);
    println!(
        "OLLAMA_WARMUP model={model} endpoint={} used_fallback={} latency_ms={} error={:?}",
        endpoint.as_str(),
        warmup.resolved.used_fallback,
        warmup.latency_ms,
        warmup.error
    );

    // 2. #170/#171 DecisionTable evaluation on real Crystal 1.1 section 10 table
    // (run right after warmup while Ollama is hot and before 12-worker contention).
    let strict_cfg = LocalModelConfig::for_live_choice(
        endpoint.clone(),
        LocalBackend::OllamaGenerate,
        model.clone(),
    );
    let strict_report = evaluate_decision_table_loopback(
        ModelPermission::Choose,
        &strict_cfg,
        &table,
        &format!("ollama-strict-{model}"),
        1,
        PROMOTION_MARGIN_POINTS,
        MAX_REPLY_LATENCY_MS,
    )
    .unwrap();
    println!(
        "GATE_171_STRICT_2S model={model} model_regret={:.2} script_regret={:.2} random_regret={:.2} gain_vs_script={:.2} accepted={} illegal={} late={} transport_err={} within_2s_pct={:.1} p50_ms={} p95_ms={} max_ms={} verdict={:?}",
        strict_report.comparison.candidate.mean_regret_points,
        strict_report.comparison.script.mean_regret_points,
        strict_report.comparison.random.mean_regret_points,
        strict_report.comparison.regret_gain_vs_script_points,
        strict_report.stats.accepted_replies,
        strict_report.stats.illegal_outputs,
        strict_report.stats.late_or_timeout_outputs,
        strict_report.stats.transport_failures,
        strict_report.stats.within_latency_pct,
        strict_report.stats.p50_latency_ms,
        strict_report.stats.p95_latency_ms,
        strict_report.stats.max_latency_ms,
        strict_report.verdict
    );

    let quality_cfg = LocalModelConfig {
        endpoint: endpoint.clone(),
        backend: LocalBackend::OllamaGenerate,
        model: model.clone(),
        timeout_ms: 15_000,
        max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
        user_approved_local_server: true,
    };
    let quality_report = evaluate_decision_table_loopback(
        ModelPermission::Choose,
        &quality_cfg,
        &table,
        &format!("ollama-15s-{model}"),
        1,
        PROMOTION_MARGIN_POINTS,
        15_000,
    )
    .unwrap();
    println!(
        "GATE_171_QUALITY_15S model={model} model_regret={:.2} script_regret={:.2} random_regret={:.2} gain_vs_script={:.2} accepted={} illegal={} late={} transport_err={} p50_ms={} p95_ms={} max_ms={} verdict={:?}",
        quality_report.comparison.candidate.mean_regret_points,
        quality_report.comparison.script.mean_regret_points,
        quality_report.comparison.random.mean_regret_points,
        quality_report.comparison.regret_gain_vs_script_points,
        quality_report.stats.accepted_replies,
        quality_report.stats.illegal_outputs,
        quality_report.stats.late_or_timeout_outputs,
        quality_report.stats.transport_failures,
        quality_report.stats.p50_latency_ms,
        quality_report.stats.p95_latency_ms,
        quality_report.stats.max_latency_ms,
        quality_report.verdict
    );

    // 3. #169 paired 12-worker throughput benchmark (5 runs alone vs beside Ollama).
    let query_cfg = LocalModelConfig {
        endpoint,
        backend: LocalBackend::OllamaGenerate,
        model: model.clone(),
        timeout_ms: 15_000,
        max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
        user_approved_local_server: true,
    };
    let scratch = Scratch::new();
    let mut workers = spawn_twelve_workers(&scratch.0, &crystal_rom(), &native_backend());
    let mut timing_runs = Vec::with_capacity(DEFAULT_REQUIRED_RUNS);
    let mut all_query_latencies = Vec::new();
    let mut total_watchdog_errors = 0usize;
    let bench_started = Instant::now();
    for run_idx in 0..DEFAULT_REQUIRED_RUNS {
        let (alone_fps, alone_errs) = run_workers_phase(&mut workers);
        total_watchdog_errors += alone_errs;
        if alone_errs > 0 {
            println!("BUDGET_ABORT run_idx={run_idx} phase=alone worker_errors={alone_errs}");
            break;
        }

        let stop = Arc::new(AtomicBool::new(false));
        type QueryRow = (u64, bool, Option<String>);
        let query_results: Arc<Mutex<Vec<QueryRow>>> = Arc::new(Mutex::new(Vec::new()));
        let stop_q = Arc::clone(&stop);
        let res_q = Arc::clone(&query_results);
        let cfg_q = query_cfg.clone();
        let records_q = sealed_records.clone();
        let q_handle = thread::spawn(move || {
            let mut idx = 0usize;
            loop {
                let rec = &records_q[idx % records_q.len()];
                idx += 1;
                let out = choose_skill_or_script(ModelPermission::Choose, &cfg_q, rec, None);
                res_q.lock().unwrap_or_else(|e| e.into_inner()).push((
                    out.latency_ms,
                    out.resolved.used_fallback,
                    out.error,
                ));
                if stop_q.load(Ordering::Relaxed) {
                    break;
                }
            }
        });
        let (beside_fps, beside_errs) = run_workers_phase(&mut workers);
        stop.store(true, Ordering::Relaxed);
        q_handle.join().unwrap();
        total_watchdog_errors += beside_errs;

        let q_rows = query_results
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let mean_ms = if q_rows.is_empty() {
            0
        } else {
            q_rows.iter().map(|(ms, _, _)| *ms).sum::<u64>() / q_rows.len() as u64
        };
        let fallbacks = q_rows.iter().filter(|(_, fb, _)| *fb).count();
        let first_err = q_rows.iter().find_map(|(_, _, e)| e.as_deref());
        for (ms, _, _) in &q_rows {
            all_query_latencies.push(*ms);
        }
        let timing = ModelTimingRun {
            worker_count: WORKER_COUNT,
            workers_alone_fps: alone_fps,
            workers_beside_model_fps: beside_fps,
            plan_latency_ms: mean_ms,
            thermal_minutes_elapsed: (bench_started.elapsed().as_secs() / 60) as u32,
        };
        println!(
            "BUDGET_RUN idx={run_idx} alone_fps={alone_fps:.1} beside_fps={beside_fps:.1} slowdown_pct={:.2} queries={} fallbacks={fallbacks} mean_query_ms={mean_ms} worker_errors={beside_errs} first_err={first_err:?}",
            timing.slowdown_pct(),
            q_rows.len()
        );
        timing_runs.push(timing);
        if beside_errs > 0 {
            break;
        }
    }
    for (mut client, _) in workers {
        let _ = client.stop();
    }
    let budget = evaluate_model_budget(&model, &timing_runs, DEFAULT_REQUIRED_RUNS).unwrap();
    all_query_latencies.sort_unstable();
    println!(
        "BUDGET_169 model={model} runs={} mean_slowdown_pct={:.2} max_slowdown_pct={:.2} p50_ms={} p95_ms={} max_ms={} within_2s_pct={:.1} can_choose_live_within_2s={} placement={:?} total_queries={} watchdog_errors={total_watchdog_errors}",
        budget.runs,
        budget.mean_slowdown_pct,
        budget.max_slowdown_pct,
        budget.p50_latency_ms,
        budget.p95_latency_ms,
        budget.max_latency_ms,
        budget.within_2s_pct,
        budget.can_choose_live_within_2s,
        budget.placement,
        all_query_latencies.len()
    );
    assert_eq!(
        total_watchdog_errors, 0,
        "12-worker benchmark hit {total_watchdog_errors} worker watchdog errors"
    );
    assert_eq!(budget.runs, DEFAULT_REQUIRED_RUNS);
}

#[test]
fn offline_ranker_scores_the_pilot_and_rejects_server_options() {
    let scratch = Scratch::new();
    let path = scratch.0.join("pilot.json");
    let table = section_10_crystal_decision_table();
    pokebrute::eval::write_table(&path, &table).unwrap();
    let run = |extra: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_brutemon"))
            .args(["model-eval", "--offline-ranker", "--seed", "1", "--table"])
            .arg(&path)
            .args(extra)
            .output()
            .unwrap()
    };
    let out = run(&[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, run(&[]).stdout);
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["authorizes_input"], false);
    assert_eq!(report["picks"], 2);
    assert_eq!(report["deferrals"], 2);
    assert_eq!(report["scored_trials"], 192);
    assert_eq!(report["forecasts"][0]["decision"], "tied_leaders");
    assert_eq!(report["forecasts"][2]["decision"]["pick"], 2);
    assert!(
        report["mean_regret_points"].as_f64().unwrap()
            > report["script_regret_points"].as_f64().unwrap()
    );
    assert_eq!(report["mean_regret_points"], 11.605);
    assert_eq!(report["brier_score"], 0.70017448);
    for extra in [
        &["--allow-local-server"][..],
        &["--strict"],
        &["--qualify-only"],
        &["--url", "http://127.0.0.1:1"],
        &["--model", "anything"],
    ] {
        let denied = run(extra);
        assert!(!denied.status.success());
        assert!(String::from_utf8_lossy(&denied.stderr).contains("--offline-ranker accepts only"));
    }
}
