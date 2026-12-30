//! Companion validation runs without a display, native bridge or game.
#![cfg(feature = "desktop")]

use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const SAMPLE: &str = "agent/skills/pokebrute/assets/companion.json";

struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "pokebrute-companion-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("home")).unwrap();
        Self(root)
    }

    fn check(&self, profile: &Path, extra: &[&str]) -> Output {
        let home = self.0.join("home");
        let output = Command::new(env!("CARGO_BIN_EXE_pokebrute"))
            .env("HOME", &home)
            .env("LOCALAPPDATA", &home)
            .env("XDG_CONFIG_HOME", &home)
            .env("POKEBRUTE_BACKEND", self.0.join("missing-bridge"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["play", "--check-companion"])
            .arg(profile)
            .args(extra)
            .output()
            .unwrap();
        assert!(fs::read_dir(home).unwrap().next().is_none());
        output
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn rejected(output: Output, reason: &str) {
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{error}");
    assert!(output.stdout.is_empty());
    assert!(error.contains(reason), "{error}");
}

#[test]
fn check_sample_without_launching_or_saving() {
    let scratch = Scratch::new("sample");
    let output = scratch.check(Path::new(SAMPLE), &[]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        json!({"valid": true, "name": "His Hootness", "version": 1, "reactions": 56})
    );
    for option in ["--sessions", "--session"] {
        rejected(
            scratch.check(Path::new(SAMPLE), &[option, "missing"]),
            "--check-companion on its own",
        );
    }
}

#[test]
fn check_rejects_unknown_fields_and_enforces_the_byte_limit() {
    let scratch = Scratch::new("limits");
    let profile = scratch.0.join("companion.json");
    let mut bytes = fs::read(SAMPLE).unwrap();
    let mut data: Value = serde_json::from_slice(&bytes).unwrap();
    data["command"] = json!("run");
    fs::write(&profile, data.to_string()).unwrap();
    rejected(scratch.check(&profile, &[]), "unknown field `command`");

    // Whitespace keeps the JSON valid on both sides of the limit.
    bytes.resize(3200, b' ');
    fs::write(&profile, &bytes).unwrap();
    assert!(scratch.check(&profile, &[]).status.success());
    bytes.push(b' ');
    fs::write(&profile, bytes).unwrap();
    rejected(scratch.check(&profile, &[]), "3200-byte limit");
}
