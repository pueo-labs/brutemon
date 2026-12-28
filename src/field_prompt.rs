//! C23 field moves. Keep the existing prompt pacing, but check every
//! observation, including the first response to facing the obstacle.
use crate::{
    Result,
    errand::press,
    game::Game,
    observation::{Observation, SCHEMA_VERSION, Scene},
    olivine::answer_field_move_prompt,
    protocol::Segment,
    routine::{A, Driver},
    walk,
    world::MapKey,
};

const BUDGET: u64 = 8_000;

/// The caller verifies the field move user, map, facing and approach tile
/// before calling, then checks the landing or passage independently.
pub(crate) fn activate(
    driver: &mut impl Driver,
    expected_map: MapKey,
    prior_frame: u64,
    expected_move: &str,
) -> Result<Observation> {
    let map = match expected_move {
        "WHIRLPOOL" => MapKey::new(3, 81),
        "WATERFALL" => MapKey::new(3, 83),
        _ => return Err("Unexpected field move on the League route".into()),
    };
    if expected_map != map {
        return Err("Unexpected field move map".into());
    }
    let mut guarded = Guarded {
        limit: driver.frames().saturating_add(BUDGET),
        driver,
        map,
        last: prior_frame,
        token: expected_move,
        pending_yes: false,
        confirmed: false,
    };
    guarded.run(&press(A))?;
    let after = answer_field_move_prompt(&mut guarded, expected_move, BUDGET)?;
    if !guarded.confirmed {
        return Err(format!("Missing {expected_move} confirmation").into());
    }
    Ok(after)
}

struct Guarded<'a, D> {
    driver: &'a mut D,
    map: MapKey,
    last: u64,
    limit: u64,
    token: &'a str,
    pending_yes: bool,
    confirmed: bool,
}

impl<D: Driver> Driver for Guarded<'_, D> {
    fn frames(&self) -> u64 {
        self.driver.frames()
    }

    fn run(&mut self, segments: &[Segment]) -> Result<Observation> {
        if self.pending_yes && segments.iter().any(|s| s.keys == u16::from(A)) {
            self.confirmed = true;
        }
        let idle = [Segment { keys: 0, frames: 8 }];
        let mut input = segments;
        loop {
            let cost = input.iter().map(|s| u64::from(s.frames)).sum::<u64>();
            if cost > self.limit.saturating_sub(self.frames()) {
                return Err(format!("{} prompt timed out", self.token).into());
            }
            let obs = self.driver.run(input)?;
            if obs.frame <= self.last
                || obs.game_id != Game::Crystal.id()
                || obs.schema_version != SCHEMA_VERSION
            {
                return Err("Stale or incompatible field move observation".into());
            }
            self.last = obs.frame;
            if obs.scene == Scene::Battle || obs.battle.is_some() {
                return Err(format!("Stopped for a battle during {}", self.token).into());
            }
            let here = walk::map_key(&obs);
            if obs.scene == Scene::OutsideMap || here.is_some_and(|m| m != self.map.to_walk_key()) {
                return Err(format!("Lost the map during {}", self.token).into());
            }
            if obs.scene == Scene::Unknown || here.is_none() || obs.unknown.contains_key("battle") {
                input = &idle;
                continue;
            }
            self.pending_yes = obs.menu.is_some();
            if let Some(menu) = &obs.menu {
                let recognized = obs.screen_text.as_ref().is_some_and(|rows| {
                    rows.iter()
                        .any(|r| r.to_ascii_uppercase().contains(self.token))
                        && rows.iter().any(|r| r.trim() == menu.cursor_line)
                });
                if !recognized || !menu.cursor_line.contains("\u{25b6}YES") {
                    return Err(format!("Unexpected choice during {}", self.token).into());
                }
            }
            return Ok(obs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        observation::Menu,
        testkit::{Script, battle, mon, overworld},
    };

    const FALLS: MapKey = MapKey::new(3, 83);

    fn sample(frame: u64, scene: Scene) -> Observation {
        let mut obs = overworld(vec![], 0);
        obs.game_id = Game::Crystal.id().into();
        obs.frame = frame;
        obs.scene = scene;
        let loc = obs.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = FALLS.to_walk_key();
        obs
    }

    fn question(token: &str) -> Observation {
        let mut obs = sample(118, Scene::Scripted);
        obs.screen_text = Some(vec![
            format!("Use {token}?"),
            "\u{25b6}YES".into(),
            " NO".into(),
        ]);
        obs.menu = Some(Menu {
            cursor_line: "\u{25b6}YES".into(),
            current_item: 1,
            max_item: 2,
        });
        obs
    }

    #[test]
    fn battle_or_stale_first_reply_stops_before_the_next_input() {
        let mut wild = mon(60, [0xaa, 0xaa], 20);
        wild.shiny = Some(true);
        let mut changed = sample(116, Scene::Scripted);
        changed.location.as_mut().unwrap().map_id += 1;
        for first in [
            sample(100, Scene::Scripted),
            sample(116, Scene::Battle),
            battle(&sample(116, Scene::Battle), wild, &[]),
            changed,
            sample(116, Scene::OutsideMap),
        ] {
            let mut script = Script::new([first], question("WATERFALL"));
            assert!(activate(&mut script, FALLS, 100, "WATERFALL").is_err());
            assert_eq!(script.presses, [A]);
            assert_eq!(script.frames, 16);
        }
    }

    #[test]
    fn unknown_state_waits_neutrally_and_wrong_choices_stop() {
        let mut unread = question("WATERFALL");
        unread.frame = 124;
        unread.unknown.insert("battle".into(), "transition".into());
        let mut wrong = question("WHIRLPOOL");
        wrong.frame = 132;
        let mut script = Script::new([sample(116, Scene::Unknown), unread], wrong);
        assert!(activate(&mut script, FALLS, 100, "WATERFALL").is_err());
        assert_eq!(script.presses, [A]);
        assert_eq!(script.frames, 32);
    }

    #[test]
    fn returning_to_the_map_without_confirmation_is_not_success() {
        let mut script = Script::new(
            [sample(116, Scene::Scripted), sample(118, Scene::Overworld)],
            sample(134, Scene::Overworld),
        );
        assert!(activate(&mut script, FALLS, 100, "WATERFALL").is_err());
        assert_eq!(script.presses, [A]);
        assert_eq!(script.frames, 34);
    }

    #[test]
    fn matching_choice_needs_two_quiet_observations() {
        let mut script = Script::new(
            [
                sample(116, Scene::Scripted),
                question("WATERFALL"),
                sample(134, Scene::Overworld),
            ],
            sample(150, Scene::Overworld),
        );
        let after = activate(&mut script, FALLS, 100, "WATERFALL").unwrap();
        assert_eq!(after.frame, 150);
        assert_eq!(script.presses, [A, A]);
        assert_eq!(script.frames, 50);
    }
}
