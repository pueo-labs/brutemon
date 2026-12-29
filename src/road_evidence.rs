//! Passive Crystal C23 measurements. They never authorize input or recovery.
use crate::{
    errand,
    game::{Game, methods::species_name},
    hunt::{MenuMove, flee_menu},
    observation::{BattleKind, ItemCount, Moves, Observation, SCHEMA_VERSION, Scene, Travel},
    protocol::Segment,
    routine::A,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

#[derive(Debug, Serialize)]
pub struct LeadReading {
    pub frame: u64,
    pub species: &'static str,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub status: u8,
    pub moves: Moves,
}

impl LeadReading {
    fn read(o: &Observation) -> Option<Self> {
        let lead = o.party.as_ref()?.first()?;
        if o.unknown.contains_key("party") || lead.egg || lead.hp > lead.max_hp || lead.max_hp == 0
        {
            return None;
        }
        Some(Self {
            frame: o.frame,
            species: species_name(lead.species_index),
            level: lead.level,
            hp: lead.hp,
            max_hp: lead.max_hp,
            status: lead.status,
            moves: lead.moves.clone(),
        })
    }
}

/// Count battles with an observed command menu between overworld samples.
/// One trainer sending out several Pokemon still counts as one encounter.
#[derive(Debug, Default, Serialize)]
pub struct Encounters {
    pub wild: u64,
    pub trainer: u64,
    /// An A tap with the RUN cursor visible. This does not establish escape.
    pub run_taps: u64,
    pub repeated_run_taps: u64,
    pub wild_species: BTreeSet<&'static str>,
    pub trainer_species: BTreeSet<&'static str>,
}

#[derive(Debug, Default, Serialize)]
pub struct RoadEvidence {
    pub route_26_rest: Option<LeadReading>,
    pub entrance: Option<LeadReading>,
    pub before_rival: Option<LeadReading>,
    pub after_rival: Option<LeadReading>,
    pub healed_indigo: Option<LeadReading>,
    pub route_26: Encounters,
    pub cave: Encounters,
    /// Positive counts are net gains, negative counts net losses from the
    /// Route 26 house to the rival exit. None if either item pocket is unclear.
    pub item_changes: Option<BTreeMap<u8, i16>>,
    pub last_observed_foe: Option<&'static str>,
    pub last_observed_foe_level: Option<u8>,
    pub last_observed_kind: Option<BattleKind>,
    pub last_observed_foe_frame: Option<u64>,
    /// Last sample of the route, including travel after the final battle.
    pub last_observed_frame: Option<u64>,
    /// Once observations go backwards do not combine separate timelines.
    pub interrupted: bool,
}

/// A failed approach has no RunReport. Keep its measurements available
/// without changing the error text or treating a stop as a cleared milestone.
#[derive(Debug)]
pub struct RoadStop {
    pub evidence: RoadEvidence,
    pub(crate) cause: Box<dyn Error + Send + Sync>,
}

impl fmt::Display for RoadStop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.cause.fmt(f)
    }
}
impl Error for RoadStop {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.cause.as_ref())
    }
}

fn items(o: &Observation) -> Option<BTreeMap<u8, i16>> {
    if o.unknown.contains_key("pockets") || o.unknown.contains_key("pockets.items") {
        return None;
    }
    let mut result = BTreeMap::new();
    for &ItemCount { item, count } in o.pockets.as_ref()?.items.as_ref()? {
        if item == 0
            || item == 255
            || !(1..=99).contains(&count)
            || result.insert(item, i16::from(count)).is_some()
        {
            return None;
        }
    }
    Some(result)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Area {
    Route26,
    Cave,
}

#[derive(Default)]
pub(crate) struct Tracker {
    pub(crate) evidence: RoadEvidence,
    inventory: Option<BTreeMap<u8, i16>>,
    in_battle: bool,
    run_cursor: Option<Area>,
    tapped: bool,
}

impl Tracker {
    fn encounters(&mut self, area: Area) -> &mut Encounters {
        match area {
            Area::Route26 => &mut self.evidence.route_26,
            Area::Cave => &mut self.evidence.cave,
        }
    }

    pub(crate) fn interrupt(&mut self) {
        self.evidence.interrupted = true;
    }

    pub(crate) fn observe(&mut self, segments: &[Segment], o: &Observation) {
        if self.evidence.interrupted {
            return;
        }
        if o.game_id != Game::Crystal.id()
            || o.schema_version != SCHEMA_VERSION
            || self
                .evidence
                .last_observed_frame
                .is_some_and(|f| o.frame <= f)
        {
            self.interrupt();
            return;
        }
        self.evidence.last_observed_frame = Some(o.frame);
        if let Some(area) = self.run_cursor.take()
            && segments == errand::press(A)
        {
            let repeated = self.tapped;
            let report = self.encounters(area);
            report.run_taps += 1;
            report.repeated_run_taps += u64::from(repeated);
            self.tapped = true;
        }
        if o.unknown.contains_key("battle") {
            return;
        }
        let standing = o.scene == Scene::Overworld && o.battle.is_none() && o.menu.is_none();
        if standing {
            self.in_battle = false;
            self.tapped = false;
        }
        let Some(loc) = o
            .location
            .as_ref()
            .filter(|_| !o.unknown.contains_key("location"))
        else {
            return;
        };
        let Some(group) = loc.map_group else {
            return;
        };
        let map = (group, loc.map_id);
        if o.scene == Scene::Battle
            && let Some(b) = &o.battle
        {
            let area = match map {
                (24, 1) => Area::Route26,
                (3, 91) => Area::Cave,
                _ => return,
            };
            // Crystal sets the battle kind before replacing the previous
            // opponent's memory. Wait for a live foe at a command prompt.
            let cursor = flee_menu(o.menu.as_ref().map(|m| m.cursor_line.as_str()));
            if o.unknown.contains_key("menu")
                || matches!(cursor, MenuMove::Advance)
                || !(1..=251).contains(&b.opponent.species_index)
                || !(1..=100).contains(&b.opponent.level)
                || !(1..=b.opponent.max_hp).contains(&b.opponent.hp)
                || b.opponent.egg
            {
                return;
            }
            let foe = species_name(b.opponent.species_index);
            let first = !self.in_battle;
            self.in_battle = true;
            self.evidence.last_observed_foe = Some(foe);
            self.evidence.last_observed_foe_level = Some(b.opponent.level);
            self.evidence.last_observed_kind = Some(b.kind);
            self.evidence.last_observed_foe_frame = Some(o.frame);
            match b.kind {
                BattleKind::Wild => {
                    let report = self.encounters(area);
                    report.wild += u64::from(first);
                    report.wild_species.insert(foe);
                    if matches!(cursor, MenuMove::Confirm) {
                        self.run_cursor = Some(area);
                    }
                }
                BattleKind::Trainer => {
                    let report = self.encounters(area);
                    report.trainer += u64::from(first);
                    report.trainer_species.insert(foe);
                }
            }
        }
        if !standing || o.travel != Some(Travel::OnFoot) {
            return;
        }
        match (map, loc.x, loc.y) {
            ((24, 10), 2, 4) if crate::rod::fully_healed(o) => {
                self.evidence.route_26_rest = LeadReading::read(o);
                self.inventory = items(o);
            }
            ((3, 91), 9, 67) if self.evidence.entrance.is_none() => {
                self.evidence.entrance = LeadReading::read(o)
            }
            ((3, 91), 13, 9) => self.evidence.before_rival = LeadReading::read(o),
            ((3, 91), 13, 8)
                if self.evidence.cave.trainer > 0 && self.evidence.after_rival.is_none() =>
            {
                self.evidence.after_rival = LeadReading::read(o);
                self.evidence.item_changes =
                    self.inventory
                        .as_ref()
                        .zip(items(o))
                        .map(|(before, mut after)| {
                            for (&item, &count) in before {
                                *after.entry(item).or_default() -= count;
                            }
                            after.retain(|_, delta| *delta != 0);
                            after
                        });
            }
            _ => {}
        }
    }

    pub(crate) fn finish(mut self, indigo: Option<&Observation>) -> RoadEvidence {
        // A tile at the nurse is insufficient. Only the verified C23
        // endpoint returned by the route controller proves healing.
        if !self.evidence.interrupted
            && let Some(o) = indigo
            && crate::league::supported_start(o, true)
        {
            self.evidence.healed_indigo = LeadReading::read(o);
        }
        self.evidence
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        observation::ItemCount,
        story::Pockets,
        testkit::{battle, mon, overworld},
    };

    fn sample(frame: u64, site: (u8, u8, u8, u8)) -> Observation {
        let (group, id, x, y) = site;
        let mut lead = mon(154, [0x88; 2], 20);
        lead.level = 57;
        let mut o = overworld(vec![lead], 0);
        o.game_id = Game::Crystal.id().into();
        o.travel = Some(Travel::OnFoot);
        let loc = o.location.as_mut().unwrap();
        loc.map_group = Some(group);
        loc.map_id = id;
        loc.x = x;
        loc.y = y;
        o.frame = frame;
        o.pockets = Some(Pockets {
            items: Some(vec![ItemCount { item: 18, count: 3 }]),
            ..Default::default()
        });
        o
    }

    #[test]
    fn lead_samples_and_pocket_changes_follow_the_actual_route() {
        let mut t = Tracker::default();
        t.observe(&[], &sample(1, (24, 10, 2, 4)));
        t.observe(&[], &sample(2, (3, 91, 9, 67)));
        t.observe(&[], &sample(3, (3, 90, 13, 9)));
        assert!(t.evidence.before_rival.is_none());
        let mut o = sample(4, (3, 91, 13, 9));
        let lead = &mut o.party.as_mut().unwrap()[0];
        lead.hp = 3;
        lead.moves.pp[0] = 0;
        t.observe(&[], &o);
        t.observe(&[], &sample(5, (3, 91, 13, 8)));
        assert!(t.evidence.after_rival.is_none());
        let mut rival = battle(
            &sample(6, (3, 91, 13, 8)),
            mon(42, [0; 2], 20),
            &["\u{25b6}FIGHT PKMN"],
        );
        rival.battle.as_mut().unwrap().kind = BattleKind::Trainer;
        t.observe(&[], &rival);
        let mut after = sample(7, (3, 91, 13, 8));
        after.pockets.as_mut().unwrap().items = Some(vec![
            ItemCount { item: 18, count: 1 },
            ItemCount { item: 20, count: 2 },
        ]);
        t.observe(&[], &after);
        t.observe(&[], &sample(8, (16, 2, 3, 9)));
        let report = t.finish(None);
        assert_eq!(report.entrance.unwrap().frame, 2);
        let lead = report.before_rival.unwrap();
        assert_eq!((lead.hp, lead.level, lead.moves.pp[0]), (3, 57, 0));
        assert_eq!(report.after_rival.unwrap().frame, 7);
        assert_eq!(
            report.item_changes,
            Some(BTreeMap::from([(18, -2), (20, 2)]))
        );
        assert!(report.healed_indigo.is_none());
    }

    #[test]
    fn unread_or_duplicate_items_are_not_counted_as_spent() {
        let mut sample = sample(1, (24, 10, 2, 4));
        sample.unknown.insert("pockets.items".into(), "torn".into());
        assert!(items(&sample).is_none());
        sample.unknown.clear();
        sample
            .pockets
            .as_mut()
            .unwrap()
            .items
            .as_mut()
            .unwrap()
            .push(ItemCount { item: 18, count: 2 });
        assert!(items(&sample).is_none());
        sample.pockets = None;
        assert!(items(&sample).is_none());
    }

    #[test]
    fn battle_transitions_and_new_opponents_do_not_inflate_encounters() {
        let mut t = Tracker::default();
        let mut o = battle(
            &sample(1, (3, 91, 13, 8)),
            mon(42, [0; 2], 20),
            &["PACK  \u{25b6}RUN"],
        );
        t.observe(&[], &o);
        o.frame += 16;
        t.observe(&errand::press(A), &o);
        o.frame += 16;
        o.scene = Scene::Unknown;
        t.observe(&errand::press(A), &o);
        assert_eq!(t.evidence.cave.run_taps, 2);
        assert_eq!(t.evidence.cave.repeated_run_taps, 1);
        o.frame += 16;
        o.scene = Scene::Battle;
        t.observe(&[], &o);
        assert_eq!(t.evidence.cave.wild, 1);
        t.observe(&[], &sample(50, (3, 91, 13, 8)));
        o.frame = 51;
        let trainer = o.battle.as_mut().unwrap();
        trainer.kind = BattleKind::Trainer;
        trainer.opponent.species_index = 92;
        t.observe(&[], &o);
        o.frame = 67;
        o.battle.as_mut().unwrap().opponent.species_index = 93;
        t.observe(&errand::press(A), &o);
        assert_eq!(t.evidence.cave.trainer, 1);
        assert_eq!(t.evidence.cave.trainer_species.len(), 2);
        assert_eq!(t.evidence.cave.run_taps, 2);
        assert_eq!(t.evidence.last_observed_foe, Some(species_name(93)));
        t.observe(&[], &sample(68, (24, 1, 1, 2)));
        let mut wild = battle(
            &sample(69, (24, 1, 1, 2)),
            mon(42, [0; 2], 20),
            &["\u{25b6}FIGHT PKMN"],
        );
        wild.unknown.insert("battle".into(), "transition".into());
        t.observe(&[], &wild);
        assert_eq!(t.evidence.route_26.wild, 0);
        wild.unknown.clear();
        wild.frame += 1;
        t.observe(&[], &wild);
        assert_eq!(t.evidence.route_26.wild, 1);
    }

    #[test]
    fn trainer_intro_does_not_inherit_the_previous_wild_foe() {
        let mut t = Tracker::default();
        let cave = (3, 91, 13, 8);
        let menu = ["\u{25b6}FIGHT PKMN"];
        let rhyhorn = mon(111, [0; 2], 20);
        t.observe(&[], &battle(&sample(1, cave), rhyhorn.clone(), &menu));
        t.observe(&[], &sample(2, cave));
        let mut intro = battle(&sample(3, cave), rhyhorn, &[]);
        intro.battle.as_mut().unwrap().kind = BattleKind::Trainer;
        t.observe(&[], &intro);
        let mut active = battle(&sample(4, cave), mon(215, [0; 2], 20), &menu);
        active.battle.as_mut().unwrap().kind = BattleKind::Trainer;
        active.unknown.insert("menu".into(), "transition".into());
        t.observe(&[], &active);
        assert_eq!(t.evidence.last_observed_foe_frame, Some(1));
        assert!(t.evidence.cave.trainer_species.is_empty());
        active.frame = 5;
        active.unknown.clear();
        t.observe(&[], &active);
        active.frame = 6;
        active.battle.as_mut().unwrap().opponent.hp = 0;
        t.observe(&[], &active);
        t.observe(&[], &sample(7, cave));
        let report = t.finish(None);
        assert_eq!(report.cave.wild_species, BTreeSet::from(["Rhyhorn"]));
        assert_eq!(report.cave.trainer_species, BTreeSet::from(["Sneasel"]));
        assert_eq!(report.last_observed_foe, Some("Sneasel"));
        assert_eq!(report.last_observed_foe_frame, Some(5));
        assert_eq!(report.last_observed_frame, Some(7));
    }

    #[test]
    fn stale_duplicate_or_non_crystal_frames_stop_measurement() {
        for mut invalid in [
            sample(5, (3, 91, 13, 9)),
            sample(3, (3, 91, 13, 9)),
            sample(6, (3, 91, 13, 9)),
        ] {
            if invalid.frame > 5 {
                invalid.game_id = Game::Yellow.id().into();
            }
            let mut t = Tracker::default();
            t.observe(&[], &sample(5, (3, 91, 9, 67)));
            t.observe(&[], &invalid);
            t.observe(&[], &sample(7, (3, 91, 13, 9)));
            assert!(t.evidence.interrupted);
            assert!(t.evidence.before_rival.is_none());
            assert_eq!(t.evidence.last_observed_frame, Some(5));
        }
    }
}
