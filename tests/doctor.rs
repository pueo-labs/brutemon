//! Exercise doctor without a ROM, native build or real session.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn doctor(backend: &Path, sessions: &Path, extra: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_pokebrute"))
        .args(["doctor", "--backend"])
        .arg(backend)
        .args(extra)
        .env("POKEBRUTE_SESSIONS", sessions)
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(!output.stdout.contains(&0x1b));
    String::from_utf8(output.stdout).unwrap()
}

fn check<'a>(report: &'a Value, name: &str) -> &'a Value {
    report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["name"] == name)
        .unwrap()
}

#[test]
fn missing_and_broken_bridges_have_different_recovery_steps() {
    let base = std::env::temp_dir().join(format!("pokebrute-doctor-cli-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    let sessions = base.join("sessions");
    let bridge = base.join(format!("missing-bridge{}", std::env::consts::DLL_SUFFIX));
    let missing: Value = serde_json::from_str(&doctor(&bridge, &sessions, &["--json"])).unwrap();
    assert_eq!(missing["ok"], false);
    assert_eq!(check(&missing, "bridge")["reason"], "bridge_missing");
    assert_eq!(check(&missing, "worker")["status"], "skipped");
    assert_eq!(check(&missing, "sessions")["status"], "ok");
    assert_eq!(fs::read_dir(&sessions).unwrap().count(), 0);
    assert_eq!(missing["readiness"]["core"]["status"], "blocked");
    assert_eq!(missing["readiness"]["game"]["status"], "not_tested");
    #[cfg(not(feature = "desktop"))]
    assert_eq!(missing["readiness"]["desktop"]["status"], "unsupported");

    fs::write(&bridge, b"invalid library").unwrap();
    let blocked = base.join("regular-file");
    fs::write(&blocked, b"preserve me").unwrap();
    let broken: Value =
        serde_json::from_str(&doctor(&bridge, &blocked, &["--json", "--verbose"])).unwrap();
    assert_eq!(check(&broken, "bridge")["reason"], "bridge_load_failed");
    assert_eq!(check(&broken, "worker")["reason"], "bridge_unavailable");
    assert_eq!(
        check(&broken, "sessions")["reason"],
        "sessions_not_writable"
    );
    assert_eq!(fs::read(&blocked).unwrap(), b"preserve me");
    let text = doctor(&bridge, &sessions, &[]);
    assert!(!text.contains("not found"));
    let next = check(&broken, "bridge")["next_step"].as_str().unwrap();
    assert!(next.contains("dependencies"));
    assert!(text.contains(next));
    assert_ne!(check(&missing, "bridge")["next_step"], next);
    fs::remove_dir_all(base).unwrap();
}
