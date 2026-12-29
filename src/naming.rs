//! Crystal nickname input shared by headless and desktop play.
use crate::{
    Result,
    observation::{Observation, Scene},
    preparation::team::sanitize_nickname,
    protocol::Segment,
    routine::{self, A, B},
};

/// Crystal's uppercase and lowercase naming keyboard pages (3 rows of 9 letters
/// plus symbol rows). Checked against the real Crystal 1.1 ROM by the ignored
/// `crystal_nickname_and_proof_round_trip` test.
fn crystal_name_cell(ch: char) -> Option<(bool, usize, usize)> {
    const UPPER: [&str; 3] = ["ABCDEFGHI", "JKLMNOPQR", "STUVWXYZ "];
    const LOWER: [&str; 3] = ["abcdefghi", "jklmnopqr", "stuvwxyz "];
    if ch == '-' {
        return Some((false, 3, 2));
    }
    if ch == '?' {
        return Some((false, 3, 0));
    }
    if ch == '!' {
        return Some((false, 3, 1));
    }
    for (row, line) in UPPER.iter().enumerate() {
        if let Some(col) = line.find(ch) {
            return Some((false, row, col));
        }
    }
    for (row, line) in LOWER.iter().enumerate() {
        if let Some(col) = line.find(ch) {
            return Some((true, row, col));
        }
    }
    None
}

/// Move cursor on the 9-column naming screen grid from `from` to `to` using
/// shortest wrapped steps. Each press + release is 16 frames.
fn naming_move_segments(from: (usize, usize), to: (usize, usize)) -> Vec<Segment> {
    let mut segments = Vec::new();
    let cols = 9usize;
    let dx = (to.1 + cols - from.1) % cols;
    let (h_key, h_steps) = if dx <= cols / 2 {
        (routine::RIGHT, dx)
    } else {
        (routine::LEFT, cols - dx)
    };
    let dy = to.0 as isize - from.0 as isize;
    let (v_key, v_steps) = if dy >= 0 {
        (routine::DOWN, dy as usize)
    } else {
        (routine::UP, (-dy) as usize)
    };
    for _ in 0..h_steps {
        segments.push(Segment {
            keys: u16::from(h_key),
            frames: 4,
        });
        segments.push(Segment {
            keys: 0,
            frames: 12,
        });
    }
    for _ in 0..v_steps {
        segments.push(Segment {
            keys: u16::from(v_key),
            frames: 4,
        });
        segments.push(Segment {
            keys: 0,
            frames: 12,
        });
    }
    segments
}

/// Whether the screen shows a Crystal naming keyboard.
fn on_naming_keyboard(observation: &Observation) -> bool {
    observation
        .screen_text
        .as_ref()
        .is_some_and(|lines| lines.iter().any(|line| line.contains("END")))
}

/// Detect the YES row used by the starter nickname prompt.
/// This alone cannot distinguish other questions. Callers must establish
/// the nickname context before acting on the result.
pub fn on_nickname_prompt(observation: &Observation) -> bool {
    observation
        .menu
        .as_ref()
        .is_some_and(|menu| menu.cursor_line.contains("YES"))
}

/// Answer YES to Crystal's nickname prompt and enter `name` through button
/// presses alone. Returns without changing anything if `name` is empty.
///
/// Start only in the known nickname sequence. A true result reports that
/// input was sent. Check the observed nickname before claiming success.
pub fn type_crystal_nickname(driver: &mut impl routine::Driver, name: &str) -> Result<bool> {
    type_checked(driver, name, None)
}

/// A wild catch is already at a specific question. Never search forward
/// with B or answer an unrelated YES if that question changes.
pub(crate) fn caught_prompt(obs: &Observation, question: &str, trainer: u16) -> bool {
    let lines = obs.screen_text.as_deref().unwrap_or_default();
    obs.game_id == crate::game::Game::Crystal.id()
        && obs.schema_version == crate::observation::SCHEMA_VERSION
        && obs.scene == Scene::Battle
        && !["player", "menu", "screen_text"]
            .iter()
            .any(|key| obs.unknown.contains_key(*key))
        && obs.player.as_ref().is_some_and(|p| p.trainer_id == trainer)
        && obs
            .menu
            .as_ref()
            .is_some_and(|m| m.cursor_line.trim() == "\u{25b6}YES")
        && lines
            .iter()
            .any(|s| s.trim().eq_ignore_ascii_case("Give a nickname to"))
        && lines
            .iter()
            .any(|s| s.trim().eq_ignore_ascii_case(question))
}

pub(crate) fn type_checked(
    driver: &mut impl routine::Driver,
    name: &str,
    caught: Option<(&str, u16)>,
) -> Result<bool> {
    let clean = sanitize_nickname(name)?;
    if clean.is_empty() {
        return Ok(false);
    }
    // Wait up to ~2000 frames for the nickname YES/NO prompt or keyboard.
    let mut prompt_found = false;
    for _ in 0..120 {
        let obs = driver.run(&[Segment { keys: 0, frames: 2 }])?;
        if let Some((question, trainer)) = caught {
            if !caught_prompt(&obs, question, trainer) {
                return Err("Catch nickname prompt changed before confirmation".into());
            }
        } else if on_naming_keyboard(&obs) {
            prompt_found = true;
            break;
        }
        if on_nickname_prompt(&obs) {
            driver.run(&[
                Segment {
                    keys: u16::from(A),
                    frames: 4,
                },
                Segment {
                    keys: 0,
                    frames: 24,
                },
            ])?;
            prompt_found = true;
            break;
        }
        if obs.scene == Scene::Overworld {
            return Ok(false);
        }
        driver.run(&[
            Segment {
                keys: u16::from(B),
                frames: 4,
            },
            Segment {
                keys: 0,
                frames: 12,
            },
        ])?;
    }
    if !prompt_found {
        return Err("Nickname prompt did not appear".into());
    }
    // Wait for keyboard to open.
    let mut on_kb = false;
    for _ in 0..60 {
        let obs = driver.run(&[Segment {
            keys: 0,
            frames: 12,
        }])?;
        if on_naming_keyboard(&obs) {
            on_kb = true;
            break;
        }
    }
    if !on_kb {
        return Err("Naming keyboard did not open".into());
    }
    // Crystal's naming screen starts in uppercase at (0, 0). Pressing SELECT
    // toggles uppercase/lowercase. Pressing START jumps straight to END.
    let mut cursor = (0usize, 0usize);
    let mut lower = false;
    for ch in clean.chars() {
        let Some((want_lower, row, col)) = crystal_name_cell(ch) else {
            continue;
        };
        if want_lower != lower && ch.is_ascii_alphabetic() {
            driver.run(&[
                Segment {
                    keys: u16::from(routine::SELECT),
                    frames: 4,
                },
                Segment {
                    keys: 0,
                    frames: 12,
                },
            ])?;
            lower = want_lower;
        }
        let mut segs = naming_move_segments(cursor, (row, col));
        segs.push(Segment {
            keys: u16::from(A),
            frames: 4,
        });
        segs.push(Segment {
            keys: 0,
            frames: 12,
        });
        driver.run(&segs)?;
        cursor = (row, col);
    }
    // Confirm the name with START then A.
    driver.run(&[
        Segment {
            keys: u16::from(routine::START),
            frames: 4,
        },
        Segment {
            keys: 0,
            frames: 12,
        },
        Segment {
            keys: u16::from(A),
            frames: 4,
        },
        Segment {
            keys: 0,
            frames: 24,
        },
    ])?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nickname_sanitization_accepts_blank_or_valid_and_rejects_invalid() {
        assert_eq!(sanitize_nickname("").unwrap(), "");
        assert_eq!(sanitize_nickname("   ").unwrap(), "");
        assert_eq!(sanitize_nickname("  Ember ").unwrap(), "Ember");
        assert!(sanitize_nickname("ABCDEFGHIJK").is_err());
        assert!(sanitize_nickname("Bad@Name").is_err());
    }

    #[test]
    fn naming_move_segments_wrap_shortest_way() {
        let segs = naming_move_segments((0, 0), (0, 8));
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].keys, u16::from(routine::LEFT));
        assert_eq!(crystal_name_cell('A'), Some((false, 0, 0)));
        assert_eq!(crystal_name_cell('z'), Some((true, 2, 7)));
    }

    #[test]
    fn every_accepted_character_has_a_keyboard_cell() {
        for byte in 0u8..=127 {
            let ch = char::from(byte);
            let name = format!("A{ch}B");
            if sanitize_nickname(&name).is_ok() {
                assert!(crystal_name_cell(ch).is_some(), "Missing key for {ch:?}");
            }
        }
    }
}
