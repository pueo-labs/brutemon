//! Replay window for playing back a proof recording with video,
//! sound (at 1x), pause, speed control, and saved-state marker jumps.

use super::audio;
use crate::{find::Bridge, runtime::Runtime};
use pokebrute::{
    Result,
    flash::FlashLimiter,
    game::{self, Game},
    proof::{self, Check, Inputs},
    replay::{Marker, ReplaySession, ReplaySpeed, status_caption},
    session::evidence,
    takeover::TakeoverSession,
};
use slint::{
    CloseRequestResponse, ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, Timer,
    TimerMode, VecModel,
};
use std::{
    cell::OnceCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

slint::slint! {
    #[edition = "1.19"]
    import "assets/summit.ttf";
    import { Keycap } from "console.slint";
    import { Palette } from "std-widgets.slint";

    export global ReplayLook {
        in-out property <int> style;
        in-out property <color> face: #212e59;
        in-out property <color> text: #fff6db;
        in-out property <color> border: #788bc1;
        in-out property <color> accent: #ffce59;
    }
    component Button inherits Keycap {
        paper: ReplayLook.face; ink: ReplayLook.text; art-style: ReplayLook.style;
        edge: ReplayLook.border; highlight: ReplayLook.accent;
    }

    export struct MarkerItem { label: string, frame: int }

    component PlaybackBadge inherits Rectangle {
        in property <bool> manual;
        width: 104px; height: 30px; border-radius: 0px;
        background: manual ? #482d18 : #332867;
        border-width: 1px;
        border-color: manual ? #ffb273 : #b7abff;
        accessible-role: text;
        accessible-label: manual ? "Manual play" : "Replay";
        Text {
            text: root.manual ? "MANUAL" : "REPLAY";
            color: root.manual ? #ffd3ae : #eae6ff;
            font-size: 12px; font-weight: 700; letter-spacing: 1px;
            horizontal-alignment: center; vertical-alignment: center;
        }
    }

    // Only the filtered picture and two flags cross into the capture window.
    // Never pass operator text, paths, markers or diagnostic strings.
    export component AudienceWindow inherits Window {
        title: "Brutémon Audience";
        icon: @image-url("assets/mark.svg");
        preferred-width: 1280px; preferred-height: 720px;
        min-width: 320px; min-height: 240px;
        background: #090910;
        in property <image> picture;
        in property <bool> manual;
        in property <bool> failed;
        callback dismiss();
        forward-focus: viewer;
        viewer := FocusScope {
            key-pressed(event) => {
                if event.text == Key.Escape && !event.repeat {
                    root.dismiss();
                    return accept;
                }
                return reject;
            }
            if !root.failed: Image {
                width: parent.width; height: parent.height - 48px;
                y: 48px; source: root.picture;
                image-fit: contain; image-rendering: pixelated;
            }
            if root.failed: Text {
                text: "Playback unavailable"; color: #eae6ff; font-family: ReplayLook.style == 2 ? "" : "Summit Pixel"; font-size: 20px;
                horizontal-alignment: center; vertical-alignment: center;
            }
            PlaybackBadge { x: (parent.width - self.width) / 2; y: 9px; manual: root.manual; }
        }
    }

    export component ReplayApp inherits Window {
        title: "Brutémon Replay";
        icon: @image-url("assets/mark.svg");
        preferred-width: 960px; preferred-height: 680px;
        min-width: 720px; min-height: 520px;
        out property <bool> dark: Palette.color-scheme == ColorScheme.dark;
        in property <color> ink: dark ? #f5f4fc : #1d1d29;
        in property <color> secondary: dark ? #c2c0ce : #545363;
        in property <color> accent: dark ? #ffdc74 : #513578;
        in property <color> canvas: dark ? #111939 : #ede6ce;
        background: canvas;
        default-font-size: 14px;

        in property <string> game-title: "Loading recording";
        in property <bool> audience-open;
        in property <bool> audience-failed;
        in property <string> status-caption: "REPLAY  |  Game time 00:00 / 00:00";
        in property <string> note-text;
        in property <string> error-text;
        in property <image> game-image;
        in property <int> screen-width: 160;
        in property <int> screen-height: 144;
        in property <bool> paused: false;
        in property <bool> finished: false;
        in property <bool> taken-over: false;
        in property <bool> parked: false;
        in property <bool> flash-limiter-enabled: true;
        in property <bool> reduced-motion: false;
        in property <bool> clean-capture: false;
        in property <string> speed-text: "1x";
        in property <float> progress: 0;
        in property <[MarkerItem]> markers;

        callback toggle-pause();
        callback cycle-speed();
        callback jump-marker(int);
        callback takeover-key();
        callback hand-back();
        callback game-key(int, bool);
        callback toggle-flash-limiter();
        callback toggle-reduced-motion();
        callback toggle-clean-capture();
        callback toggle-audience();
        callback release-keys();
        callback focus-player();

        focus-player => { player-input.focus(); }

        function gb-key-code(text: string) -> int {
            if text == Key.UpArrow { return 64; }
            if text == Key.DownArrow { return 128; }
            if text == Key.LeftArrow { return 32; }
            if text == Key.RightArrow { return 16; }
            if text == "z" || text == "Z" { return 1; }
            if text == "x" || text == "X" { return 2; }
            if text == Key.Return { return 8; }
            if text == " " { return 4; }
            return 0;
        }

        VerticalLayout {
            padding: root.clean-capture ? 0px : 16px;
            spacing: root.clean-capture ? 0px : 12px;

            if !root.clean-capture: HorizontalLayout {
                height: 48px; spacing: 10px;
                VerticalLayout {
                    alignment: center; horizontal-stretch: 1; spacing: 3px;
                    Text {
                        text: root.game-title; color: root.ink;
                        font-family: ReplayLook.style == 2 ? "" : "Summit Pixel"; font-size: 19px; font-weight: 700; overflow: elide;
                    }
                    Text {
                        text: root.status-caption; color: root.secondary;
                        font-size: 13px; overflow: elide;
                    }
                }
                VerticalLayout {
                    alignment: center;
                    PlaybackBadge { manual: root.taken-over; }
                }
                Button {
                    text: root.audience-open ? "Close audience" : "Audience (C)";
                    accessible-label: "Toggle a separate audience window. Game pixels may show player names.";
                    clicked => { root.toggle-audience(); root.focus-player(); }
                }
                Button {
                    text: "1080p"; width: 64px;
                    accessible-label: "Clean 1080p view. Escape returns to the controls.";
                    clicked => { root.toggle-clean-capture(); root.focus-player(); }
                }
            }

            Rectangle {
                vertical-stretch: 1; background: #090910;
                border-radius: 0px;
                border-width: root.clean-capture ? 0px : 1px; border-color: #333342;
                player-input := FocusScope {
                    accessible-role: groupbox;
                    accessible-label: "Replay screen. Press T to take over on the displayed frame. Game keys do nothing before T.";
                    property <int> scale: max(
                        1,
                        min(
                            floor((self.width - 16px) / (root.screen-width * 1px)),
                            floor((self.height - 16px) / (root.screen-height * 1px))
                        )
                    );
                    changed has-focus => { if !self.has-focus { root.release-keys(); } }
                    key-pressed(event) => {
                        if event.repeat { return reject; }
                        if event.modifiers.control || event.modifiers.alt || event.modifiers.meta {
                            return reject;
                        }
                        if event.text == Key.Escape && root.clean-capture {
                            root.toggle-clean-capture();
                            return accept;
                        }
                        if event.text == "c" || event.text == "C" ||
                            (event.text == Key.Escape && root.audience-open) {
                            root.toggle-audience();
                            return accept;
                        }
                        if root.error-text != "" { return reject; }
                        if root.taken-over && (event.text == "r" || event.text == "R") {
                            root.hand-back();
                            return accept;
                        }
                        if event.text == "t" || event.text == "T" {
                            root.takeover-key();
                            return accept;
                        }
                        if root.taken-over {
                            let code = root.gb-key-code(event.text);
                            if code != 0 {
                                root.game-key(code, true);
                                return accept;
                            }
                        }
                        if !root.taken-over && event.text == " " {
                            root.toggle-pause();
                            return accept;
                        }
                        if !root.taken-over && (event.text == "s" || event.text == "S") {
                            root.cycle-speed();
                            return accept;
                        }
                        return reject;
                    }
                    key-released(event) => {
                        if root.taken-over {
                            let code = root.gb-key-code(event.text);
                            if code != 0 {
                                root.game-key(code, false);
                                return accept;
                            }
                        }
                        return reject;
                    }
                    Image {
                        width: parent.scale * root.screen-width * 1px;
                        height: parent.scale * root.screen-height * 1px;
                        x: (parent.width - self.width) / 2;
                        y: (parent.height - self.height) / 2;
                        source: root.game-image;
                        image-fit: contain;
                        image-rendering: pixelated;
                    }
                    if root.error-text != "": Rectangle {
                        background: #0e1416; border-radius: 0px;
                        VerticalLayout {
                            alignment: center; padding: 32px; spacing: 8px;
                            Text {
                                text: "Playback unavailable"; color: #ff908a;
                                font-family: ReplayLook.style == 2 ? "" : "Summit Pixel"; font-size: 20px; font-weight: 600;
                            }
                            if !root.clean-capture: Text {
                                text: root.error-text; color: #f4f0df;
                                font-size: 13px; wrap: word-wrap;
                            }
                        }
                    }
                    if root.clean-capture: PlaybackBadge {
                        x: 14px; y: 14px; manual: root.taken-over;
                    }
                }
            }

            if !root.clean-capture: Rectangle {
                height: 6px; border-radius: 0px; background: root.dark ? #30303d : #e1dfef;
                Rectangle {
                    x: 0; y: 0; height: parent.height; border-radius: 0px;
                    background: root.finished && !root.taken-over ? #329c70 : root.accent;
                    width: parent.width * max(0, min(1, root.progress));
                }
            }

            if !root.clean-capture: HorizontalLayout {
                spacing: 8px;
                if !root.taken-over: Button {
                    text: root.paused ? "Resume" : "Pause"; width: 76px;
                    enabled: root.error-text == "";
                    clicked => { root.toggle-pause(); root.focus-player(); }
                }
                if !root.taken-over: Button {
                    text: root.speed-text; width: 52px;
                    accessible-label: "Replay speed. Faster speeds mute audio.";
                    enabled: root.error-text == "";
                    clicked => { root.cycle-speed(); root.focus-player(); }
                }
                for marker in root.markers: Button {
                    text: marker.label; width: 54px;
                    enabled: root.error-text == "" && !root.taken-over;
                    clicked => { root.jump-marker(marker.frame); root.focus-player(); }
                }
                Rectangle { horizontal-stretch: 1; }
                Button {
                    primary: true;
                    text: root.taken-over ? "Return to replay (R)" :
                          root.parked ? "Resume play (T)" : "Take control (T)";
                    enabled: root.error-text == "";
                    clicked => {
                        if root.taken-over { root.hand-back(); }
                        else { root.takeover-key(); }
                        root.focus-player();
                    }
                }
            }
            if !root.clean-capture: HorizontalLayout {
                spacing: 8px;
                Text {
                    text: root.audience-failed ? "Audience window unavailable" :
                          root.audience-open ? "Capture Brutémon Audience. Game pixels may include names." : root.note-text;
                    color: root.secondary;
                    font-size: 12px; overflow: elide; vertical-alignment: center;
                    horizontal-stretch: 1;
                }
                Button {
                    text: root.flash-limiter-enabled ? "Flash: On" : "Flash: Off"; width: 88px;
                    clicked => { root.toggle-flash-limiter(); root.focus-player(); }
                }
                Button {
                    text: root.reduced-motion ? "Motion: Low" : "Motion: Std"; width: 98px;
                    clicked => { root.toggle-reduced-motion(); root.focus-player(); }
                }
            }
        }
    }
}

/// Validated proof inputs ready to run in the replay worker.
pub struct LoadedReplay {
    pub title: String,
    model: u8,
    pub game: Game,
    pub rom: Vec<u8>,
    pub start: Vec<u8>,
    pub inputs: Inputs,
    pub markers: Vec<Marker>,
    pub bridge_note: Option<String>,
}

/// Validate that the proof directory, ROM, and native bridge agree before
/// booting the replay worker.
pub fn validate_replay_inputs(
    proof_dir: &Path,
    rom_path: &Path,
    backend: &Path,
) -> Result<LoadedReplay> {
    let (path, dir) = crate::resolve_proof_path(proof_dir)?;
    let bytes = game::read_bounded(&path, proof::MAX_BYTES, "proof")?;
    let rom = game::read_bounded(rom_path, game::MAX_ROM_SIZE, "ROM")?;
    struct Identity {
        game_id: String,
        rom_sha256: String,
        start_sha256: String,
        engine: String,
        abi: u32,
        clock: i64,
        binary: String,
        model: u8,
    }
    let (title, start, inputs, markers, id) = match crate::detect_proof_kind(&bytes)? {
        crate::ProofKind::Find => {
            if path.file_name().and_then(|n| n.to_str()) != Some("proof.json") {
                return Err("Expected proof.json for a find recording".into());
            }
            let (p, start) = evidence::load_proof(&dir)?;
            let markers = pokebrute::replay::markers_for_proof(&p);
            let inputs = p.schedule()?;
            (
                p.method,
                start,
                inputs,
                markers,
                Identity {
                    game_id: p.game_id,
                    rom_sha256: p.rom_sha256,
                    start_sha256: p.start_sha256,
                    engine: p.engine,
                    abi: p.bridge_abi,
                    clock: p.clock_epoch_ms,
                    binary: p.bridge_sha256,
                    model: p.model,
                },
            )
        }
        crate::ProofKind::Run => {
            let p = pokebrute::run_proof::RunProof::read(&bytes)?;
            let start =
                crate::read_run_proof_start_save(&dir, Game::identify(&rom)?, &p.start_sha256)?;
            let inputs = p.schedule()?;
            let markers = run_markers(
                p.milestones.iter().map(|m| (m.name.as_str(), m.frame)),
                p.frames,
            );
            (
                "Run playback".into(),
                start,
                inputs,
                markers,
                Identity {
                    game_id: p.game_id,
                    rom_sha256: p.rom_sha256,
                    start_sha256: p.start_sha256,
                    engine: p.engine,
                    abi: p.bridge_abi,
                    clock: p.clock_epoch_ms,
                    binary: p.bridge_sha256,
                    model: p.model,
                },
            )
        }
    };
    let checks = [
        Check::new("ROM", &id.rom_sha256, game::sha256(&rom)),
        Check::new("starting save", &id.start_sha256, game::sha256(&start)),
    ];
    if let Some(failed) = checks.iter().find(|check| !check.ok) {
        return Err(format!("Proof {} check failed", failed.name).into());
    }
    let game = Game::identify(&rom)?;
    if id.game_id != game.id() {
        return Err(format!(
            "Proof game '{}' does not match ROM '{}'",
            id.game_id,
            game.id()
        )
        .into());
    }

    let bridge = Bridge::read(backend)?;
    let engine_checks = [
        Check::new("engine", &id.engine, &bridge.engine),
        Check::new("bridge ABI", id.abi, bridge.abi),
        Check::new("clock", id.clock, proof::CLOCK_EPOCH_MS),
    ];
    if let Some(failed) = engine_checks.iter().find(|check| !check.ok) {
        return Err(format!(
            "Cannot replay with this engine ({} mismatch: expected {}, got {})",
            failed.name, failed.expected, failed.got
        )
        .into());
    }
    let bridge_note = (id.binary != bridge.sha256)
        .then(|| "Bridge binary differs from the proof build; playback may diverge.".to_owned());

    Ok(LoadedReplay {
        model: id.model,
        title,
        game,
        rom,
        start,
        inputs,
        markers,
        bridge_note,
    })
}

// Each marker caches a native state. Keep the strip usable on long runs
// and never render arbitrary strings supplied by a recording.
fn run_markers<'a>(points: impl Iterator<Item = (&'a str, u64)>, end: u64) -> Vec<Marker> {
    let mut marks = vec![Marker {
        label: "Start".into(),
        frame: 0,
    }];
    for (name, frame) in points {
        if frame <= marks.last().unwrap().frame {
            continue;
        }
        if marks.len() == 5 && frame < end {
            continue;
        }
        let label = match name {
            "C22" | "C23" | "C24" | "C25" => name.to_owned(),
            _ => format!("#{}", marks.len()),
        };
        marks.push(Marker { label, frame });
    }
    if marks.last().unwrap().frame < end {
        marks.push(Marker {
            label: "End".into(),
            frame: end,
        });
    }
    marks
}

#[test]
fn run_markers_bound_native_states_and_keep_the_end() {
    let marks = run_markers(
        [
            ("start", 0),
            ("C22", 1),
            ("C22", 1),
            ("bad\ntext", 2),
            ("a", 3),
            ("b", 4),
            ("c", 5),
            ("C25", 6),
        ]
        .into_iter(),
        6,
    );
    assert_eq!(marks.len(), 6);
    assert_eq!(marks[2].label, "#2");
    assert_eq!(marks[5].label, "C25");
    assert_eq!(run_markers(std::iter::empty(), 9)[1].frame, 9);
}

struct Shared {
    paused: bool,
    speed: ReplaySpeed,
    closed: bool,
    jump_to: Option<u64>,
    taken_over: bool,
    displayed_frame: u64,
    parent_pixels: Option<Vec<u8>>,
    parked: bool,
    takeover_requested: bool,
    hand_back_requested: bool,
    parent_paused: bool,
    manual_keys: u8,
    pending_presses: u8,
    manual_logged_frames: u64,
    pixels: Option<Vec<u8>>,
    frame: u64,
    total_frames: u64,
    finished: bool,
    note: String,
    error: Option<String>,
    flash_limiter: FlashLimiter,
    reduced_motion: bool,
    clean_capture: bool,
    render_clock: Instant,
}

fn handle_replay_toggle_pause(state: &mut Shared) {
    if state.taken_over || (state.finished && state.paused) {
        return;
    }
    state.paused = !state.paused;
}

fn handle_replay_cycle_speed(state: &mut Shared) {
    if state.taken_over {
        return;
    }
    state.speed = state.speed.cycle();
}

fn handle_replay_jump_marker(state: &mut Shared, frame: i32) {
    if state.taken_over || frame < 0 {
        return;
    }
    state.jump_to = Some(frame as u64);
    state.finished = false;
}

fn handle_replay_takeover(state: &mut Shared) {
    if !state.taken_over
        && !state.hand_back_requested
        && state.error.is_none()
        && state.parent_pixels.is_some()
    {
        state.parent_paused = state.paused;
        state.pixels = None;
        state.taken_over = true;
        state.takeover_requested = true;
        state.hand_back_requested = false;
        state.jump_to = None;
        release_manual_keys(state);
        state.paused = true;
    }
}

fn handle_replay_hand_back(state: &mut Shared) {
    if state.taken_over {
        state.taken_over = false;
        state.hand_back_requested = true;
        state.takeover_requested = false;
        state.jump_to = None;
        release_manual_keys(state);
    }
}

fn release_manual_keys(state: &mut Shared) {
    state.manual_keys = 0;
    state.pending_presses = 0;
}

fn handle_replay_game_key(state: &mut Shared, keys: i32, down: bool) {
    // Per #156: game keys do nothing before T takes over.
    if !state.taken_over || state.error.is_some() {
        return;
    }
    if down {
        state.pending_presses |= keys as u8 & !state.manual_keys;
        state.manual_keys |= keys as u8;
    } else {
        state.manual_keys &= !(keys as u8);
    }
}

// A key can go down and up between successive native frames. Consume
// that edge once, and only when a manual frame is about to run.
fn sample_manual_keys(state: &mut Shared) -> u8 {
    state.manual_keys | std::mem::take(&mut state.pending_presses)
}

const MANUAL_NOTE: &str =
    "Manual play lasts until this window closes. Autopilot is unavailable here.";
const FRAME_STEP: Duration = Duration::from_micros(16_667);

/// Optional parent session and checkpoint backing persistent replay takeover
/// via `pokebrute::session::branch` (#156).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayOrigin {
    pub session_dir: PathBuf,
    pub checkpoint_id: String,
}

/// Default sibling directory outside `session_dir` for persisted replay
/// takeover branches so the parent session directory tree is never mutated.
pub fn default_branches_root(session_dir: &Path) -> Result<PathBuf> {
    let parent = session_dir
        .parent()
        .ok_or("Session directory has no parent folder for takeover branches")?;
    Ok(parent.join("takeover-branches"))
}

/// Persist an isolated takeover branch on disk from `origin` without mutating
/// the parent session directory tree or proof directory. Refuses any
/// `branches_root` located inside (or equal to) `origin.session_dir`.
pub fn persist_takeover_branch(
    origin: &ReplayOrigin,
    branches_root: &Path,
) -> Result<(PathBuf, String)> {
    let session_canon = std::fs::canonicalize(&origin.session_dir)?;
    if branches_root.starts_with(&origin.session_dir) || branches_root.starts_with(&session_canon) {
        return Err("Takeover branches directory must live outside the parent session".into());
    }
    std::fs::create_dir_all(branches_root)?;
    let root_canon = std::fs::canonicalize(branches_root)?;
    if root_canon.starts_with(&session_canon) {
        return Err("Takeover branches directory must live outside the parent session".into());
    }
    pokebrute::session::branch(&origin.session_dir, &origin.checkpoint_id, &root_canon)
}

// Keep an audience window on the UI thread and allocate it only on demand.
// It cannot issue game commands. The only callback dismisses the window.
fn open_audience(
    app: &ReplayApp,
    slot: &OnceCell<AudienceWindow>,
) -> std::result::Result<(), slint::PlatformError> {
    if slot.get().is_none() {
        let viewer = AudienceWindow::new()?;
        let weak = app.as_weak();
        viewer.window().on_close_requested(move || {
            if let Some(app) = weak.upgrade() {
                app.set_audience_open(false);
            }
            CloseRequestResponse::HideWindow
        });
        let weak = app.as_weak();
        viewer.on_dismiss(move || {
            if let Some(app) = weak.upgrade()
                && app.get_audience_open()
            {
                app.invoke_toggle_audience();
            }
        });
        slot.get_or_init(|| viewer);
    }
    let viewer = slot.get().expect("audience window initialized");
    viewer.set_picture(app.get_game_image());
    viewer.set_manual(app.get_taken_over());
    viewer.set_failed(!app.get_error_text().is_empty());
    viewer.show()?;
    app.set_audience_open(true);
    Ok(())
}

/// Open the replay window for a proof directory and ROM.
pub fn run(proof_dir: &Path, rom_path: &Path, backend: &Path) -> Result<()> {
    run_with_origin(proof_dir, rom_path, backend, None)
}

/// Open the replay window with an optional parent session checkpoint so
/// pressing `T` persists an isolated branch via `session::branch`.
pub fn run_with_origin(
    proof_dir: &Path,
    rom_path: &Path,
    backend: &Path,
    origin: Option<ReplayOrigin>,
) -> Result<()> {
    let loaded = validate_replay_inputs(proof_dir, rom_path, backend)?;
    let app = ReplayApp::new()?;
    let prefs = super::preferences::load();
    let colors = super::start::saved_theme(&prefs, app.get_dark()).palette();
    let look = app.global::<ReplayLook>();
    look.set_style(prefs.style);
    look.set_text(colors.text);
    look.set_face(colors.surface_header);
    look.set_border(colors.line_dim);
    look.set_accent(colors.accent);
    app.set_ink(colors.text);
    app.set_secondary(colors.text_body);
    app.set_accent(colors.accent);
    app.set_canvas(colors.background);
    let audience = Rc::new(OnceCell::<AudienceWindow>::new());
    {
        let audience = Rc::clone(&audience);
        let weak = app.as_weak();
        app.on_toggle_audience(move || {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let result = if let Some(viewer) = audience.get().filter(|_| app.get_audience_open()) {
                viewer.hide().map(|()| app.set_audience_open(false))
            } else {
                open_audience(&app, &audience)
            };
            app.set_audience_failed(result.is_err());
            if let Err(error) = result {
                eprintln!("Audience window unavailable: {error}");
            }
        });
    }
    let (screen_w, screen_h) = loaded.game.platform().screen();
    app.set_game_title(format!("{}  -  {}", loaded.game.name(), loaded.title).into());
    app.set_screen_width(screen_w as i32);
    app.set_screen_height(screen_h as i32);
    app.set_status_caption(status_caption(ReplaySpeed::X1, 0, loaded.inputs.frames(), None).into());
    app.set_markers(ModelRc::new(VecModel::from(
        loaded
            .markers
            .iter()
            .filter_map(|marker| {
                i32::try_from(marker.frame).ok().map(|frame| MarkerItem {
                    label: marker.label.clone().into(),
                    frame,
                })
            })
            .collect::<Vec<_>>(),
    )));

    let (_output, sink) = match audio::Output::start() {
        Ok((output, sink)) => {
            let rate = output.rate;
            (Some(output), Some((rate, sink)))
        }
        Err(error) => {
            eprintln!("Audio unavailable for replay: {error}");
            (None, None)
        }
    };

    let initial_note = loaded.bridge_note.clone().unwrap_or_else(|| {
        "Space pauses. S changes speed. Manual play stays in this window only.".into()
    });
    let shared = Arc::new(Mutex::new(Shared {
        paused: false,
        speed: ReplaySpeed::X1,
        closed: false,
        jump_to: None,
        taken_over: false,
        displayed_frame: 0,
        parent_pixels: None,
        parked: false,
        takeover_requested: false,
        hand_back_requested: false,
        parent_paused: false,
        manual_keys: 0,
        pending_presses: 0,
        manual_logged_frames: 0,
        pixels: None,
        frame: 0,
        total_frames: loaded.inputs.frames(),
        finished: false,
        note: initial_note,
        error: None,
        flash_limiter: FlashLimiter::new(),
        reduced_motion: false,
        clean_capture: false,
        render_clock: Instant::now(),
    }));

    {
        let shared = Arc::clone(&shared);
        app.on_toggle_pause(move || {
            handle_replay_toggle_pause(&mut shared.lock().unwrap());
        });
    }
    {
        let shared = Arc::clone(&shared);
        app.on_cycle_speed(move || {
            handle_replay_cycle_speed(&mut shared.lock().unwrap());
        });
    }
    {
        let shared = Arc::clone(&shared);
        app.on_jump_marker(move |frame| {
            handle_replay_jump_marker(&mut shared.lock().unwrap(), frame);
        });
    }
    {
        let shared = Arc::clone(&shared);
        app.on_takeover_key(move || {
            handle_replay_takeover(&mut shared.lock().unwrap());
        });
    }
    {
        let shared = Arc::clone(&shared);
        app.on_hand_back(move || {
            handle_replay_hand_back(&mut shared.lock().unwrap());
        });
    }
    {
        let shared = Arc::clone(&shared);
        app.on_release_keys(move || release_manual_keys(&mut shared.lock().unwrap()));
    }
    {
        let shared = Arc::clone(&shared);
        app.on_game_key(move |keys, down| {
            handle_replay_game_key(&mut shared.lock().unwrap(), keys, down);
        });
    }
    {
        let shared = Arc::clone(&shared);
        app.on_toggle_flash_limiter(move || {
            let mut state = shared.lock().unwrap();
            let next = !state.flash_limiter.enabled();
            state.flash_limiter.set_enabled(next);
        });
    }
    {
        let shared = Arc::clone(&shared);
        app.on_toggle_reduced_motion(move || {
            let mut state = shared.lock().unwrap();
            let reduced = !state.reduced_motion;
            state.reduced_motion = reduced;
            state.flash_limiter.set_reduced_motion(reduced);
        });
    }
    {
        let weak = app.as_weak();
        let shared = Arc::clone(&shared);
        app.on_toggle_clean_capture(move || {
            let clean = {
                let mut state = shared.lock().unwrap();
                state.clean_capture = !state.clean_capture;
                state.clean_capture
            };
            if let Some(app) = weak.upgrade() {
                app.set_clean_capture(clean);
                let (w, h) = if clean {
                    (1920u32, 1080u32)
                } else {
                    (960u32, 680u32)
                };
                app.window()
                    .set_size(slint::LogicalSize::new(w as f32, h as f32));
            }
        });
    }
    {
        let shared = Arc::clone(&shared);
        let audience = Rc::clone(&audience);
        app.window().on_close_requested(move || {
            shared.lock().unwrap().closed = true;
            if let Some(viewer) = audience.get() {
                let _ = viewer.hide();
            }
            CloseRequestResponse::HideWindow
        });
    }

    let worker = {
        let shared = Arc::clone(&shared);
        let backend = backend.to_owned();
        thread::spawn(move || {
            if let Err(error) = worker_loop(&shared, loaded, &backend, sink, origin) {
                let mut state = shared.lock().unwrap();
                state.error = Some(error.to_string());
                state.paused = true;
            }
        })
    };

    let timer = Timer::default();
    {
        let weak = app.as_weak();
        let shared = Arc::clone(&shared);
        timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let mut state = shared.lock().unwrap();
            let mut pixels = state.pixels.take();
            if !state.taken_over && !state.hand_back_requested && pixels.is_some() {
                state.displayed_frame = state.frame;
                state.parent_pixels.clone_from(&pixels);
            }
            let parked = state.parked;
            let ts_ms = state.render_clock.elapsed().as_millis() as u64;
            if let Some(frame_buf) = pixels.as_mut() {
                state
                    .flash_limiter
                    .process(frame_buf, screen_w as u32, screen_h as u32, ts_ms);
            }
            let paused = state.paused;
            let speed = state.speed;
            let frame = state.frame;
            let total = state.total_frames;
            let finished = state.finished;
            let taken_over = state.taken_over;
            let manual_frames = state.manual_logged_frames;
            let flash_on = state.flash_limiter.enabled();
            let reduced = state.reduced_motion;
            let clean = state.clean_capture;
            let note = state.note.clone();
            let error = state.error.clone();
            drop(state);

            let viewer = audience.get().filter(|_| app.get_audience_open());
            if let Some(viewer) = viewer {
                viewer.set_manual(taken_over);
                viewer.set_failed(error.is_some());
            }
            if let Some(pixels) = pixels {
                let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                    &pixels,
                    screen_w as u32,
                    screen_h as u32,
                );
                let picture = Image::from_rgba8_premultiplied(buffer);
                if let Some(viewer) = viewer {
                    viewer.set_picture(picture.clone());
                }
                app.set_game_image(picture);
            }
            app.set_paused(paused);
            app.set_finished(finished);
            app.set_taken_over(taken_over);
            app.set_parked(parked);
            app.set_flash_limiter_enabled(flash_on);
            app.set_reduced_motion(reduced);
            app.set_clean_capture(clean);
            app.set_speed_text(speed.label().into());
            let caption = if taken_over {
                format!(
                    "YOU  |  Isolated branch at frame {frame} ({manual_frames} manual frames logged)"
                )
            } else {
                status_caption(speed, frame, total, None)
            };
            app.set_status_caption(caption.into());
            app.set_progress(frame as f32 / total.max(1) as f32);
            app.set_note_text(note.into());
            if let Some(error) = error {
                app.set_error_text(error.into());
            }
        });
    }

    app.invoke_focus_player();
    let result = app.run();
    shared.lock().unwrap().closed = true;
    worker.join().map_err(|_| "Replay worker panicked")?;
    result?;
    Ok(())
}

fn worker_loop(
    shared: &Arc<Mutex<Shared>>,
    loaded: LoadedReplay,
    backend: &Path,
    sink: Option<(u32, audio::Sink)>,
    origin: Option<ReplayOrigin>,
) -> Result<()> {
    let mut runtime = Runtime::open(
        backend,
        loaded.game.platform(),
        &loaded.rom,
        &loaded.start,
        false,
    )?;
    if proof::Machine::model(&mut runtime)? != loaded.model {
        return Err("Replay console model mismatch".into());
    }
    let mut session = ReplaySession::new(runtime, &loaded.inputs, loaded.markers)?;
    let mut active_takeover: Option<TakeoverSession<Runtime>> = None;
    let mut parked_branch = None;
    let mut audio_on = false;
    let mut next_tick = Instant::now();

    loop {
        let (
            closed,
            paused,
            speed,
            jump_to,
            takeover_req,
            hand_back_req,
            manual_keys,
            displayed_frame,
        ) = {
            let mut state = shared.lock().unwrap();
            (
                state.closed,
                state.paused,
                state.speed,
                state.jump_to.take(),
                std::mem::take(&mut state.takeover_requested),
                state.hand_back_requested,
                if active_takeover.is_some() && state.taken_over {
                    sample_manual_keys(&mut state)
                } else {
                    0
                },
                state.displayed_frame,
            )
        };
        if closed {
            break;
        }

        if takeover_req && active_takeover.is_none() {
            if audio_on {
                session.machine_mut().configure_audio(0)?;
                audio_on = false;
            }
            if let Some((_, audio_sink)) = &sink {
                audio_sink.clear();
            }
            // The worker can be ahead of the most recent UI presentation.
            // Freeze the parent at the frame the player actually selected.
            let target_frame = displayed_frame;
            if session.frame() != target_frame {
                session.jump_to(target_frame)?;
            }
            if let Some(branch) = parked_branch.take() {
                active_takeover = Some(branch);
                let mut state = shared.lock().unwrap();
                state.parked = false;
                state.note = MANUAL_NOTE.into();
                next_tick = Instant::now() + FRAME_STEP;
                continue;
            }
            let branch_runtime = Runtime::open(
                backend,
                loaded.game.platform(),
                &loaded.rom,
                &loaded.start,
                false,
            )?;
            let branch = TakeoverSession::from_snapshot(
                target_frame,
                &loaded.inputs,
                origin.as_ref().map(|o| o.session_dir.clone()),
                &pokebrute::replay::ReplayMachine::save_state(session.machine_mut())?,
                &proof::Machine::sram(session.machine_mut())?,
                branch_runtime,
            )?;
            active_takeover = Some(branch);
            let persisted_note = if let Some(orig) = origin.as_ref() {
                let result = default_branches_root(&orig.session_dir)
                    .and_then(|root| persist_takeover_branch(orig, &root));
                match result {
                    Ok((branch_dir, _)) => {
                        format!("Source checkpoint copied to {}.", branch_dir.display())
                    }
                    Err(error) => {
                        format!("Isolated branch active in memory (disk branch skipped: {error}).")
                    }
                }
            } else {
                format!("Started at frame {target_frame}.")
            };
            let mut state = shared.lock().unwrap();
            state.manual_logged_frames = 0;
            state.frame = target_frame;
            state.note = format!("{MANUAL_NOTE} {persisted_note}");
            state.pixels = None;
            next_tick = Instant::now() + FRAME_STEP;
            continue;
        }

        if hand_back_req {
            if let Some(branch) = active_takeover.take() {
                let parent = session.frame();

                parked_branch = Some(branch);
                let mut state = shared.lock().unwrap();
                state.parked = true;
                state.frame = parent;
                state.pixels = state.parent_pixels.take();
                state.hand_back_requested = false;
                state.finished = session.finished();
                state.note = "Original replay. Manual play is paused in memory until this window closes. Press T to resume it.".into();
                state.paused = state.parent_paused;
            } else {
                // The user returned before the worker began the fork.
                let mut state = shared.lock().unwrap();
                state.hand_back_requested = false;
                state.paused = state.parent_paused;
            }
            next_tick = Instant::now() + FRAME_STEP;
            continue;
        }

        if let Some(branch) = active_takeover.as_mut() {
            let pixels = branch.play_manual(manual_keys, 1, true)?;
            {
                let mut state = shared.lock().unwrap();
                state.frame = branch.frame();
                state.manual_logged_frames = branch.manual_inputs().frames();
                if pixels.is_some() {
                    state.pixels = pixels;
                }
            }
            let now = Instant::now();
            if next_tick > now {
                thread::sleep(next_tick - now);
                next_tick += FRAME_STEP;
            } else {
                next_tick = now + FRAME_STEP;
            }
            continue;
        }

        if let Some(target) = jump_to {
            if let Some((_, audio_sink)) = &sink {
                audio_sink.clear();
            }
            if audio_on {
                session.machine_mut().configure_audio(0)?;
                audio_on = false;
            }
            let pixels = session.jump_to(target)?;
            let mut state = shared.lock().unwrap();
            if state.taken_over {
                continue;
            }
            state.frame = session.frame();
            state.finished = session.finished();
            state.pixels = pixels.or_else(|| {
                let (w, h) = loaded.game.platform().screen();
                Some(vec![0; w * h * 4])
            });
            next_tick = Instant::now() + FRAME_STEP;
            continue;
        }

        let want_audio = sink.is_some() && !paused && speed.audio_enabled() && !session.finished();
        if want_audio != audio_on {
            if want_audio {
                if let Some((rate, audio_sink)) = &sink {
                    audio_sink.clear();
                    session.machine_mut().configure_audio(*rate)?;
                }
            } else {
                session.machine_mut().configure_audio(0)?;
                if let Some((_, audio_sink)) = &sink {
                    audio_sink.clear();
                }
            }
            audio_on = want_audio;
        }

        if paused || session.finished() {
            thread::sleep(Duration::from_millis(15));
            next_tick = Instant::now() + FRAME_STEP;
            continue;
        }

        let outcome = session.step(speed.factor() as usize, true, audio_on)?;
        if audio_on
            && !outcome.audio.is_empty()
            && let Some((_, audio_sink)) = &sink
        {
            audio_sink.push(&outcome.audio);
        }
        {
            let mut state = shared.lock().unwrap();
            if state.taken_over {
                continue;
            }
            state.frame = outcome.frame;
            state.finished = outcome.finished;
            if outcome.pixels.is_some() {
                state.pixels = outcome.pixels;
            }
        }

        let now = Instant::now();
        if next_tick > now {
            thread::sleep(next_tick - now);
            next_tick += FRAME_STEP;
        } else {
            next_tick = now + FRAME_STEP;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pokebrute::takeover::owner_badge;
    use std::fs;

    #[test]
    fn capture_redacts_diagnostics_and_ignores_repeated_takeover() {
        check_capture(None);
    }

    #[test]
    #[ignore = "Writes the synthetic replay operator view for visual inspection"]
    fn render_replay_offscreen() {
        let out = PathBuf::from(std::env::var_os("POKEBRUTE_REPLAY_PREVIEW").unwrap());
        check_capture(Some(&out));
    }

    fn check_capture(preview: Option<&Path>) {
        use slint::platform::{
            Platform, WindowAdapter, WindowEvent,
            software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType},
        };
        use std::cell::Cell;

        struct Offscreen(Rc<MinimalSoftwareWindow>);
        impl Platform for Offscreen {
            fn create_window_adapter(
                &self,
            ) -> std::result::Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(self.0.clone())
            }
        }
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Offscreen(window.clone()))).unwrap();
        let app = ReplayApp::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(960, 680));
        app.show().unwrap();
        app.invoke_focus_player();
        let render = || {
            let size = app.window().size();
            let width = size.width as usize;
            let mut pixels = vec![PremultipliedRgbaColor::default(); width * size.height as usize];
            window.request_redraw();
            assert!(window.draw_if_needed(|renderer| {
                renderer.render(&mut pixels, width);
            }));
            pixels
                .into_iter()
                .map(|px| [px.red, px.green, px.blue])
                .collect::<Vec<_>>()
        };
        if let Some(path) = preview {
            app.set_game_title("Crystal".into());
            app.set_status_caption("REPLAY  |  Game time 01:00 / 04:00".into());
            app.set_progress(0.25);
            let blank = [35u8, 52, 74, 255].repeat(160 * 144);
            let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&blank, 160, 144);
            app.set_game_image(Image::from_rgba8_premultiplied(buffer));
            let size = app.window().size();
            let mut ppm = format!("P6\n{} {}\n255\n", size.width, size.height).into_bytes();
            ppm.extend(render().into_iter().flatten());
            fs::write(path, ppm).unwrap();
        }
        let requests = Rc::new(Cell::new(0));
        let counter = requests.clone();
        app.on_takeover_key(move || counter.set(counter.get() + 1));
        let send_t = || {
            app.window()
                .dispatch_event(WindowEvent::KeyPressed { text: "t".into() })
        };
        app.window()
            .dispatch_event(WindowEvent::KeyPressRepeated { text: "t".into() });
        assert_eq!(requests.get(), 0);
        send_t();
        assert_eq!(requests.get(), 1);
        app.window()
            .dispatch_event(WindowEvent::KeyReleased { text: "t".into() });
        app.set_error_text("Private diagnostic".into());
        send_t();
        assert_eq!(requests.get(), 1);

        app.set_clean_capture(true);
        let before = render();
        app.set_game_title("Private game title".into());
        app.set_note_text("Private session".into());
        app.set_error_text("Different error with a private path".into());
        assert!(before == render());
        app.set_clean_capture(false);
        assert!(before != render());
        app.hide().unwrap();
    }

    #[test]
    fn replay_ignores_game_keys_until_t_and_switches_owner_immediately() {
        let mut shared = Shared {
            paused: false,
            speed: ReplaySpeed::X1,
            closed: false,
            jump_to: None,
            taken_over: false,
            displayed_frame: 0,
            parent_pixels: None,
            parked: false,
            takeover_requested: false,
            hand_back_requested: false,
            parent_paused: false,
            manual_keys: 0,
            pending_presses: 0,
            manual_logged_frames: 0,
            pixels: None,
            frame: 42,
            total_frames: 100,
            finished: false,
            note: String::new(),
            error: None,
            flash_limiter: FlashLimiter::new(),
            reduced_motion: false,
            clean_capture: false,
            render_clock: Instant::now(),
        };
        handle_replay_takeover(&mut shared);
        assert!(!shared.taken_over);
        shared.parent_pixels = Some(vec![0; 4]);
        shared.displayed_frame = 41;
        // Before T: every game key is ignored.
        for key in [1, 2, 4, 8, 16, 32, 64, 128] {
            handle_replay_game_key(&mut shared, key, true);
        }
        assert!(!shared.taken_over);
        assert_eq!(shared.manual_keys, 0);
        assert_eq!(owner_badge(shared.taken_over), "REPLAY");

        // Seed a pending jump before takeover and verify T clears it.
        handle_replay_jump_marker(&mut shared, 77);
        assert_eq!(shared.jump_to, Some(77));

        // Pressing T switches owner badge to YOU immediately and clears stale jump.
        let started = Instant::now();
        handle_replay_takeover(&mut shared);
        assert!(shared.taken_over);
        assert!(shared.takeover_requested);
        assert_eq!(shared.jump_to, None);
        assert_eq!(owner_badge(shared.taken_over), "YOU");
        assert!(started.elapsed().as_millis() < 100);

        // During takeover, replay controls (jump, speed, pause) are ignored.
        let paused_before = shared.paused;
        let speed_before = shared.speed;
        handle_replay_jump_marker(&mut shared, 12);
        handle_replay_cycle_speed(&mut shared);
        handle_replay_toggle_pause(&mut shared);
        assert_eq!(shared.jump_to, None);
        assert_eq!(shared.speed, speed_before);
        assert_eq!(shared.paused, paused_before);

        // After T: game keys flow to the isolated branch.
        handle_replay_game_key(&mut shared, 1, true);
        assert_eq!(shared.manual_keys, 1);
        handle_replay_game_key(&mut shared, 1, false);
        assert_eq!(shared.manual_keys, 0);

        assert_eq!(sample_manual_keys(&mut shared), 1);
        assert_eq!(sample_manual_keys(&mut shared), 0);
        // Losing focus to the audience or another application must also
        // clear taps that have not reached the worker yet.
        handle_replay_game_key(&mut shared, 16, true);
        handle_replay_game_key(&mut shared, 1, true);
        handle_replay_game_key(&mut shared, 1, false);
        release_manual_keys(&mut shared);
        assert_eq!(sample_manual_keys(&mut shared), 0);

        // Handing back restores REPLAY badge, keeps jump cleared, and re-enables controls.
        handle_replay_game_key(&mut shared, 1, true);
        handle_replay_hand_back(&mut shared);
        assert_eq!(shared.manual_keys, 0);
        assert_eq!(sample_manual_keys(&mut shared), 0);
        handle_replay_takeover(&mut shared);
        assert!(!shared.taken_over);
        assert!(shared.hand_back_requested);
        assert_eq!(shared.jump_to, None);
        assert_eq!(owner_badge(shared.taken_over), "REPLAY");
        handle_replay_jump_marker(&mut shared, 25);
        assert_eq!(shared.jump_to, Some(25));
        handle_replay_cycle_speed(&mut shared);
        assert_ne!(shared.speed, speed_before);
    }

    #[test]
    fn persist_takeover_branch_creates_isolated_session_without_touching_parent() {
        let scratch = std::env::temp_dir().join(format!(
            "pokebrute-replay-branch-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&scratch).unwrap();

        // Build a minimal valid synthetic Yellow ROM matching Game::identify?
        // Actually use session::checkpoint::create directly only if ROM is present;
        // verify non-existent origin fails cleanly without touching directories.
        let missing = ReplayOrigin {
            session_dir: scratch.join("missing-session"),
            checkpoint_id: "ckpt-missing".into(),
        };
        let branches_root = scratch.join("branches");
        assert!(persist_takeover_branch(&missing, &branches_root).is_err());

        // When POKEBRUTE_CRYSTAL_ROM is set in local dev, verify real session::branch
        // keeps every parent session file byte-identical.
        if let Some(rom_path) = std::env::var_os("POKEBRUTE_CRYSTAL_ROM") {
            let parent_dir =
                pokebrute::session::prepare(Path::new(&rom_path), None, &scratch).unwrap();
            let manifest: serde_json::Value =
                serde_json::from_slice(&fs::read(parent_dir.join("session.json")).unwrap())
                    .unwrap();
            let session_id = manifest["session_id"].as_str().unwrap();
            let rom_sha256 = manifest["rom_sha256"].as_str().unwrap();
            let mut state_bytes = vec![0u8; game::Game::Crystal.platform().state_bytes()];
            state_bytes[0..4]
                .copy_from_slice(&game::Game::Crystal.platform().state_magic().to_le_bytes());
            let save_bytes = vec![0u8; game::Game::Crystal.save_bytes()];
            let checkpoint_id = pokebrute::session::checkpoint::create(
                &parent_dir.join("checkpoints"),
                pokebrute::session::checkpoint::Capture {
                    session_id,
                    rom_sha256,
                    engine: "synthetic-test",
                    frame: 120,
                    label: "replay-takeover",
                    save_revision: 0,
                    state: &state_bytes,
                    save: &save_bytes,
                    origin: None,
                },
            )
            .unwrap();
            let before_manifest = fs::read(parent_dir.join("session.json")).unwrap();
            let before_state = fs::read(
                parent_dir
                    .join("checkpoints")
                    .join(&checkpoint_id)
                    .join("state.bin"),
            )
            .unwrap();
            let mut before_entries: Vec<String> = fs::read_dir(&parent_dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            before_entries.sort();

            // Writing inside the parent session directory must be refused.
            let inside = parent_dir.join("takeover-branches");
            assert!(
                persist_takeover_branch(
                    &ReplayOrigin {
                        session_dir: parent_dir.clone(),
                        checkpoint_id: checkpoint_id.clone(),
                    },
                    &inside,
                )
                .is_err()
            );
            assert!(!inside.exists());

            // Writing to the default sibling folder succeeds and leaves the
            // parent session directory entries and contents completely unchanged.
            let sibling_root = default_branches_root(&parent_dir).unwrap();
            let (branch_dir, _) = persist_takeover_branch(
                &ReplayOrigin {
                    session_dir: parent_dir.clone(),
                    checkpoint_id: checkpoint_id.clone(),
                },
                &sibling_root,
            )
            .unwrap();
            assert!(branch_dir.join("session.json").is_file());
            assert_ne!(branch_dir, parent_dir);
            assert!(!branch_dir.starts_with(&parent_dir));
            let mut after_entries: Vec<String> = fs::read_dir(&parent_dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            after_entries.sort();
            assert_eq!(after_entries, before_entries);
            assert_eq!(
                fs::read(parent_dir.join("session.json")).unwrap(),
                before_manifest
            );
            assert_eq!(
                fs::read(
                    parent_dir
                        .join("checkpoints")
                        .join(&checkpoint_id)
                        .join("state.bin"),
                )
                .unwrap(),
                before_state
            );
        }
        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn validate_replay_inputs_rejects_mismatched_rom_or_start_save() {
        let scratch = std::env::temp_dir().join(format!(
            "pokebrute-replay-validate-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&scratch).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(scratch.clone());

        let rom_path = scratch.join("rom.gb");
        let rom = b"synthetic-crystal-rom";
        fs::write(&rom_path, rom).unwrap();
        let start = game::blank_save();
        let proof = proof::Proof {
            schema_version: proof::SCHEMA_VERSION,
            game_id: Game::Crystal.id().into(),
            rom_sha256: game::sha256(rom),
            engine: "test-engine".into(),
            bridge_abi: 6,
            bridge_sha256: "abc".into(),
            model: 0x80,
            clock_epoch_ms: proof::CLOCK_EPOCH_MS,
            start_sha256: game::sha256(&start),
            method: "starter".into(),
            inputs: "0:10".into(),
            frames: 10,
            found: proof::Found {
                frame: 10,
                place: proof::Place::Party,
                species_index: 155,
                dvs: Some(game::Dvs::from_packed([0xaa, 0xaa])),
                starter: None,
                memory_sha256: "deadbeef".into(),
            },
            saved: None,
            shows: proof::SHOWS.into(),
            does_not_show: proof::DOES_NOT_SHOW.into(),
        };
        let proof_dir = evidence::save_proof(&scratch, &proof, &start).unwrap();

        let wrong_rom = scratch.join("wrong.gb");
        fs::write(&wrong_rom, b"not-the-rom").unwrap();
        let err = validate_replay_inputs(&proof_dir, &wrong_rom, Path::new("missing"))
            .err()
            .unwrap();
        assert!(err.to_string().contains("ROM"), "{err}");

        let mut bad_start = start;
        bad_start[0] ^= 1;
        fs::write(proof_dir.join(evidence::START), bad_start).unwrap();
        let err = validate_replay_inputs(&proof_dir, &rom_path, Path::new("missing"))
            .err()
            .unwrap();
        assert!(err.to_string().contains("starting save"), "{err}");
    }

    struct MockReplayMachine {
        frame: u64,
        mem: Vec<u8>,
        sram: Vec<u8>,
        last_keys: u8,
    }

    impl MockReplayMachine {
        fn new() -> Self {
            Self {
                frame: 0,
                mem: vec![0x10; 16],
                sram: vec![0x20; 16],
                last_keys: 0,
            }
        }
    }

    impl pokebrute::replay::ReplayMachine for MockReplayMachine {
        fn run_frames(&mut self, keys: &[u8], video: bool) -> Result<Option<Vec<u8>>> {
            for &k in keys {
                self.frame += 1;
                self.last_keys = k;
                self.mem[0] = self.mem[0].wrapping_add(1).wrapping_add(k & 0x0f);
                self.sram[0] = self.sram[0].wrapping_add(k & 0x07);
            }
            Ok(video.then(|| vec![self.mem[0]; 160 * 144 * 4]))
        }

        fn configure_audio(&mut self, _rate: u32) -> Result<()> {
            Ok(())
        }

        fn read_audio(&mut self, _max_frames: usize) -> Vec<i16> {
            Vec::new()
        }

        fn read_memory(&mut self) -> Result<Vec<u8>> {
            Ok(self.mem.clone())
        }

        fn read_sram(&mut self) -> Result<Vec<u8>> {
            Ok(self.sram.clone())
        }

        fn save_state(&mut self) -> Result<Vec<u8>> {
            let mut out = self.frame.to_le_bytes().to_vec();
            out.extend_from_slice(&self.mem);
            Ok(out)
        }

        fn load_state(&mut self, state: &[u8], save: &[u8]) -> Result<()> {
            let frame_bytes: [u8; 8] = state[..8].try_into().unwrap();
            self.frame = u64::from_le_bytes(frame_bytes);
            self.mem = state[8..].to_vec();
            self.sram = save.to_vec();
            Ok(())
        }

        fn model(&mut self) -> Result<u8> {
            Ok(0x80)
        }
    }

    #[test]
    fn takeover_origin_branch_and_hand_back_round_trip_keeps_parent_unmodified() {
        let scratch = std::env::temp_dir().join(format!(
            "pokebrute-replay-roundtrip-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&scratch).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(scratch.clone());

        use pokebrute::replay::ReplayMachine;
        // Advance read-only parent replay to frame 12.
        let recorded = Inputs::decode("1:20").unwrap();
        let mut replay =
            ReplaySession::new(MockReplayMachine::new(), &recorded, Vec::new()).unwrap();
        for _ in 0..12 {
            replay.step(1, false, false).unwrap();
        }
        assert_eq!(replay.frame(), 12);
        let parent_mem_before = replay.machine_mut().read_memory().unwrap();
        let parent_sram_before = replay.machine_mut().read_sram().unwrap();

        // Optionally persist a real sibling takeover-branches copy when a local
        // Crystal ROM is provided (read-only).
        let disk_origin = std::env::var_os("POKEBRUTE_CRYSTAL_ROM").map(|rom_path| {
            let parent_dir =
                pokebrute::session::prepare(Path::new(&rom_path), None, &scratch).unwrap();
            let manifest: serde_json::Value =
                serde_json::from_slice(&fs::read(parent_dir.join("session.json")).unwrap())
                    .unwrap();
            let session_id = manifest["session_id"].as_str().unwrap();
            let rom_sha256 = manifest["rom_sha256"].as_str().unwrap();
            let mut state_bytes = vec![0u8; game::Game::Crystal.platform().state_bytes()];
            state_bytes[0..4]
                .copy_from_slice(&game::Game::Crystal.platform().state_magic().to_le_bytes());
            let save_bytes = vec![0u8; game::Game::Crystal.save_bytes()];
            let checkpoint_id = pokebrute::session::checkpoint::create(
                &parent_dir.join("checkpoints"),
                pokebrute::session::checkpoint::Capture {
                    session_id,
                    rom_sha256,
                    engine: "synthetic-roundtrip",
                    frame: 12,
                    label: "replay-parent",
                    save_revision: 0,
                    state: &state_bytes,
                    save: &save_bytes,
                    origin: None,
                },
            )
            .unwrap();
            let manifest_before = fs::read(parent_dir.join("session.json")).unwrap();
            let state_path = parent_dir
                .join("checkpoints")
                .join(&checkpoint_id)
                .join("state.bin");
            let state_before = fs::read(&state_path).unwrap();
            let mut entries_before: Vec<String> = fs::read_dir(&parent_dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            entries_before.sort();
            (
                ReplayOrigin {
                    session_dir: parent_dir,
                    checkpoint_id,
                },
                manifest_before,
                state_path,
                state_before,
                entries_before,
            )
        });

        // Fork TakeoverSession at frame 12.
        let (mut branch, _pixels) = TakeoverSession::from_replay(
            &replay,
            12,
            &recorded,
            disk_origin
                .as_ref()
                .map(|(orig, ..)| orig.session_dir.clone()),
            MockReplayMachine::new(),
        )
        .unwrap();
        if let Some((orig, ..)) = disk_origin.as_ref() {
            let sibling_root = default_branches_root(&orig.session_dir).unwrap();
            let (branch_dir, _) = persist_takeover_branch(orig, &sibling_root).unwrap();
            assert!(branch_dir.join("session.json").is_file());
            assert!(!branch_dir.starts_with(&orig.session_dir));
        }

        // Play 5 manual frames in the isolated branch; parent stays untouched.
        branch.play_manual(0x04, 5, true).unwrap();
        assert_eq!(branch.frame(), 17);
        assert_eq!(branch.manual_inputs().frames(), 5);
        assert_ne!(
            branch.machine_mut().read_memory().unwrap(),
            parent_mem_before
        );
        assert_eq!(replay.frame(), 12);
        assert_eq!(
            replay.machine_mut().read_memory().unwrap(),
            parent_mem_before
        );
        assert_eq!(
            replay.machine_mut().read_sram().unwrap(),
            parent_sram_before
        );

        // Hand back returns exact origin + manual inputs, and parent resumes cleanly.
        let handoff = branch.hand_back().unwrap();
        assert_eq!(handoff.origin.parent_frame, 12);
        assert_eq!(handoff.manual_inputs.frames(), 5);
        assert_eq!(replay.frame(), 12);
        for _ in 0..3 {
            replay.step(1, false, false).unwrap();
        }
        assert_eq!(replay.frame(), 15);

        // If a disk origin was exercised, confirm parent session stayed byte-identical.
        if let Some((orig, manifest_before, state_path, state_before, entries_before)) = disk_origin
        {
            let mut entries_after: Vec<String> = fs::read_dir(&orig.session_dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            entries_after.sort();
            assert_eq!(entries_after, entries_before);
            assert_eq!(
                fs::read(orig.session_dir.join("session.json")).unwrap(),
                manifest_before
            );
            assert_eq!(fs::read(&state_path).unwrap(), state_before);
        }
    }
}
