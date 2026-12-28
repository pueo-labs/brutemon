//! Dragon Shrine. Answer only the next recognized menu and check the
//! result separately from the badge, which alone permits wrong answers.
use crate::{
    Result,
    errand::press,
    game::{Game, crystal_facts::JOHTO_BADGE_RISING, crystal_prompts::decide_crystal_prompt},
    observation::{Observation, SCHEMA_VERSION, Scene},
    prompt::{PromptAnswer, PromptContext, PromptDecision, PromptKind},
    rod::key,
    routine::{A, B, DOWN, Driver},
    walk,
};

fn selection(obs: &Observation, step: u8) -> Option<u8> {
    let menu = obs.menu.as_ref()?;
    let lines = obs.screen_text.as_deref()?;
    let PromptDecision::Answer {
        kind: PromptKind::QuizAnswer,
        answer: PromptAnswer::ChoiceRow(target),
        ..
    } = decide_crystal_prompt(&PromptContext {
        milestone: "C22",
        map: Some("DRAGON_SHRINE"),
        step: Some(step),
        screen_text: lines,
        story: obs.story_facts.as_ref(),
    })
    else {
        return None;
    };
    // The prompt token may be on another row. Check the visible cursor
    // label independently of the one-based menu index before every tap.
    let expected = match (step, menu.current_item) {
        (1, 1) => "PAL",
        (2, 1) => "STRATEGY",
        (3, 1) => "WEAK PERSON",
        (3, 2) => "TOUGH PERSON",
        (4, 1) => "LOVE",
        (5, 1) => "TOUGH",
        (5, 2) => "BOTH",
        _ => return None,
    };
    let mut cursors = lines.iter().filter(|line| line.contains('\u{25b6}'));
    if cursors.next()?.trim() != menu.cursor_line || cursors.next().is_some() {
        return None;
    }
    let (_, label) = menu.cursor_line.split_once('\u{25b6}')?;
    if !label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .eq_ignore_ascii_case(expected)
    {
        return None;
    }
    match target.checked_sub(menu.current_item)? {
        0 => Some(A),
        1 => Some(DOWN),
        _ => None,
    }
}

fn dialogue(rows: &[String]) -> bool {
    // A quiz can draw its labels before the cursor. Dialogue is in the
    // lower text box. Never dismiss a partially rendered choice list.
    let labels = [
        "PAL",
        "UNDERLING",
        "STRATEGY",
        "CHEATING",
        "WEAK PERSON",
        "TOUGH PERSON",
        "ANYBODY",
        "LOVE",
        "VIOLENCE",
        "TOUGH",
        "BOTH",
        "WEAK",
    ];
    !rows.iter().any(|line| {
        labels
            .iter()
            .any(|label| line.trim().eq_ignore_ascii_case(label))
    }) && rows
        .iter()
        .skip(12)
        .any(|line| line.chars().any(|c| c.is_ascii_alphanumeric()))
}

pub(crate) fn quiz(driver: &mut impl Driver, current: &Observation) -> Result<Observation> {
    let shrine = key("DRAGON_SHRINE")?;
    let den = key("DRAGONS_DEN_B1F")?;
    let mut obs = current.clone();
    let mut entered = false;
    let mut step = 1;
    let mut moved = false;
    let mut closing = false;
    let mut idle = 0;
    for _ in 0..800 {
        if obs.game_id != Game::Crystal.id()
            || obs.schema_version != SCHEMA_VERSION
            || obs.scene == Scene::Battle
        {
            return Err("Unexpected Dragon Shrine state".into());
        }
        match walk::map_key(&obs) {
            Some(map) if map == shrine => entered = true,
            Some(map) if !entered && map == den => {}
            None => {}
            _ => return Err("Unexpected map during Dragon Shrine entry".into()),
        }
        let mut button = 0;
        if let Some(facts) = obs.story_facts.as_ref() {
            if facts.flag("dragon_quiz_wrong") != Some(false)
                || facts.flag("beat_clair") != Some(true)
            {
                return Err("Dragon Shrine requires Clair defeated and no wrong answer".into());
            }
            let badges = facts.johto_badges.ok_or("Unread Dragon Shrine badges")?;
            let rising = badges & JOHTO_BADGE_RISING != 0;
            if rising && step != 6 {
                return Err("Rising Badge without all five verified choices".into());
            }
            if walk::map_key(&obs) == Some(shrine) {
                if rising && obs.scene == Scene::Overworld && obs.menu.is_none() {
                    return Ok(obs);
                }
                if obs.scene == Scene::Scripted {
                    if obs.menu.is_none() {
                        closing = false;
                        if !moved && (step == 6 || obs.screen_text.as_deref().is_some_and(dialogue))
                        {
                            button = B;
                        }
                    } else if !closing && let Some(action) = selection(&obs, step) {
                        match action {
                            DOWN if !moved => {
                                moved = true;
                                button = DOWN;
                            }
                            A => {
                                moved = false;
                                closing = true;
                                step += 1;
                                button = A;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        idle = if button == 0 { idle + 1 } else { 0 };
        if idle > 48 {
            return Err(format!(
                "Dragon Shrine stopped at question {step}, scene {:?}, cursor {:?}",
                obs.scene, obs.menu
            )
            .into());
        }
        let next = driver.run(&press(button))?;
        if next.frame <= obs.frame {
            return Err("Stale Dragon Shrine observation".into());
        }
        obs = next;
    }
    Err(format!("Dragon Shrine timed out at question {step}").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{observation::Menu, testkit::overworld};

    #[test]
    fn missing_cursor_does_not_make_a_menu_dialogue() {
        let mut rows = vec![String::new(); 18];
        assert!(!dialogue(&rows));
        rows[15] = "Question?".into();
        rows[3] = "Anybody".into();
        assert!(!dialogue(&rows));
        rows[3].clear();
        assert!(dialogue(&rows));
    }

    #[test]
    fn quiz_requires_the_right_question_index_and_visible_answer() {
        let mut obs = overworld(vec![], 0);
        let mut menu = |row, label: &str, token: &str, step| {
            let cursor_line = format!("\u{25b6} {label}");
            obs.screen_text = Some(vec![cursor_line.clone(), token.to_owned()]);
            obs.menu = Some(Menu {
                cursor_line,
                current_item: row,
                max_item: 0,
            });
            selection(&obs, step)
        };
        assert_eq!(menu(1, "Weak person", "Anybody", 3), Some(DOWN));
        assert_eq!(menu(2, "Tough  person", "Anybody", 3), Some(A));
        assert_eq!(menu(2, "Weak person", "Anybody", 3), None);
        assert_eq!(menu(2, "Tough person", "", 3), None);
        assert_eq!(menu(2, "Tough person", "Anybody", 4), None);
        assert_eq!(menu(1, "Tough", "Both", 5), Some(DOWN));
        assert_eq!(menu(2, "Both", "", 5), Some(A));
    }
}
