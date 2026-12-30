//! Real-ROM CLI test for `brutemon verify` on schema-3 `RunProof` artifacts (#147).
//!
//! Runs `pokebrute episode --until zephyr`, verifies `run-proof.json` exits 0
//! and separates `unverified_stats`, flips one middle input run between
//! `poke_balls` and `zephyr_badge`, confirms `brutemon verify` exits 1 naming
//! `zephyr_badge` as the exact first failing milestone, and checks bad JSON and
//! unsupported schema rejection.
//!
//! Requires `.local/fixtures/crystal/crystal.gbc` (or `POKEBRUTE_CRYSTAL_ROM`)
//! and the built native bridge (`POKEBRUTE_BACKEND` or `build/native`).

use pokebrute::{episode::flip_one_input_run_between, run_proof::RunProof, session};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "pokebrute-native-verify-cli-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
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

fn crystal_rom() -> PathBuf {
    std::env::var_os("POKEBRUTE_CRYSTAL_ROM")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/fixtures/crystal/crystal.gbc")
        })
}

#[test]
#[ignore = "Requires the private Crystal ROM and built native bridge; run in --release"]
fn verify_cli_accepts_zephyr_run_proof_and_names_first_failed_milestone_on_tamper() {
    let started = Instant::now();
    let exe = Path::new(env!("CARGO_BIN_EXE_brutemon"));
    let rom = crystal_rom();
    let backend = native_backend();
    let scratch = Scratch::new("zephyr");
    let session_dir = session::prepare(&rom, None, &scratch.0).unwrap();

    // 1. Produce a real Crystal 1.1 schema-3 RunProof through zephyr_badge.
    let ep_out = Command::new(env!("CARGO_BIN_EXE_pokebrute"))
        .args([
            "episode",
            "--session",
            session_dir.to_str().unwrap(),
            "--backend",
            backend.to_str().unwrap(),
            "--until",
            "zephyr",
        ])
        .output()
        .unwrap();
    assert!(
        ep_out.status.success(),
        "episode failed: {}",
        String::from_utf8_lossy(&ep_out.stderr)
    );
    let ep_json: Value = serde_json::from_slice(&ep_out.stdout).unwrap();
    let proof_path = PathBuf::from(ep_json["proof_path"].as_str().unwrap());
    let start_save_path = PathBuf::from(ep_json["start_save_path"].as_str().unwrap());
    assert!(proof_path.is_file(), "missing {}", proof_path.display());
    assert!(
        start_save_path.is_file(),
        "missing {}",
        start_save_path.display()
    );
    println!(
        "episode zephyr ok frames={} elapsed={:.1}s",
        ep_json["frames"],
        started.elapsed().as_secs_f64()
    );

    // 2. Verify unmodified RunProof v3 via `brutemon verify` -> exit 0.
    let ok_out = Command::new(exe)
        .args([
            "verify",
            proof_path.to_str().unwrap(),
            "--rom",
            rom.to_str().unwrap(),
            "--backend",
            backend.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        ok_out.status.code(),
        Some(0),
        "verify failed on valid run-proof.json: stdout={} stderr={}",
        String::from_utf8_lossy(&ok_out.stdout),
        String::from_utf8_lossy(&ok_out.stderr)
    );
    let ok_json: Value = serde_json::from_slice(&ok_out.stdout).unwrap();
    assert_eq!(ok_json["schema_version"], 3);
    assert_eq!(ok_json["result"], "verified");
    assert!(ok_json["first_failed_milestone"].is_null());
    assert!(ok_json["unverified_stats"].is_object());
    let milestones = ok_json["verified_milestones"].as_array().unwrap();
    assert_eq!(milestones.len(), 2);
    assert_eq!(milestones[0]["name"], "poke_balls");
    assert_eq!(milestones[0]["ok"], true);
    assert_eq!(milestones[1]["name"], "zephyr_badge");
    assert_eq!(milestones[1]["ok"], true);
    println!(
        "verify valid ok milestones={} elapsed={:.1}s",
        milestones.len(),
        started.elapsed().as_secs_f64()
    );

    // 3. Flip ONE middle input run between poke_balls and zephyr_badge and
    // confirm `brutemon verify` exits 1 naming zephyr_badge as first failure.
    let raw = fs::read(&proof_path).unwrap();
    let parsed = RunProof::read(&raw).unwrap();
    let inputs = parsed.schedule().unwrap();
    let (flipped_inputs, flipped_frame, old_keys, new_keys) = flip_one_input_run_between(
        &inputs,
        parsed.milestones[0].frame,
        parsed.milestones[1].frame,
    )
    .unwrap();
    let mut tampered = parsed.clone();
    tampered.inputs = flipped_inputs.encode();
    tampered.validate().unwrap();
    let tampered_path = session_dir.join("tampered-run-proof.json");
    fs::write(
        &tampered_path,
        serde_json::to_vec_pretty(&tampered).unwrap(),
    )
    .unwrap();

    let bad_out = Command::new(exe)
        .args([
            "verify",
            tampered_path.to_str().unwrap(),
            "--rom",
            rom.to_str().unwrap(),
            "--backend",
            backend.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        bad_out.status.code(),
        Some(1),
        "verify should fail on tampered run-proof: stdout={} stderr={}",
        String::from_utf8_lossy(&bad_out.stdout),
        String::from_utf8_lossy(&bad_out.stderr)
    );
    let bad_json: Value = serde_json::from_slice(&bad_out.stdout).unwrap();
    assert_eq!(bad_json["schema_version"], 3);
    assert_eq!(bad_json["result"], "failed");
    assert_eq!(bad_json["first_failed_milestone"]["index"], 1);
    assert_eq!(bad_json["first_failed_milestone"]["name"], "zephyr_badge");
    assert_eq!(
        bad_json["first_failed_milestone"]["frame"],
        parsed.milestones[1].frame
    );
    assert_eq!(bad_json["verified_milestones"][0]["ok"], true);
    assert_eq!(bad_json["verified_milestones"][1]["ok"], false);
    println!(
        "verify tamper ok flipped={flipped_frame} ({old_keys}->{new_keys}) first_failed=zephyr_badge@{} elapsed={:.1}s",
        parsed.milestones[1].frame,
        started.elapsed().as_secs_f64()
    );

    // 4. Malformed JSON and unsupported schema version exit 1 cleanly.
    let garbage_path = session_dir.join("garbage.json");
    fs::write(&garbage_path, b"{not valid json").unwrap();
    let garbage = Command::new(exe)
        .args([
            "verify",
            garbage_path.to_str().unwrap(),
            "--rom",
            rom.to_str().unwrap(),
            "--backend",
            backend.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(garbage.status.code(), Some(1));

    let future_path = session_dir.join("future-schema.json");
    fs::write(&future_path, br#"{"schema_version":99}"#).unwrap();
    let future = Command::new(exe)
        .args([
            "verify",
            future_path.to_str().unwrap(),
            "--rom",
            rom.to_str().unwrap(),
            "--backend",
            backend.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(future.status.code(), Some(1));
}
