//! A time window can guide a visit. It cannot establish availability.
use crate::{
    game::{Game, crystal_facts::POKEGEAR_CLOCK},
    observation::{GameClock, Observation, Policy, TimeOfDay},
    story::Weekday,
};
use serde_json::{Value, json};

fn until_period(clock: GameClock, period: TimeOfDay) -> u16 {
    let hour = match period {
        TimeOfDay::Morning => 10,
        TimeOfDay::Day => 18,
        TimeOfDay::Night if clock.hour < 4 => 4,
        TimeOfDay::Night => 28,
    };
    (hour - u16::from(clock.hour)) * 60 - u16::from(clock.minute)
}

fn days_ahead(now: Weekday, windows: &[Weekday]) -> Option<u8> {
    windows
        .iter()
        .map(|&day| (day as u8 + 7 - now as u8) % 7)
        .min()
}

/// For a player who asked for route hints. Days count boundaries in the
/// game, never hours of host time. No live event flag is implied.
pub fn crystal_week() -> Value {
    use Weekday::*;
    let days = [
        Sunday, Monday, Tuesday, Wednesday, Thursday, Friday, Saturday,
    ];
    let calendar = days.map(|day| {
        json!({
            "weekday": day,
            "days_until": {
                "tuscany_pink_bow": days_ahead(day, &[Tuesday]),
                "bug_catching_contest": days_ahead(day, &[Tuesday, Thursday, Saturday]),
                "union_cave_lapras": days_ahead(day, &[Friday])
            }
        })
    });
    json!({
        "calendar":calendar, "eligible_now":null, "authorizes_input":false,
        "requires":{
            "tuscany_pink_bow":["zephyr_badge","gift_unclaimed","bag_space"],
            "bug_catching_contest":["entry_unused","first_party_member_ready","player_confirms_entry"],
            "union_cave_lapras":["surf_available","weekly_encounter_unused","player_confirms_battle"]
        }
    })
}

pub(super) fn project(obs: &Observation) -> Value {
    if obs.game_id != Game::Crystal.id() || obs.policy != Policy::MemoryAssisted {
        return Value::Null;
    }
    let Some(clock) = obs.game_clock else {
        return Value::Null;
    };
    let Some(period) = clock.crystal_period() else {
        return Value::Null;
    };
    if [
        "game_clock",
        "time_of_day",
        "story_facts",
        "story_facts.weekday",
        "story_facts.pokegear_flags",
    ]
    .iter()
    .any(|key| obs.unknown.contains_key(*key))
        || obs
            .story_facts
            .as_ref()
            .and_then(|f| f.pokegear_flags)
            .is_none_or(|flags| flags & POKEGEAR_CLOCK != POKEGEAR_CLOCK)
        || obs.time_of_day != Some(period)
        || obs.story_facts.as_ref().and_then(|f| f.weekday) != Some(clock.weekday)
    {
        return Value::Null;
    }
    describe(clock, period)
}

pub(super) fn describe(clock: GameClock, period: TimeOfDay) -> Value {
    let minute = u16::from(clock.hour) * 60 + u16::from(clock.minute);
    json!({
        "source":"game_clock", "weekday":clock.weekday, "hour":clock.hour, "minute":clock.minute,
        "period":period, "minute_ticks_to_midnight":1440 - minute,
        "minute_ticks_to_period_change":until_period(clock, period),
        "continuity_across_load":"unverified",
        "event_availability":null
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{story::StoryFacts, testkit::overworld};

    #[test]
    fn weekly_windows_do_not_claim_availability() {
        let week = crystal_week();
        assert_eq!(week["authorizes_input"], false);
        assert!(week["eligible_now"].is_null());
        for (day, contest) in [2, 1, 0, 1, 0, 1, 0].into_iter().enumerate() {
            let row = &week["calendar"][day]["days_until"];
            assert_eq!(row["bug_catching_contest"], contest);
            assert_eq!(row["tuscany_pink_bow"], (9 - day) % 7);
            assert_eq!(row["union_cave_lapras"], (12 - day) % 7);
        }
    }

    #[test]
    fn readings_are_lost_on_conflict_without_using_a_host_date() {
        let mut obs = overworld(vec![], 0);
        obs.game_id = Game::Crystal.id().into();
        let weekday = Weekday::Friday;
        obs.story_facts = Some(StoryFacts {
            weekday: Some(weekday),
            ..Default::default()
        });
        obs.time_of_day = Some(TimeOfDay::Night);
        assert!(project(&obs).is_null());
        obs.game_clock = Some(GameClock {
            weekday,
            hour: 23,
            minute: 59,
        });
        for missing in [None, Some(0), Some(4), Some(128)] {
            obs.story_facts.as_mut().unwrap().pokegear_flags = missing;
            assert!(project(&obs).is_null());
        }
        obs.story_facts.as_mut().unwrap().pokegear_flags = Some(POKEGEAR_CLOCK);
        assert_eq!(project(&obs)["minute_ticks_to_midnight"], 1);
        assert_eq!(project(&obs)["minute_ticks_to_period_change"], 241);
        obs.unknown
            .insert("story_facts.weekday".into(), "changed".into());
        assert!(project(&obs).is_null());
        obs.unknown.clear();
        obs.story_facts.as_mut().unwrap().weekday = Some(Weekday::Saturday);
        assert!(project(&obs).is_null());
        obs.story_facts.as_mut().unwrap().weekday = Some(weekday);
        for (hour, minute) in [(24, 0), (12, 60), (11, 45)] {
            obs.game_clock = Some(GameClock {
                weekday,
                hour,
                minute,
            });
            assert!(project(&obs).is_null());
        }
        obs.game_clock = Some(GameClock {
            weekday,
            hour: 3,
            minute: 59,
        });
        assert_eq!(project(&obs)["minute_ticks_to_period_change"], 1);
        obs.game_id = Game::Yellow.id().into();
        assert!(project(&obs).is_null());
    }
}
