fn git(args: &[&str]) -> Option<String> {
    // An unpacked source archive must not inherit an enclosing project's SHA.
    let output = std::process::Command::new("git")
        .arg("--git-dir=.git")
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?;
    let line = value.trim_end();
    (!line.is_empty() && !line.contains(['\r', '\n'])).then(|| line.to_owned())
}

fn watch(name: &str) {
    // Resolve paths through Git so linked worktrees use the right directory.
    if let Some(path) = git(&["rev-parse", "--git-path", name])
        && std::path::Path::new(&path).is_file()
    {
        println!("cargo:rerun-if-changed={path}");
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    watch("HEAD");
    // A commit on the current branch leaves the symbolic HEAD file unchanged.
    if let Some(branch) = git(&["symbolic-ref", "--quiet", "HEAD"]) {
        watch(&branch);
        watch("packed-refs");
        watch("logs/HEAD");
    }
    let commit = git(&["rev-parse", "--short=12", "HEAD"])
        .filter(|value| value.bytes().all(|b| b.is_ascii_hexdigit()))
        .unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=POKEBRUTE_COMMIT={commit}");
}
