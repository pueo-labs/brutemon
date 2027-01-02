//! First-run navigation as seen through redirected CLI output.
use std::process::Command;

fn run(args: &[&str], code: i32) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_brutemon"))
        .args(args)
        .env("NO_COLOR", "1")
        .env_remove("POKEBRUTE_BACKEND")
        .output()
        .unwrap();
    let legacy = Command::new(env!("CARGO_BIN_EXE_pokebrute"))
        .args(args)
        .env("NO_COLOR", "1")
        .env_remove("POKEBRUTE_BACKEND")
        .output()
        .unwrap();
    assert_eq!(legacy.status, output.status, "{args:?}");
    assert_eq!(legacy.stdout, output.stdout, "{args:?}");
    assert_eq!(legacy.stderr, output.stderr, "{args:?}");
    assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
    let (message, unused) = if code == 0 {
        (output.stdout, output.stderr)
    } else {
        (output.stderr, output.stdout)
    };
    assert!(unused.is_empty(), "{args:?}: unexpected second stream");
    let text = String::from_utf8(message).unwrap();
    assert!(text.ends_with('\n'), "{args:?}: {text:?}");
    for line in text.lines() {
        assert!(!line.chars().any(char::is_control), "{args:?}: {line:?}");
    }
    text
}

fn check_width(text: &str) {
    for line in text.lines() {
        assert!(line.len() <= 80, "help exceeds 80 columns: {line:?}");
    }
}

#[test]
fn every_listed_task_has_three_equivalent_help_paths() {
    let top = run(&["--help"], 0);
    check_width(&top);
    for args in [&[][..], &["help"], &["-h"]] {
        assert_eq!(run(args, 0), top);
    }
    let (index, examples) = top.split_once("Safe examples:").unwrap();
    assert!(examples.contains("brutemon help prepare"));
    assert!(examples.contains("POKEBRUTE_SESSIONS"));
    let groups = [
        ("Start and library:", "doctor guide prepare library inspect"),
        (
            "Play and autopilot:",
            "play replay reach episode campaign rotate-lead train-reserve kanto-badge grind party-goal fastest-finish travel",
        ),
        ("Hunt:", "starter-search hunt hunt-stats hunt-charts"),
        (
            "Collection and names:",
            "collection-preview name-preview plan-prep",
        ),
        ("Proof and saves:", "verify milestone-save export recover"),
        (
            "Cartridge reader (GB Operator):",
            "cart-info cart-dump cart-verify cart-write",
        ),
        ("Diagnostics:", "smoke worker"),
        ("Expert and agent:", "model-eval mcp"),
    ];
    let mut sections = index.trim_end().split("\n\n").skip(1);
    for (heading, names) in groups {
        let mut lines = sections.next().expect(heading).lines();
        assert_eq!(lines.next(), Some(heading));
        let commands: Vec<_> = lines
            .map(|line| line.split_whitespace().next().unwrap())
            .collect();
        assert_eq!(commands.join(" "), names, "{heading}");
        for name in commands {
            let disabled = !cfg!(feature = "desktop") && matches!(name, "play" | "replay");
            let code = if disabled { 2 } else { 0 };
            let help = run(&["help", name], code);
            assert_eq!(run(&[name, "--help"], code), help, "{name}");
            assert_eq!(run(&[name, "-h"], code), help, "{name}");
            check_width(&help);
            if disabled {
                assert!(help.contains("no desktop window"));
                assert!(help.contains("--features desktop"));
                assert_eq!(run(&[name], 2), help);
            } else {
                assert_eq!(help.split_whitespace().nth(2), Some(name), "{help}");
                assert!(help.starts_with("Usage: brutemon "));
            }
        }
    }
    assert!(sections.next().is_none(), "unrecognized command group");
}

#[test]
fn version_and_help_reject_extra_words_instead_of_ignoring_them() {
    let version = run(&["--version"], 0);
    assert!(version.starts_with(concat!("brutemon ", env!("CARGO_PKG_VERSION"), " ")));
    assert_eq!(run(&["version"], 0), version);
    for flag in ["--version", "version"] {
        for extra in ["--json", "--help", "campaign"] {
            assert!(run(&[flag, extra], 2).contains("Usage: brutemon --version"));
        }
    }
    for args in [
        &["help", "campaign", "extra"][..],
        &["--help", "campaign"],
        &["-h", "campaign"],
        &["campaign", "--help", "extra"],
        &["campaign", "--until", "C1", "-h"],
        &["verify", "proof", "--help"],
        &["cart-write", "-h", "--help"],
    ] {
        let msg = run(args, 2);
        assert!(msg.starts_with("Usage: brutemon "), "{args:?}: {msg}");
    }
}

#[test]
fn unknown_help_targets_keep_unicode_and_escape_terminal_controls() {
    let name = "café\u{1b}\u{9b}\u{202e}\n\t";
    let msg = run(&["help", name], 2);
    assert_eq!(msg, run(&[name], 2));
    assert!(msg.contains("Unknown command"));
    assert!(msg.contains(r"café\u{1b}\u{9b}\u{202e}\n\t"), "{msg:?}");
    assert!(msg.contains("brutemon --help"));
    assert_eq!(msg.lines().count(), 1);
}
