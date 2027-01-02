//! Resolve physical buttons before delivering the same logical keys to menus and play.

use gilrs::{Axis, Button, Gilrs};
use pokebrute::Result;
use std::time::{Duration, Instant};

pub const A: u16 = 1;
pub const B: u16 = 2;
pub const SELECT: u16 = 4;
pub const START: u16 = 8;
pub const RIGHT: u16 = 16;
pub const LEFT: u16 = 32;
pub const UP: u16 = 64;
pub const DOWN: u16 = 128;
pub const R: u16 = 256;
pub const L: u16 = 512;
const STICK_THRESHOLD: f32 = 0.5;

/// Trait for gamepad polling, allowing synthetic tests to inject controller events.
pub trait GamepadBackend: Send {
    /// Current button mask (A=0..Down=7, R=8, L=9) across connected pads and the number connected.
    fn poll(&mut self) -> (u16, usize);
    /// One isolated press of the desktop shortcut, never a worker key.
    fn north_pressed(&self) -> bool {
        false
    }
    /// A reserved face button, a mixed chord or a reconnect is still held.
    /// Zero worker keys here must not arm a menu or an approval.
    fn blocked(&self) -> bool {
        false
    }
    fn wait_for_release(&mut self) {}
}

/// These indexes are persisted in user settings. Append new profiles at the end.
pub const PROFILES: [&str; 7] = [
    "Automatic",
    "NES / SNES",
    "Xbox",
    "PS5",
    "Steam Deck",
    "Steam Controller",
    "USB two-button",
];

fn resolve(profile: i32, vendor: Option<u16>, name: &str) -> i32 {
    if profile != 0 {
        return profile;
    }
    let name = name.to_ascii_lowercase();
    if name.contains("steam deck") {
        4
    } else if vendor == Some(0x28de) || name.contains("steam controller") {
        5
    } else if vendor == Some(0x054c)
        || name.contains("dualsense")
        || name.contains("playstation")
        || name.contains("ps5")
    {
        3
    } else if vendor == Some(0x045e)
        || name.contains("xbox")
        || name.contains("xinput")
        || name.contains("x-box")
    {
        2
    } else {
        1
    }
}

fn faces(profile: i32) -> (Button, Button) {
    match profile {
        2..=5 => (Button::South, Button::East),
        6 => (Button::South, Button::West),
        _ => (Button::East, Button::South),
    }
}

fn hints(profile: i32) -> &'static str {
    match profile {
        3 => "Cross Select   Circle Back",
        6 => "South Select   West Back",
        _ => "A Select   B Back",
    }
}

/// A deliberate alternative for pads without a north face button. Only
/// active in protected tasks, never in manual play or on a result prompt.
#[derive(Default)]
pub(super) struct StopHold {
    armed: bool,
    since: Option<Instant>,
    last: Option<Instant>,
}

impl StopHold {
    pub(super) fn sample(&mut self, now: Instant, keys: u16, connected: usize) -> bool {
        const PAIR: u16 = START | SELECT;
        let gap = self
            .last
            .replace(now)
            .is_some_and(|at| now.saturating_duration_since(at) > Duration::from_millis(300));
        if connected != 1 || keys & !PAIR != 0 || gap {
            self.armed = false;
            self.since = None;
        }
        if keys == 0 && connected == 1 {
            self.armed = true;
        }
        if !self.armed || keys != PAIR {
            self.since = None;
            return false;
        }
        let start = self.since.get_or_insert(now);
        if now.saturating_duration_since(*start) < Duration::from_secs(1) {
            return false;
        }
        self.armed = false;
        self.since = None;
        true
    }
}

#[derive(Default)]
struct Shortcut {
    armed: bool,
    pressed: bool,
}

impl Shortcut {
    fn update(&mut self, north: bool, keys: u16, changed: bool) {
        self.pressed = self.armed && !changed && north && keys == 0;
        self.armed = !north && keys == 0;
    }
}

pub struct Pads {
    gilrs: Option<Gilrs>,
    pub profile: i32,
    pub layout: i32,
    pub hint: &'static str,
    shortcut: Shortcut,
    menu: Shortcut,
    ready: bool,
    connected: usize,
}

impl GamepadBackend for Pads {
    fn poll(&mut self) -> (u16, usize) {
        self.poll()
    }
    fn north_pressed(&self) -> bool {
        self.shortcut.pressed
    }
    fn blocked(&self) -> bool {
        !self.ready
    }
    fn wait_for_release(&mut self) {
        self.ready = false;
        self.shortcut = Shortcut::default();
        self.menu = Shortcut::default();
    }
}

#[cfg(test)]
use std::sync::{
    Arc,
    atomic::{AtomicU16, Ordering},
};

/// Stand-in gamepad backend for synthetic tests.
#[cfg(test)]
#[derive(Debug, Clone)]
pub struct TestPad {
    pub keys: Arc<AtomicU16>,
    pub connected: usize,
    pub polls: usize,
    pub north: bool,
    pub releases: usize,
    waiting: bool,
}

#[cfg(test)]
impl TestPad {
    pub fn new() -> (Self, Arc<AtomicU16>) {
        let keys = Arc::new(AtomicU16::new(0));
        (
            Self {
                keys: Arc::clone(&keys),
                connected: 1,
                polls: 0,
                north: false,
                releases: 0,
                waiting: false,
            },
            keys,
        )
    }
}

#[cfg(test)]
impl GamepadBackend for TestPad {
    fn poll(&mut self) -> (u16, usize) {
        self.polls += 1;
        let keys = self.keys.load(Ordering::Relaxed);
        self.waiting &= keys != 0 || self.north;
        (if self.waiting { 0 } else { keys }, self.connected)
    }
    fn wait_for_release(&mut self) {
        self.releases += 1;
        self.waiting = true;
    }
    fn north_pressed(&self) -> bool {
        self.north
    }
}

/// Initialise gilrs and return the connected gamepad names.
pub fn list_names() -> Result<Vec<String>> {
    let mut gilrs = Gilrs::new().map_err(|error| format!("Gamepad backend: {error}"))?;
    while gilrs.next_event().is_some() {}
    Ok(gilrs
        .gamepads()
        .map(|(_, pad)| pad.name().to_owned())
        .collect())
}

impl Pads {
    /// Gamepad support is optional; initialization failure disables it.
    pub fn new() -> Self {
        Self {
            gilrs: Gilrs::new().ok(),
            profile: 0,
            layout: 0,
            hint: hints(0),
            shortcut: Shortcut::default(),
            menu: Shortcut::default(),
            ready: false,
            connected: 0,
        }
    }

    /// Never steal Back on a two-button pad, where West is a game button.
    pub(super) fn menu_pressed(&self) -> bool {
        self.menu.pressed
    }

    /// Current button mask (A=0..Down=7, R=8, L=9) across connected pads and the number connected.
    pub fn poll(&mut self) -> (u16, usize) {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return (0, 0);
        };
        let mut changed = false;
        while let Some(event) = gilrs.next_event() {
            changed |= matches!(
                event.event,
                gilrs::EventType::Connected | gilrs::EventType::Disconnected
            );
        }
        let mut north = false;
        let mut west = false;
        let mut keys = 0u16;
        let mut connected = 0;
        self.hint = hints(self.profile);
        self.layout = 0;
        for (_, pad) in gilrs.gamepads() {
            connected += 1;
            north |= pad.is_pressed(Button::North);
            let profile = resolve(self.profile, pad.vendor_id(), pad.name());
            let (confirm, back) = faces(profile);
            west |= back != Button::West && confirm != Button::West && pad.is_pressed(Button::West);
            self.layout = if connected == 1 { profile } else { 0 };
            if connected == 1 {
                self.hint = hints(profile)
            }
            for (button, key) in [
                (confirm, A),
                (back, B),
                (Button::Select, SELECT),
                (Button::Start, START),
                (Button::DPadRight, RIGHT),
                (Button::DPadLeft, LEFT),
                (Button::DPadUp, UP),
                (Button::DPadDown, DOWN),
                (Button::RightTrigger, R),
                (Button::RightTrigger2, R),
                (Button::LeftTrigger, L),
                (Button::LeftTrigger2, L),
            ] {
                if pad.is_pressed(button) {
                    keys |= key;
                }
            }
            keys |= stick(pad.value(Axis::LeftStickX), RIGHT, LEFT);
            keys |= stick(pad.value(Axis::LeftStickY), UP, DOWN);
        }
        // A button held during launch or connection must not leak into play.
        changed |= connected != self.connected;
        self.shortcut
            .update(north, keys | u16::from(west), changed || connected != 1);
        self.menu
            .update(west, keys | u16::from(north), changed || connected != 1);
        self.connected = connected;
        self.ready = released(self.ready, changed, north || west, keys);
        (if self.ready { keys } else { 0 }, connected)
    }
}

// Treat held shortcuts as physical input even after their rising edge.
fn released(ready: bool, changed: bool, shortcut: bool, keys: u16) -> bool {
    !shortcut && (keys == 0 || (ready && !changed))
}

fn stick(value: f32, positive: u16, negative: u16) -> u16 {
    if value > STICK_THRESHOLD {
        positive
    } else if value < -STICK_THRESHOLD {
        negative
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_chord_rejects_held_inputs_mixed_pads_and_sleep_gaps() {
        let mut hold = StopHold::default();
        let pair = START | SELECT;
        let start = Instant::now();
        let mut sample =
            |ms, keys, count| hold.sample(start + Duration::from_millis(ms), keys, count);
        for i in 0..12 {
            assert!(!sample(i * 100, pair, 1));
        }
        assert!(!sample(1200, 0, 1));
        assert!(!sample(1300, pair, 2));
        assert!(!sample(1400, pair, 1));
        assert!(!sample(1500, 0, 1));
        assert!(!sample(1600, pair, 1));
        assert!(!sample(3100, pair, 1));
        assert!(!sample(3200, 0, 1));
        assert!(!sample(3300, START, 1));
        for i in 0..10 {
            assert!(!sample(3400 + i * 100, pair, 1));
        }
        assert!(sample(4400, pair, 1));
        assert!(!sample(4500, pair, 1));
    }

    #[test]
    fn shortcut_needs_a_neutral_sample_after_reconnection_or_a_chord() {
        let mut shortcut = Shortcut::default();
        for (north, keys, changed, want) in [
            (true, 0, false, false),
            (false, 0, false, false),
            (true, 0, false, true),
            (true, 0, false, false),
            (false, 0, false, false),
            (true, A, false, false),
            (true, 0, false, false),
            (false, 0, false, false),
            (true, 0, true, false),
            (true, 0, false, false),
            (false, 0, false, false),
            (true, 0, false, true),
        ] {
            shortcut.update(north, keys, changed);
            assert_eq!(shortcut.pressed, want);
        }
    }

    #[test]
    fn mixed_shortcuts_and_reconnects_need_full_release_before_confirm() {
        for (changed, shortcut) in [(false, true), (true, false), (true, true)] {
            let blocked = released(true, changed, shortcut, A);
            assert!(!blocked);
            assert!(!released(blocked, false, true, 0));
            assert!(!released(blocked, false, false, A));
            assert!(released(blocked, false, false, 0));
        }
        assert!(released(true, false, false, A));
    }

    #[test]
    fn device_layouts_and_manual_overrides_agree() {
        for (name, vendor, want) in [
            ("USB SNES", None, 1),
            ("NES", None, 1),
            ("Xbox Wireless", None, 2),
            ("Wireless Controller", Some(0x054c), 3),
            ("DualSense", None, 3),
            ("Steam Deck", Some(0x28de), 4),
            ("Steam Controller", None, 5),
            ("Virtual XInput", None, 2),
            ("Unknown", None, 1),
        ] {
            assert_eq!(resolve(0, vendor, name), want);
            assert_eq!(resolve(6, vendor, name), 6);
        }
        assert_eq!(faces(1), (Button::East, Button::South));
        for profile in 2..=5 {
            assert_eq!(faces(profile), (Button::South, Button::East));
        }
        assert_eq!(faces(6), (Button::South, Button::West));
    }

    #[test]
    fn in_game_help_matches_face_buttons_and_protected_tasks() {
        let help = include_str!("view.rs");
        for (profile, group) in [
            (1, "NES / SNES uses"),
            (2, "Xbox, PS5 and Steam use"),
            (6, "USB two-button uses"),
        ] {
            let (a, b) = faces(profile);
            let mapping = format!("{a:?} / {b:?}").to_ascii_lowercase();
            assert!(help.contains(&format!("{group} {mapping}")));
        }
        assert!(help.contains("During a hunt or Crystal episode, use T or the Stop button"));
        assert!(!help.contains("any key or button takes the controller back"));
    }

    #[test]
    fn stick_needs_a_deliberate_deflection() {
        assert_eq!(stick(0.3, RIGHT, LEFT), 0);
        assert_eq!(stick(0.9, RIGHT, LEFT), RIGHT);
        assert_eq!(stick(-0.9, UP, DOWN), DOWN);
    }

    #[test]
    fn test_pad_carries_gba_shoulder_buttons() {
        let (mut pad, keys) = TestPad::new();
        keys.store(L | R | A, Ordering::Relaxed);
        assert_eq!(pad.poll(), (L | R | A, 1));
        assert_eq!(R, pokebrute::protocol::KEY_R);
        assert_eq!(L, pokebrute::protocol::KEY_L);
    }
}
