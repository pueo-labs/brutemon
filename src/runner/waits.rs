//! Small neutral timing choices at verified campaign transitions. The
//! regular schedule stays unchanged unless the player asks for a wait.
use super::{Driver, Observation, Result, RunReport, Segment, validate_checkpoint};

pub const MAX_WAIT_FRAMES: u64 = 120;

#[derive(Clone, Copy, Debug, Default)]
pub struct CampaignWaits {
    pub road: Option<u64>,
    pub league: Option<u64>,
}

impl CampaignWaits {
    pub fn validate(self, goal: &str, budget: u64) -> Result<()> {
        if self.road.is_some() && !matches!(goal, "C23" | "C24" | "C25") {
            return Err("--road-wait requires C23, C24 or C25".into());
        }
        if self.league.is_some() && !matches!(goal, "C24" | "C25") {
            return Err("--league-wait requires C24 or C25".into());
        }
        let mut frames = 0;
        for count in [self.road, self.league].into_iter().flatten() {
            if !(1..=MAX_WAIT_FRAMES).contains(&count) {
                return Err(format!("Each wait must be 1 to {MAX_WAIT_FRAMES} frames").into());
            }
            frames += count;
        }
        if frames > 0 && frames + 2 > budget {
            return Err("Campaign budget does not cover the waits and initial observation".into());
        }
        Ok(())
    }
}

pub(super) fn observe(
    driver: &mut impl Driver,
    start: &Observation,
    report: &mut RunReport,
    step: &str,
    wait: u64,
) -> Result<Observation> {
    // The first observation of a restored checkpoint already consumed two
    // neutral frames. Charge those frames here on a continuous approach.
    let frames = wait + if report.completed.is_empty() { 0 } else { 2 };
    let current = neutral(driver, start, frames)?;
    let supported = match step {
        "C23" => crate::league::supported_start(&current, false),
        "C24" => crate::champion::supported_start(&current, false),
        _ => false,
    };
    if !supported {
        return Err(format!("Could not reconfirm the start of {step} after waiting").into());
    }
    report.wait_frames.insert(step.to_owned(), wait);
    Ok(current)
}

fn neutral(driver: &mut impl Driver, start: &Observation, frames: u64) -> Result<Observation> {
    let current = driver.run(&[Segment {
        keys: 0,
        frames: frames.try_into()?,
    }])?;
    validate_checkpoint(&current, None)?;
    if start.frame.checked_add(frames) != Some(current.frame)
        || current.location.is_none()
        || current.location != start.location
        || current.story_facts.is_none()
        || current.story_facts != start.story_facts
        || current.party.is_none()
        || current.party != start.party
        || current.pockets != start.pockets
        || current.player != start.player
        || current.menu.is_some()
    {
        return Err("Campaign state changed during the neutral wait".into());
    }
    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::Game,
        story::StoryFacts,
        testkit::{Script, overworld},
    };

    #[test]
    fn waits_are_explicit_and_bounded_by_goal_and_budget() {
        let both = CampaignWaits {
            road: Some(1),
            league: Some(MAX_WAIT_FRAMES),
        };
        assert!(both.validate("C25", 123).is_ok());
        assert!(both.validate("C24", 122).is_err());
        assert!(both.validate("C23", 2000).is_err());
        let road = CampaignWaits {
            league: None,
            ..both
        };
        assert!(road.validate("C23", 3).is_ok());
        assert!(road.validate("C22", 5000).is_err());
        for count in [0, MAX_WAIT_FRAMES + 1, u64::MAX] {
            assert!(
                CampaignWaits {
                    road: Some(count),
                    ..both
                }
                .validate("C25", u64::MAX)
                .is_err()
            );
        }
    }

    #[test]
    fn a_wait_spends_neutral_frames_and_refuses_a_stale_or_changed_scene() {
        let mut first = overworld(vec![], 0);
        first.game_id = Game::Crystal.id().into();
        first.frame = 300;
        first.story_facts = Some(StoryFacts::default());
        let mut fresh = first.clone();
        fresh.frame += 7;
        let check = |end: Observation, limit, spent, success| {
            let mut trace = Script::new([], end);
            let result = neutral(&mut super::super::bounded(&mut trace, limit), &first, 7);
            assert_eq!(result.is_ok(), success);
            assert_eq!(trace.frames, spent);
            assert!(trace.presses.is_empty());
        };
        check(fresh.clone(), 7, 7, true);
        check(fresh.clone(), 6, 0, false);
        check(first.clone(), 10, 7, false);
        check(
            Observation {
                party: None,
                ..fresh.clone()
            },
            10,
            7,
            false,
        );
        check(
            Observation {
                story_facts: None,
                ..fresh.clone()
            },
            10,
            7,
            false,
        );
        fresh.location.as_mut().unwrap().x += 1;
        check(fresh, 10, 7, false);
    }
}
