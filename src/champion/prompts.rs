//! Passive samples at verified trainer command menus. No extra frames or inputs.
use super::{compatible, room};
use crate::{
    game::{Game, methods::species_name, move_data},
    observation::{BattleKind, Observation, Pokemon, Scene},
    protocol::Segment,
    routine::Driver,
};
use serde::Serialize;

const LIMIT: usize = 96;

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Combatant {
    species: &'static str,
    level: u8,
    hp: u16,
    max_hp: u16,
    status: u8,
}

impl Combatant {
    fn read(p: &Pokemon) -> Option<Self> {
        if p.egg
            || matches!(
                crate::story::decode_gen2_status(p.status),
                crate::story::StatusCondition::Other(_)
            )
            || !(1..=251).contains(&p.species_index)
            || !(1..=100).contains(&p.level)
            || p.hp == 0
            || p.hp > p.max_hp
        {
            return None;
        }
        Some(Self {
            species: species_name(p.species_index),
            level: p.level,
            hp: p.hp,
            max_hp: p.max_hp,
            status: p.status,
        })
    }
}

#[derive(Debug, Serialize)]
struct Prompt {
    frame: u64,
    foe: Combatant,
    active: Combatant,
    moves: [u8; 4],
    pp: [u8; 4],
}

impl Prompt {
    fn read(o: &Observation, id: u8) -> Option<Self> {
        if !room(o, id)
            || o.scene != Scene::Battle
            || o.unknown.keys().any(|k| {
                matches!(
                    k.split(['.', '[']).next(),
                    Some("battle" | "scene" | "location" | "screen_text" | "menu")
                )
            })
            || !crate::routine::crystal_command_row(o)
        {
            return None;
        }
        let b = o.battle.as_ref()?;
        if b.kind != BattleKind::Trainer {
            return None;
        }
        let m = &b.player.moves;
        let mut slots = 0;
        for (i, id) in m.ids.iter().copied().enumerate() {
            if id == 0 && m.pp[i] == 0 {
                continue;
            }
            let mv = move_data(Game::Crystal, id)?;
            if id == 0
                || i != slots
                || m.ids[..i].contains(&id)
                || m.pp[i] > mv.pp + 3 * (mv.pp / 5).min(7)
            {
                return None;
            }
            slots += 1;
        }
        if slots == 0 {
            return None;
        }
        Some(Self {
            frame: o.frame,
            foe: Combatant::read(&b.opponent)?,
            active: Combatant::read(&b.player)?,
            moves: m.ids,
            pp: m.pp,
        })
    }

    fn same_state(&self, other: &Self) -> bool {
        self.foe == other.foe
            && self.active == other.active
            && self.moves == other.moves
            && self.pp == other.pp
    }
}

#[derive(Default, Serialize)]
pub(super) struct Trace {
    samples: Vec<Prompt>,
    interrupted: bool,
    truncated: bool,
    #[serde(skip)]
    last: Option<u64>,
}

impl Trace {
    pub(super) fn observe(&mut self, o: &Observation, id: u8) {
        if self.interrupted || self.truncated {
            return;
        }
        if !compatible(o) || self.last.is_some_and(|last| o.frame <= last) {
            self.interrupted = true;
            return;
        }
        self.last = Some(o.frame);
        if let Some(sample) = Prompt::read(o, id)
            && !self.samples.last().is_some_and(|p| p.same_state(&sample))
        {
            if self.samples.len() == LIMIT {
                self.truncated = true;
            } else {
                self.samples.push(sample);
            }
        }
    }
}

pub(super) struct Observed<'a, D> {
    pub driver: &'a mut D,
    pub trace: Option<&'a mut Trace>,
    pub room: u8,
}
impl<D: Driver> Driver for Observed<'_, D> {
    fn run(&mut self, s: &[Segment]) -> crate::Result<Observation> {
        let o = self.driver.run(s)?;
        if let Some(trace) = self.trace.as_mut() {
            trace.observe(&o, self.room);
        }
        Ok(o)
    }
    fn frames(&self) -> u64 {
        self.driver.frames()
    }
    fn sampled(&self) -> &[u8] {
        self.driver.sampled()
    }
    fn flee_below_percent(&self) -> u8 {
        self.driver.flee_below_percent()
    }
    fn wild_flee_threshold(&self, o: &Observation) -> u8 {
        self.driver.wild_flee_threshold(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{battle, mon, overworld};

    fn menu(frame: u64) -> Observation {
        let mut o = overworld(vec![mon(154, [1, 2], 20)], 0);
        o.frame = frame;
        o.game_id = Game::Crystal.id().into();
        let loc = o.location.as_mut().unwrap();
        loc.map_group = Some(16);
        loc.map_id = 3;
        let mut o = battle(&o, mon(178, [1, 1], 20), &["\u{25b6}FIGHT PKMN"]);
        let b = o.battle.as_mut().unwrap();
        b.kind = BattleKind::Trainer;
        b.player.nickname = Some("Private".into());
        o
    }

    #[test]
    fn samples_only_changed_command_views_and_never_labels_them_as_attacks() {
        let mut t = Trace::default();
        let mut o = menu(1);
        t.observe(&o, 3);
        o.frame += 1;
        t.observe(&o, 3);
        o.frame += 1;
        o.battle.as_mut().unwrap().player.moves.pp[0] -= 1;
        t.observe(&o, 3);
        o.frame += 1;
        o.battle.as_mut().unwrap().opponent = mon(124, [4, 5], 20);
        t.observe(&o, 3);
        assert_eq!(
            t.samples.iter().map(|p| p.frame).collect::<Vec<_>>(),
            [1, 3, 4]
        );
        assert_eq!(t.samples[1].pp[0], 34);
        assert!(!serde_json::to_string(&t).unwrap().contains("Private"));
        t.observe(&o, 3);
        assert!(t.interrupted);
        t.observe(&menu(6), 3);
        assert_eq!(t.samples.len(), 3);
    }

    #[test]
    fn stale_or_unread_combatants_are_not_reported() {
        for field in [
            "battle.player",
            "battle[0]",
            "location",
            "scene",
            "menu.cursor_line",
            "screen_text",
        ] {
            let mut o = menu(1);
            o.unknown.insert(field.into(), "transition".into());
            assert!(Prompt::read(&o, 3).is_none());
        }
        let mut o = menu(1);
        assert!(Prompt::read(&o, 4).is_none());
        o.battle.as_mut().unwrap().player.moves.pp[0] = 63;
        assert!(Prompt::read(&o, 3).is_none());
        let mut o = menu(1);
        o.menu = None;
        assert!(Prompt::read(&o, 3).is_none());
        let mut o = menu(1);
        o.battle.as_mut().unwrap().opponent.hp = 0;
        assert!(Prompt::read(&o, 3).is_none());
    }

    #[test]
    fn complete_command_rows_exclude_party_names_and_move_lists() {
        let mut o = menu(1);
        for line in [
            "\u{25b6}FIGHT PKMN",
            "FIGHT\u{25b6}PKMN",
            "\u{25b6}PACK RUN",
            "PACK \u{25b6}RUN",
        ] {
            o.menu.as_mut().unwrap().cursor_line = line.into();
            assert!(Prompt::read(&o, 3).is_some());
        }
        for text in ["Which PKMN?", "CANCEL", "TYPE/"] {
            o.screen_text = Some(vec![text.into()]);
            assert!(Prompt::read(&o, 3).is_none());
        }
        let mut o = menu(1);
        o.menu.as_mut().unwrap().cursor_line = "\u{25b6}RUNNER 60/70".into();
        assert!(Prompt::read(&o, 3).is_none());
        let mut o = menu(1);
        o.battle.as_mut().unwrap().opponent.status = 0xff;
        assert!(Prompt::read(&o, 3).is_none());
    }

    #[test]
    fn long_battles_expose_truncation_without_growing_the_report() {
        let mut t = Trace::default();
        for i in 0..=LIMIT {
            let mut o = menu(i as u64);
            o.battle.as_mut().unwrap().opponent.hp -= (i % 2) as u16;
            t.observe(&o, 3);
        }
        assert_eq!(t.samples.len(), LIMIT);
        assert!(t.truncated);
        assert!(!t.interrupted);
    }
}
