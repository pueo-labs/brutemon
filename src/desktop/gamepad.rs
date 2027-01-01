//! Resolve physical buttons before delivering the same logical keys to menus and play.

use gilrs::{Axis, Button, Gilrs};
use pokebrute::Result;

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

pub struct Pads {
    gilrs: Option<Gilrs>,
    pub profile: i32,
    pub hint: &'static str,
    ready: bool,
    connected: usize,
}

impl GamepadBackend for Pads {
    fn poll(&mut self) -> (u16, usize) {
        self.poll()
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
            },
            keys,
        )
    }
}

#[cfg(test)]
impl GamepadBackend for TestPad {
    fn poll(&mut self) -> (u16, usize) {
        self.polls += 1;
        (self.keys.load(Ordering::Relaxed), self.connected)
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
            hint: hints(0),
            ready: false,
            connected: 0,
        }
    }

    /// Current button mask (A=0..Down=7, R=8, L=9) across connected pads and the number connected.
    pub fn poll(&mut self) -> (u16, usize) {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return (0, 0);
        };
        while gilrs.next_event().is_some() {}
        let mut keys = 0u16;
        let mut connected = 0;
        self.hint = hints(self.profile);
        for (_, pad) in gilrs.gamepads() {
            connected += 1;
            let profile = resolve(self.profile, pad.vendor_id(), pad.name());
            let (confirm, back) = faces(profile);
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
        if connected != self.connected {
            self.ready = false;
            self.connected = connected;
        }
        self.ready |= keys == 0;
        (if self.ready { keys } else { 0 }, connected)
    }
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
