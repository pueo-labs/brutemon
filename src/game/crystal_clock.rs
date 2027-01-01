//! Crystal 1.1 game-local time. No host time, save footer or guessed
//! calendar date enters this reader. See docs/game-time.md for sources.
use super::{
    crystal_facts::{CUR_DAY_ADDR, POKEGEAR_FLAGS_ADDR},
    observe::Snapshot,
};
use crate::{
    observation::{GameClock, TimeOfDay},
    story::Weekday,
};

const OBTAINED: u8 = 1 << 7;
const START_DAY: u16 = 0xd4b6;
const START_HOUR: u16 = 0xd4b7;
const START_MINUTE: u16 = 0xd4b8;
const START_SECOND: u16 = 0xd4b9;
const RTC_HIGH: u16 = 0xff8d;
const RTC_LOW: u16 = 0xff8e;
const RTC_HOUR: u16 = 0xff8f;
const RTC_MINUTE: u16 = 0xff90;
const RTC_SECOND: u16 = 0xff91;
const HOUR: u16 = 0xff94;
const MINUTE: u16 = 0xff96;
const SECOND: u16 = 0xff98;

fn seconds(h: u8, m: u8, s: u8) -> Option<u32> {
    (h < 24 && m < 60 && s < 60).then(|| u32::from(h) * 3600 + u32::from(m) * 60 + u32::from(s))
}

/// Reconcile the normalized RTC with the player's in-game offset. Reject
/// carry, halt, a pending 140-day normalization or a torn clock update.
fn read(m: &Snapshot) -> Option<GameClock> {
    let gear = super::crystal_facts::POKEGEAR_CLOCK;
    if m.byte(POKEGEAR_FLAGS_ADDR) & gear != gear || m.byte(RTC_HIGH) != 0 || m.byte(RTC_LOW) >= 140
    {
        return None;
    }
    let rtc = seconds(m.byte(RTC_HOUR), m.byte(RTC_MINUTE), m.byte(RTC_SECOND))?;
    let offset = seconds(
        m.byte(START_HOUR),
        m.byte(START_MINUTE),
        m.byte(START_SECOND),
    )?;
    let day = m
        .byte(START_DAY)
        .wrapping_add(m.byte(RTC_LOW))
        .wrapping_add(u8::from(rtc + offset >= 86_400));
    let hour = m.byte(HOUR);
    let minute = m.byte(MINUTE);
    if day != m.byte(CUR_DAY_ADDR)
        || seconds(hour, minute, m.byte(SECOND))? != (rtc + offset) % 86_400
    {
        return None;
    }
    Some(GameClock {
        weekday: Weekday::from_crystal_byte(day % 7)?,
        hour,
        minute,
    })
}

pub(super) fn weekday(memory: &Snapshot) -> Option<Weekday> {
    if memory.byte(POKEGEAR_FLAGS_ADDR) & OBTAINED == 0 {
        // Legacy story observations can carry only a normalized day. Never
        // expand those into an hour or a usable event window.
        Weekday::from_crystal_byte(memory.byte(CUR_DAY_ADDR))
    } else {
        read(memory).map(|clock| clock.weekday)
    }
}

pub(super) fn paired(
    previous: &Snapshot,
    current: &Snapshot,
    phase: Option<TimeOfDay>,
) -> Option<GameClock> {
    let a = read(previous)?;
    let b = read(current)?;
    // Adjacent frames cannot straddle a clock edit. A one-second tick
    // within the displayed minute is fine. A new minute must settle.
    (previous.slice(START_DAY, 4) == current.slice(START_DAY, 4)
        && previous.byte(CUR_DAY_ADDR) == current.byte(CUR_DAY_ADDR)
        && matches!(
            current.byte(SECOND).checked_sub(previous.byte(SECOND)),
            Some(0 | 1)
        )
        && a == b
        && Some(b.crystal_period()?) == phase)
        .then_some(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::crystal_facts::POKEGEAR_PHONE_CARD;
    use crate::game::observe::{HRAM_START, SNAPSHOT_BYTES, WRAM_BYTES, WRAM_START};

    fn at(day: u8, hour: u8, minute: u8, second: u8, edits: &[(u16, u8)]) -> Snapshot {
        let mut data = vec![0; SNAPSHOT_BYTES];
        for &(addr, value) in [
            (POKEGEAR_FLAGS_ADDR, OBTAINED | POKEGEAR_PHONE_CARD),
            (CUR_DAY_ADDR, day),
            (RTC_LOW, day),
            (RTC_HOUR, hour),
            (HOUR, hour),
            (RTC_MINUTE, minute),
            (MINUTE, minute),
            (RTC_SECOND, second),
            (SECOND, second),
        ]
        .iter()
        .chain(edits)
        {
            let off = if addr >= HRAM_START {
                WRAM_BYTES + usize::from(addr - HRAM_START)
            } else {
                usize::from(addr - WRAM_START)
            };
            data[off] = value;
        }
        Snapshot::new(data).unwrap()
    }

    #[test]
    fn later_weeks_need_a_coherent_running_clock() {
        let phase = Some(TimeOfDay::Day);
        let now = at(9, 12, 4, 37, &[]);
        let later = at(9, 12, 4, 38, &[]);
        let clock = paired(&now, &later, phase).unwrap();
        assert_eq!(
            (clock.weekday, clock.hour, clock.minute),
            (Weekday::Tuesday, 12, 4)
        );
        assert_eq!(
            super::super::crystal_facts::read_story_facts(&now, &later).weekday,
            Some(Weekday::Tuesday)
        );
        assert_eq!(paired(&later, &now, phase), None);
        assert_eq!(paired(&now, &at(9, 12, 4, 57, &[]), phase), None);
        let shifted = at(9, 12, 4, 37, &[(START_HOUR, 1), (RTC_HOUR, 11)]);
        assert_eq!(paired(&now, &shifted, phase), None);
        assert_eq!(paired(&now, &later, None), None);
        assert_eq!(paired(&now, &later, Some(TimeOfDay::Night)), None);
        for bad in [
            (RTC_HIGH, 0x40),
            (RTC_HIGH, 0x80),
            (RTC_LOW, 140),
            (RTC_LOW, 10),
            (POKEGEAR_FLAGS_ADDR, 0),
            (START_MINUTE, 60),
            (RTC_MINUTE, 60),
            (HOUR, 24),
            (MINUTE, 60),
            (SECOND, 90),
            (RTC_SECOND, 38),
            (START_DAY, 1),
            (START_HOUR, 1),
        ] {
            let stale = at(9, 12, 4, 37, &[bad]);
            assert_eq!(paired(&stale, &stale, phase), None, "{bad:?}");
            assert_eq!(paired(&now, &stale, phase), None);
        }
        assert_eq!(paired(&now, &at(16, 12, 4, 37, &[]), phase), None);
        assert_eq!(paired(&now, &at(9, 12, 5, 0, &[]), phase), None);
    }

    #[test]
    fn midnight_and_phase_changes_need_two_fresh_samples() {
        let before = at(6, 23, 59, 59, &[]);
        let after = at(7, 0, 0, 0, &[]);
        let night = Some(TimeOfDay::Night);
        assert_eq!(paired(&before, &after, night), None);
        assert_eq!(
            paired(&after, &after, night).unwrap().weekday,
            Weekday::Sunday
        );
        // The RTC can still say Saturday after the player's clock rolls over.
        let carry = at(
            6,
            23,
            59,
            58,
            &[
                (START_SECOND, 2),
                (HOUR, 0),
                (MINUTE, 0),
                (SECOND, 0),
                (CUR_DAY_ADDR, 7),
            ],
        );
        assert_eq!(paired(&carry, &carry, night), paired(&after, &after, night));
        for (hour, expected) in [
            (3, TimeOfDay::Night),
            (4, TimeOfDay::Morning),
            (9, TimeOfDay::Morning),
            (10, TimeOfDay::Day),
            (17, TimeOfDay::Day),
            (18, TimeOfDay::Night),
        ] {
            let m = at(139, hour, 0, 0, &[]);
            assert_eq!(
                paired(&m, &m, Some(expected)).unwrap().weekday,
                Weekday::Saturday
            );
        }
    }
}
