//! Install check: native bridge, generated ROM, and optional desktop devices.
//! No commercial ROM is read.

use crate::runtime::{self, ABI_VERSION};
use pokebrute::{
    Result,
    client::Client,
    control::Owner,
    game::{self, observe::SNAPSHOT_BYTES},
    probe,
    protocol::{Command, FRAME_BYTES, MEMORY_BYTES, Segment},
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize)]
struct Report {
    ok: bool,
    checks: Vec<Check>,
    readiness: BTreeMap<&'static str, Scope>,
}

#[derive(Serialize)]
struct Scope {
    status: &'static str,
    reason: &'static str,
    next_step: &'static str,
}

impl Scope {
    fn new(status: &'static str, reason: &'static str, next_step: &'static str) -> Self {
        Self {
            status,
            reason,
            next_step,
        }
    }
}

#[derive(Serialize)]
struct Check {
    name: &'static str,
    detail: String,
    #[serde(flatten)]
    result: Scope,
}

impl Check {
    fn ok(name: &'static str, detail: String) -> Self {
        Self {
            name,
            detail,
            result: Scope::new("ok", "passed", ""),
        }
    }

    fn failure(
        name: &'static str,
        detail: String,
        reason: &'static str,
        next_step: &'static str,
    ) -> Self {
        Self {
            name,
            detail,
            result: Scope::new("fail", reason, next_step),
        }
    }

    fn worker_failure(detail: String) -> Self {
        Self::failure(
            "worker",
            detail,
            "worker_failed",
            "Check worker execution permissions and retry with a matching trusted bridge.",
        )
    }

    fn storage_failure(root: &Path, error: &std::io::Error) -> Self {
        Self::failure(
            "sessions",
            format!("not writable {}: {}", root.display(), game::io_text(error)),
            "sessions_not_writable",
            "Set POKEBRUTE_SESSIONS to a writable private directory with free space.",
        )
    }

    #[cfg(any(feature = "desktop", test))]
    fn warning(
        name: &'static str,
        detail: String,
        reason: &'static str,
        next_step: &'static str,
    ) -> Self {
        Self {
            name,
            detail,
            result: Scope::new("warn", reason, next_step),
        }
    }
}

impl Report {
    fn from_checks(checks: Vec<Check>) -> Self {
        let ok = checks.iter().all(|check| check.result.status != "fail");
        let core = if ok {
            Scope::new(
                "ready",
                "probe_passed",
                "Use brutemon help to choose a goal.",
            )
        } else {
            Scope::new(
                "blocked",
                "check_failed",
                "Resolve the failed checks and run doctor again.",
            )
        };
        let desktop = if !cfg!(feature = "desktop") {
            Scope::new(
                "unsupported",
                "desktop_not_built",
                "Use a desktop build for play or use the headless commands.",
            )
        } else if !ok {
            Scope::new(
                "blocked",
                "check_failed",
                "Resolve the core failures before opening a window.",
            )
        } else {
            Scope::new(
                "not_tested",
                "window_not_opened",
                "Use brutemon help play to try a window and input.",
            )
        };
        let cartridge = if cfg!(unix) {
            Scope::new(
                "not_tested",
                "reader_not_probed",
                "Use brutemon cart-info for a read-only reader check.",
            )
        } else {
            Scope::new(
                "unsupported",
                "reader_unsupported",
                "Use Linux or macOS for cartridge commands.",
            )
        };
        let game = Scope::new(
            "not_tested",
            "no_game_checked",
            "Run brutemon guide --rom FILE to check supported goals for your own game.",
        );
        Self {
            ok,
            checks,
            readiness: BTreeMap::from([
                ("core", core),
                ("desktop", desktop),
                ("cartridge", cartridge),
                ("game", game),
            ]),
        }
    }
}

pub fn run(options: &BTreeMap<String, String>) -> Result<i32> {
    let mut checks = match bridge_check(options) {
        Ok((path, bridge)) => vec![bridge, worker_check(&path)],
        Err(bridge) => {
            let status = if bridge.result.reason == "bridge_missing" {
                "skipped"
            } else {
                "fail"
            };
            let worker = Check {
                name: "worker",
                detail: "not run because the bridge check failed".into(),
                result: Scope::new(
                    status,
                    "bridge_unavailable",
                    "Resolve the bridge check first.",
                ),
            };
            vec![bridge, worker]
        }
    };
    checks.extend(peripherals());
    checks.push(sessions_check(&session_root()));
    let report = Report::from_checks(checks);
    if options.contains_key("--json") {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        let color = color_enabled();
        println!(
            "{}\n",
            if report.ok {
                "Ready for headless use"
            } else {
                "Not ready"
            }
        );
        for check in &report.checks {
            let status = format_status(check.result.status, color);
            println!(
                "{}: {} {}",
                check.name,
                status,
                pokebrute::printable::printable(&check.detail)
                    .replace('\n', "\\n")
                    .replace('\t', "\\t")
            );
            if !check.result.next_step.is_empty() {
                println!("  Next step: {}", check.result.next_step);
            }
        }
        println!("\nReadiness");
        for name in ["core", "desktop", "cartridge", "game"] {
            let scope = &report.readiness[name];
            let status = scope.status.replace('_', " ");
            println!("  {name}: {status}\n    {}", scope.next_step);
        }
    }
    Ok(if report.ok { 0 } else { 1 })
}

fn color_enabled() -> bool {
    use std::io::IsTerminal;
    std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

fn format_status(status: &str, color: bool) -> String {
    if !color {
        return status.to_string();
    }
    match status {
        "ok" => "\x1b[32mok\x1b[0m".to_string(),
        "warn" => "\x1b[33mwarn\x1b[0m".to_string(),
        "fail" => "\x1b[31mfail\x1b[0m".to_string(),
        "skipped" => "\x1b[2mskipped\x1b[0m".to_string(),
        other => other.to_string(),
    }
}

const BUILD_BRIDGE: &str = "Pass --backend LIBRARY or build the native bridge with CMake:\n  cmake -S native -B build/native -DCMAKE_BUILD_TYPE=Release\n  cmake --build build/native --config Release --parallel";

fn bridge_check(
    options: &BTreeMap<String, String>,
) -> std::result::Result<(PathBuf, Check), Check> {
    let verbose = options.contains_key("--verbose");
    let missing = |error: String| {
        Check::failure(
            "bridge",
            if verbose {
                format!("native bridge not found: {error}")
            } else {
                "native bridge not found".into()
            },
            "bridge_missing",
            BUILD_BRIDGE,
        )
    };
    let path = crate::backend(options).map_err(|err| missing(err.to_string()))?;
    let unavailable = |error: String| {
        Check::failure(
            "bridge",
            if verbose {
                format!("cannot access native bridge {}: {error}", path.display())
            } else {
                "cannot access native bridge file".into()
            },
            "bridge_inaccessible",
            "Check permissions and pass --backend with a trusted library file.",
        )
    };
    match fs::metadata(&path) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => return Err(unavailable("expected a regular file".into())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(missing(path.display().to_string()));
        }
        Err(error) => return Err(unavailable(game::io_text(&error))),
    }
    // A bare file name can trigger an OS library search. Probe the same
    // explicit file in both this process and the generated-ROM worker.
    let path = std::path::absolute(&path).map_err(|error| unavailable(game::io_text(&error)))?;
    let info = runtime::describe(&path).map_err(|error| {
        Check::failure(
            "bridge",
            if verbose {
                error.to_string()
            } else {
                "native bridge exists but could not be loaded".into()
            },
            "bridge_load_failed",
            "Check the library architecture and dependencies. Retry doctor --verbose.",
        )
    })?;
    let check = bridge_identity(info)?;
    Ok((path, check))
}

fn bridge_identity(info: runtime::BridgeInfo) -> std::result::Result<Check, Check> {
    if info.abi == ABI_VERSION {
        Ok(Check::ok(
            "bridge",
            format!("abi {} engine {}", info.abi, info.engine),
        ))
    } else {
        Err(Check::failure(
            "bridge",
            format!(
                "ABI mismatch: bridge reports {}, this build requires {ABI_VERSION}",
                info.abi
            ),
            "bridge_abi_mismatch",
            "Rebuild the native bridge from the same revision as this executable.",
        ))
    }
}

fn worker_check(backend: &Path) -> Check {
    let executable = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => return Check::worker_failure(format!("worker spawn: {error}")),
    };
    let mut client = match Client::spawn_probe(&executable, backend, true) {
        Ok(client) => client,
        Err(error) => return Check::worker_failure(format!("worker spawn: {error}")),
    };
    let started = match client.request(Command::Control {
        owner: Owner::Agent,
    }) {
        Ok(reply) => reply,
        Err(error) => return Check::worker_failure(format!("worker control: {error}")),
    };
    if let Some(error) = &started.header.error {
        return Check::worker_failure(format!("worker control: {error}"));
    }
    let reply = match client.request(Command::Run {
        segments: vec![Segment {
            keys: 0,
            frames: probe::DOCTOR_FRAMES,
        }],
        epoch: started.header.epoch,
        owner: Owner::Agent,
        video: true,
        observe: true,
    }) {
        Ok(reply) => reply,
        Err(error) => return Check::worker_failure(format!("worker run: {error}")),
    };
    if let Some(error) = &reply.header.error {
        return Check::worker_failure(format!("frame check: {error}"));
    }
    let hash = game::sha256(&reply.pixels);
    if reply.pixels.len() != FRAME_BYTES || hash != probe::FRAME_SHA256 {
        return Check::worker_failure(format!("frame check: sha256 {hash}"));
    }
    let memory_ok = reply.memory.len() == MEMORY_BYTES
        && reply.memory[0] == probe::WRAM_SIGNATURE
        && reply.memory[SNAPSHOT_BYTES] == probe::WRAM_SIGNATURE
        && reply.memory[1].wrapping_add(1) == reply.memory[SNAPSHOT_BYTES + 1];
    if !memory_ok {
        let signature = reply.memory.first().copied().unwrap_or(0);
        let earlier = reply.memory.get(1).copied().unwrap_or(0);
        let later = reply.memory.get(SNAPSHOT_BYTES + 1).copied().unwrap_or(0);
        return Check::worker_failure(format!(
            "frame check: wram {signature:02x} counter {earlier} {later}"
        ));
    }
    if let Err(error) = client.stop() {
        return Check::worker_failure(format!("worker shutdown: {error}"));
    }
    Check::ok(
        "worker",
        format!(
            "frames {} wram {:02x} sha256 {hash}",
            reply.header.frame,
            probe::WRAM_SIGNATURE
        ),
    )
}

#[cfg(feature = "desktop")]
fn peripherals() -> Vec<Check> {
    let audio = match crate::desktop::output_device() {
        Ok((name, rate)) => Check::ok("audio", format!("{name} {rate} Hz")),
        Err(error) => Check::warning(
            "audio",
            error.to_string(),
            "audio_unavailable",
            "Check the default output device or continue without audio.",
        ),
    };
    vec![audio, gamepad_check(crate::desktop::gamepad_names())]
}

#[cfg(any(feature = "desktop", test))]
fn gamepad_check(devices: Result<Vec<String>>) -> Check {
    match devices {
        Ok(names) if names.is_empty() => Check::warning(
            "gamepad",
            "no gamepads".into(),
            "gamepad_missing",
            "Connect a controller or use the keyboard.",
        ),
        Ok(names) => Check::ok("gamepad", names.join(", ")),
        Err(error) => Check::warning(
            "gamepad",
            error.to_string(),
            "gamepad_unavailable",
            "Check controller permissions or use the keyboard.",
        ),
    }
}

#[cfg(not(feature = "desktop"))]
fn peripherals() -> Vec<Check> {
    Vec::new()
}

fn sessions_check(root: &Path) -> Check {
    let existed = root.exists();
    if let Err(error) = fs::create_dir_all(root) {
        return Check::storage_failure(root, &error);
    }
    // A fresh name, created new: a link planted at the name is never followed.
    let probe_file = root.join(format!(".doctor-write-{}", std::process::id()));
    let mut file = match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe_file)
    {
        Ok(file) => file,
        Err(error) => return Check::storage_failure(root, &error),
    };
    let written = std::io::Write::write_all(&mut file, b"ok");
    drop(file);
    let removed = fs::remove_file(&probe_file);
    if let Err(error) = written.and(removed) {
        return Check::storage_failure(root, &error);
    }
    let free = match free_bytes(root) {
        Ok(bytes) => {
            let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            format!("free {:.1} GB", gb)
        }
        Err(error) => format!("free space unavailable: {}", game::io_text(&error)),
    };
    let prefix = if existed {
        format!("{}", root.display())
    } else {
        format!("created {}", root.display())
    };
    Check::ok("sessions", format!("{prefix} {free} writable"))
}

/// Where sessions live: `POKEBRUTE_SESSIONS`, or the application's data
/// directory. Both command names use the original directories even on
/// fresh installs, so switching binaries never splits an existing library.
pub(crate) fn session_root() -> PathBuf {
    if let Some(path) = std::env::var_os("POKEBRUTE_SESSIONS")
        && !path.is_empty()
    {
        return PathBuf::from(path);
    }
    data_sessions()
}

#[cfg(windows)]
fn data_sessions() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    windows_sessions(local.as_deref())
}

#[cfg(any(windows, test))]
fn windows_sessions(local: Option<&Path>) -> PathBuf {
    local
        .unwrap_or(Path::new("."))
        .join("pokebrute")
        .join("sessions")
}

#[cfg(not(windows))]
fn data_sessions() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let xdg = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    unix_sessions(&home, xdg.as_deref(), cfg!(target_os = "macos"))
}

#[cfg(not(windows))]
fn unix_sessions(home: &Path, xdg: Option<&Path>, macos: bool) -> PathBuf {
    let default = home.join(".local/share");
    let xdg = xdg.filter(|path| !path.as_os_str().is_empty());
    if !macos || !home.is_absolute() {
        return xdg.unwrap_or(&default).join("pokebrute/sessions");
    }

    // A Finder launch can have a different environment from a terminal.
    // Keep both legacy locations discoverable. Only a confirmed absence lets
    // us switch roots, so inaccessible libraries surface their original error.
    for data in xdg.into_iter().chain([default.as_path()]) {
        let path = data.join("pokebrute/sessions");
        match fs::symlink_metadata(&path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => (),
            _ => return path,
        }
    }
    home.join("Library/Application Support/PokéBrute/sessions")
}

#[cfg(unix)]
fn free_bytes(path: &Path) -> std::io::Result<u64> {
    use std::os::unix::ffi::OsStrExt;
    let bytes = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
    let mut buf = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `bytes` is a NUL-terminated directory path. On success, statvfs
    // has written a complete statvfs into `buf`.
    let rc = unsafe { libc::statvfs(bytes.as_ptr(), buf.as_mut_ptr()) };
    if rc != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: statvfs returned success, so `buf` holds a complete value.
    let buf = unsafe { buf.assume_init() };
    Ok(buf
        .f_frsize
        .disk_count()
        .saturating_mul(buf.f_bavail.disk_count()))
}

#[cfg(unix)]
trait DiskCount {
    fn disk_count(self) -> u64;
}

#[cfg(unix)]
impl DiskCount for u64 {
    fn disk_count(self) -> u64 {
        self
    }
}

#[cfg(all(unix, not(target_os = "linux")))]
impl DiskCount for u32 {
    fn disk_count(self) -> u64 {
        u64::from(self)
    }
}

#[cfg(windows)]
fn free_bytes(path: &Path) -> std::io::Result<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free = 0u64;
    // SAFETY: `wide` is NUL-terminated UTF-16. `free` is the available-byte out parameter.
    let rc = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if rc == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(free)
    }
}

#[cfg(windows)]
unsafe extern "system" {
    fn GetDiskFreeSpaceExW(
        directory: *const u16,
        available: *mut u64,
        total: *mut u64,
        total_free: *mut u64,
    ) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_existing_library(root: &Path) {
        // An unreadable session must still be listed for recovery. This
        // only tests discovery and preservation, never a real game.
        let old = root.join("existing");
        fs::create_dir_all(&old).unwrap();
        let manifest = old.join("session.json");
        fs::write(&manifest, b"preserve").unwrap();
        let view = pokebrute::session::library::list(root).unwrap();
        assert_eq!(view.sessions.len(), 1);
        assert_eq!(view.sessions[0].directory, old.display().to_string());
        assert!(view.sessions[0].problem.is_some());
        assert_eq!(fs::read(manifest).unwrap(), b"preserve");
        assert_eq!(fs::read_dir(&old).unwrap().count(), 1);
    }

    #[test]
    fn windows_uses_the_original_library_for_new_and_existing_installs() {
        let local = std::env::temp_dir().join(format!("brutemon-win-test-{}", std::process::id()));
        fs::create_dir(&local).unwrap();
        let legacy = local.join("pokebrute").join("sessions");
        assert_eq!(windows_sessions(Some(&local)), legacy);
        assert!(!legacy.exists());
        assert_existing_library(&legacy);
        assert_eq!(windows_sessions(Some(&local)), legacy);
        assert_eq!(
            windows_sessions(None),
            Path::new(".").join("pokebrute").join("sessions")
        );
        assert!(!local.join("brutemon").exists());
        fs::remove_dir_all(local).unwrap();
    }

    #[cfg(not(windows))]
    #[test]
    fn macos_prefers_existing_libraries_and_never_moves_them() {
        let home = std::env::temp_dir().join(format!("pokebrute-mac-test-{}", std::process::id()));
        fs::create_dir(&home).unwrap();
        let xdg = home.join("custom");
        let native = home.join("Library/Application Support/PokéBrute/sessions");
        let legacy = home.join(".local/share/pokebrute/sessions");
        let custom = xdg.join("pokebrute/sessions");
        assert_eq!(unix_sessions(&home, None, false), legacy);
        assert_eq!(unix_sessions(&home, Some(&xdg), false), custom);
        assert_eq!(unix_sessions(&home, Some(&xdg), true), native);
        assert_eq!(fs::read_dir(&home).unwrap().count(), 0);

        fs::create_dir_all(&legacy).unwrap();
        assert_eq!(unix_sessions(&home, None, true), legacy);
        assert_eq!(unix_sessions(&home, Some(&xdg), true), legacy);
        // A non-directory ancestor is an error, not a missing library.
        fs::write(&xdg, b"blocked").unwrap();
        assert_eq!(unix_sessions(&home, Some(&xdg), true), custom);
        fs::remove_file(&xdg).unwrap();
        fs::create_dir_all(&custom).unwrap();
        assert_eq!(unix_sessions(&home, Some(&xdg), true), custom);
        assert!(legacy.is_dir());
        assert!(!native.exists());
        assert_existing_library(&unix_sessions(&home, None, false));
        assert_existing_library(&unix_sessions(&home, Some(&xdg), false));
        let finder = home.join("finder");
        let support = finder.join("Library/Application Support/PokéBrute/sessions");
        assert_existing_library(&support);
        assert_eq!(unix_sessions(&finder, None, true), support);
        assert_eq!(unix_sessions(&home, Some(&xdg), true), custom);
        assert_eq!(unix_sessions(&home, None, true), legacy);
        assert!(!home.join("Library/Application Support/Brutémon").exists());
        assert!(!home.join(".local/share/brutemon").exists());
        assert!(!xdg.join("brutemon").exists());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn abi_and_worker_failures_block_core_but_optional_devices_do_not() {
        let bridge = |abi| {
            bridge_identity(runtime::BridgeInfo {
                abi,
                engine: "test".into(),
            })
        };
        let mismatch = bridge(ABI_VERSION + 1).err().unwrap();
        assert_eq!(mismatch.result.reason, "bridge_abi_mismatch");
        assert!(!mismatch.result.next_step.is_empty());
        let broken = Report::from_checks(vec![mismatch]);
        assert!(!broken.ok);
        assert_eq!(broken.readiness["core"].status, "blocked");
        let worker = Report::from_checks(vec![Check::worker_failure("frame check".into())]);
        assert!(!worker.ok);
        assert_eq!(worker.checks[0].result.reason, "worker_failed");

        let gamepad = gamepad_check(Ok(Vec::new()));
        assert_eq!(gamepad.result.reason, "gamepad_missing");
        assert_eq!(gamepad.result.status, "warn");
        let report = Report::from_checks(vec![
            bridge(ABI_VERSION).ok().unwrap(),
            Check::ok("worker", "probe".into()),
            gamepad,
            Check::ok("sessions", "writable".into()),
        ]);
        assert!(report.ok);
        assert_eq!(report.readiness["core"].status, "ready");
        assert!(report.readiness["core"].next_step.contains("brutemon help"));
        assert!(
            report.readiness["game"]
                .next_step
                .contains("brutemon guide")
        );
        assert_eq!(
            report.readiness["desktop"].status,
            if cfg!(feature = "desktop") {
                "not_tested"
            } else {
                "unsupported"
            }
        );
        assert_eq!(
            report.readiness["cartridge"].status,
            if cfg!(unix) {
                "not_tested"
            } else {
                "unsupported"
            }
        );
        assert_eq!(report.readiness["game"].status, "not_tested");
    }

    #[test]
    fn sessions_check_handles_existing_and_missing_directories() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("pokebrute-doctor-test-{}-{id}", std::process::id()));

        // 1. Missing directory: doctor reports "created"
        let missing = base.join("missing_sessions");
        let check = sessions_check(&missing);
        assert_eq!(check.result.status, "ok");
        assert!(check.detail.starts_with("created "), "{:?}", check.detail);
        assert!(missing.is_dir());

        // 2. Existing directory: doctor does not say "created"
        let check_existing = sessions_check(&missing);
        assert_eq!(check_existing.result.status, "ok");
        assert!(
            !check_existing.detail.starts_with("created "),
            "{:?}",
            check_existing.detail
        );

        assert_eq!(fs::read_dir(&missing).unwrap().count(), 0);
        let existing = missing.join(format!(".doctor-write-{}", std::process::id()));
        fs::write(&existing, b"untouched").unwrap();
        assert_eq!(sessions_check(&missing).result.status, "fail");
        assert_eq!(fs::read(&existing).unwrap(), b"untouched");
        fs::remove_dir_all(base).unwrap();
    }
}
