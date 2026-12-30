//! Passive Crystal C23 measurements. They never authorize input or recovery.
mod costs;
use crate::{
    errand,
    game::{Game, methods::species_name},
    hunt::{MenuMove, flee_menu},
    observation::{BattleKind, ItemCount, Moves, Observation, SCHEMA_VERSION, Scene, Travel},
    protocol::Segment,
    routine::A,
};
pub use costs::{LeadChange, Leg, Legs, MoveChange};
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
    // Used for comparison only. Do not expose party fingerprints or bag contents.
    #[serde(skip)]
    identity: Option<(u8, crate::game::Dvs)>,
    #[serde(skip)]
    inventory: Option<BTreeMap<u8, i16>>,
}

// A populated field can still have an unread child. Match whole path
// components so an unread ball pocket does not hide readable item counts.
fn unread(o: &Observation, path: &str) -> bool {
    o.unknown.keys().any(|key| {
        key == path
            || key
                .strip_prefix(path)
                .is_some_and(|tail| tail.starts_with(['.', '[']))
    })
}

fn reliable_context(o: &Observation) -> bool {
    !["battle", "scene", "location", "menu"]
        .iter()
        .any(|field| unread(o, field))
}

impl LeadReading {
    fn read(o: &Observation) -> Option<Self> {
        let party = o.party.as_ref()?;
        let lead = party.first()?;
        if unread(o, "party")
            || party.len() > 6
            || lead.egg
            || !(1..=251).contains(&lead.species_index)
            || !(1..=100).contains(&lead.level)
            || lead.hp > lead.max_hp
            || lead.max_hp == 0
            || lead
                .moves
                .ids
                .iter()
                .zip(lead.moves.pp)
                .any(|(&id, pp)| id > 251 || pp > 63 || (id == 0 && pp != 0))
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
            identity: (!party[1..]
                .iter()
                .any(|p| !p.egg && p.species_index == lead.species_index && p.dvs == lead.dvs))
            .then_some((lead.species_index, lead.dvs)),
            inventory: items(o),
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
    pub legs: Option<Box<Legs>>,
    pub route_26_rest: Option<LeadReading>,
    pub gate_arrival: Option<LeadReading>,
    pub second_rest: Option<LeadReading>,
    pub gate_return: Option<LeadReading>,
    pub rival_readiness: Option<Box<crate::road_readiness::Readiness>>,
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
    if o.unknown.contains_key("pockets") || unread(o, "pockets.items") {
        return None;
    }
    let mut result = BTreeMap::new();
    let pocket = o.pockets.as_ref()?.items.as_ref()?;
    if pocket.len() > crate::game::crystal_facts::MAX_ITEMS {
        return None;
    }
    for &ItemCount { item, count } in pocket {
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
        self.evidence.rival_readiness = None;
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
        if !reliable_context(o) {
            return;
        }
        let standing = o.scene == Scene::Overworld && o.battle.is_none() && o.menu.is_none();
        if standing {
            self.in_battle = false;
            self.tapped = false;
        }
        let Some(loc) = o.location.as_ref() else {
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
            if unread(o, "screen_text")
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
        if !standing || unread(o, "travel") || o.travel != Some(Travel::OnFoot) {
            return;
        }
        match (map, loc.x, loc.y) {
            ((24, 10), 2, 4) if crate::rod::fully_healed(o) => {
                if self.evidence.gate_arrival.is_none() {
                    self.evidence.route_26_rest = LeadReading::read(o);
                    self.inventory = items(o);
                } else if self.evidence.gate_return.is_none() {
                    self.evidence.second_rest = LeadReading::read(o);
                }
            }
            ((24, 1), 7, 6) if self.evidence.entrance.is_none() => {
                if self.evidence.second_rest.is_some() {
                    self.evidence.gate_return = LeadReading::read(o);
                } else if self.evidence.gate_arrival.is_none() {
                    self.evidence.gate_arrival = LeadReading::read(o);
                }
            }
            ((3, 91), 9, 67) if self.evidence.entrance.is_none() => {
                self.evidence.entrance = LeadReading::read(o)
            }
            ((3, 91), 13, 9) => {
                self.evidence.before_rival = LeadReading::read(o);
                self.evidence.rival_readiness = self
                    .evidence
                    .before_rival
                    .as_ref()
                    .and_then(|_| crate::road_readiness::assess(o))
                    .map(Box::new);
            }
            ((3, 91), 13, 8)
                if self.evidence.cave.trainer > 0 && self.evidence.after_rival.is_none() =>
            {
                self.evidence.after_rival = LeadReading::read(o);
                self.evidence.item_changes =
                    costs::item_changes(self.inventory.as_ref(), items(o).as_ref());
            }
            _ => {}
        }
    }

    pub(crate) fn finish(mut self, indigo: Option<&Observation>) -> RoadEvidence {
        // A tile at the nurse is insufficient. Only the verified C23
        // endpoint returned by the route controller proves healing.
        if !self.evidence.interrupted
            && let Some(o) = indigo
            && self.evidence.last_observed_frame == Some(o.frame)
            && reliable_context(o)
            && !unread(o, "travel")
            && !o.unknown.contains_key("pockets")
            && !unread(o, "pockets.tm_hms")
            && crate::league::supported_start(o, true)
        {
            self.evidence.healed_indigo = LeadReading::read(o);
        }
        self.evidence.legs = Legs::read(&self.evidence);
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
    fn rest_detour_preserves_the_first_house_and_counts_the_round_trip_once() {
        let mut t = Tracker::default();
        t.observe(&[], &sample(5, (24, 10, 2, 4)));
        let mut gate = sample(10, (24, 1, 7, 6));
        gate.party.as_mut().unwrap()[0].hp = 3;
        t.observe(&[], &gate);
        gate.frame = 11;
        t.observe(&[], &gate);
        let mut house = sample(30, (24, 10, 2, 4));
        house.pockets.as_mut().unwrap().items = Some(vec![]);
        t.observe(&[], &house);
        t.observe(&[], &sample(50, (24, 1, 7, 6)));
        t.observe(&[], &sample(55, (3, 91, 9, 67)));
        let r = t.finish(None);
        assert_eq!(r.route_26_rest.unwrap().frame, 5);
        assert_eq!(r.second_rest.unwrap().frame, 30);
        let legs = r.legs.unwrap();
        assert_eq!(legs.route_26.unwrap().frames, 50);
        let detour = legs.rest_detour.unwrap();
        assert_eq!(detour.frames, 40);
        assert_eq!(detour.lead.unwrap().hp_delta, 17);
    }

    #[test]
    fn cave_costs_distinguish_level_gain_exhaustion_and_missing_readings() {
        let mut t = Tracker::default();
        let entrance = sample(10, (3, 91, 9, 67));
        t.observe(&[], &entrance);
        let mut before = sample(70, (3, 91, 13, 9));
        let lead = &mut before.party.as_mut().unwrap()[0];
        lead.moves.pp[0] = 0;
        lead.hp = 5;
        lead.level += 1;
        lead.max_hp += 3;
        before.pockets.as_mut().unwrap().items = Some(vec![]);
        t.observe(&[], &before);
        let report = t.finish(None);
        let json = serde_json::to_value(&report).unwrap();
        assert!(json["entrance"].get("identity").is_none());
        assert!(json["entrance"].get("inventory").is_none());
        let legs = report.legs.unwrap();
        assert!(legs.route_26.is_none() && legs.rival.is_none() && legs.to_indigo.is_none());
        let cave = legs.cave.unwrap();
        assert_eq!(cave.frames, 60);
        assert_eq!(cave.item_changes.unwrap()[&18], -3);
        let lead = cave.lead.unwrap();
        assert_eq!(
            (lead.hp_delta, lead.max_hp_delta, lead.levels_gained),
            (-15, 3, 1)
        );
        let moves = lead.moves.unwrap();
        assert_eq!(moves.len(), 1);
        assert_eq!((moves[0].id, moves[0].pp_delta), (33, -35));
        assert!(moves[0].depleted);
    }

    #[test]
    fn ambiguous_or_changed_leads_leave_independent_measurements_intact() {
        for change in 0..4 {
            let mut t = Tracker::default();
            t.observe(&[], &sample(5, (3, 91, 9, 67)));
            let mut before = sample(11, (3, 91, 13, 9));
            let party = before.party.as_mut().unwrap();
            match change {
                0 => party[0].species_index = 157,
                1 => party[0].dvs = crate::game::Dvs::from_packed([1, 2]),
                2 => party.push(party[0].clone()),
                _ => party[0].level -= 1,
            }
            t.observe(&[], &before);
            let cave = t.finish(None).legs.unwrap().cave.unwrap();
            assert!(cave.lead.is_none());
            assert_eq!(cave.frames, 6);
            assert_eq!(cave.item_changes, Some(BTreeMap::new()));
        }
    }

    #[test]
    fn move_changes_and_unread_pockets_do_not_erase_hp_or_invent_zero_costs() {
        for (id, pp) in [(33, 63), (22, 10)] {
            let mut t = Tracker::default();
            t.observe(&[], &sample(5, (3, 91, 9, 67)));
            let mut before = sample(11, (3, 91, 13, 9));
            let moves = &mut before.party.as_mut().unwrap()[0].moves;
            moves.ids[0] = id;
            moves.pp[0] = pp;
            before
                .unknown
                .insert("pockets.items[0]".into(), "torn".into());
            t.observe(&[], &before);
            let cave = t.finish(None).legs.unwrap().cave.unwrap();
            assert!(cave.item_changes.is_none());
            let lead = cave.lead.unwrap();
            assert!(lead.moves.is_none());
            assert_eq!(lead.hp_delta, 0);
        }
    }

    #[test]
    fn a_rewind_invalidates_even_previously_measurable_legs() {
        let mut t = Tracker::default();
        t.observe(&[], &sample(5, (3, 91, 9, 67)));
        t.observe(&[], &sample(10, (3, 91, 13, 9)));
        t.observe(&[], &sample(8, (3, 91, 13, 9)));
        assert!(t.finish(None).legs.is_none());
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
    fn unread_context_cannot_count_battles_taps_or_milestones() {
        for key in [
            "battle.opponent.hp",
            "scene",
            "location.map_id",
            "menu.cursor_line",
        ] {
            let mut t = Tracker::default();
            let mut o = sample(1, (3, 91, 9, 67));
            o.unknown.insert(key.into(), "torn".into());
            t.observe(&[], &o);
            assert!(t.evidence.entrance.is_none());
            o.frame += 1;
            t.observe(
                &[],
                &battle(&o, mon(42, [0; 2], 20), &["PACK  \u{25b6}RUN"]),
            );
            t.observe(&errand::press(A), &sample(3, (3, 91, 9, 67)));
            assert_eq!(t.evidence.cave.wild, 0);
            assert_eq!(t.evidence.cave.run_taps, 0);
            assert_eq!(t.evidence.entrance.unwrap().frame, 3);
        }
    }

    #[test]
    fn lead_and_items_require_readable_fields_in_their_own_scope() {
        for key in ["party[0].hp", "party.0.moves.pp", "travel.mode"] {
            let mut t = Tracker::default();
            let mut o = sample(1, (3, 91, 9, 67));
            o.unknown.insert(key.into(), "torn".into());
            t.observe(&[], &o);
            assert!(t.evidence.entrance.is_none());
        }
        let mut o = sample(1, (24, 10, 2, 4));
        o.unknown.insert("pockets.balls".into(), "torn".into());
        assert!(items(&o).is_some());
        o.unknown
            .insert("pockets.items[0].count".into(), "torn".into());
        assert!(items(&o).is_none());
        assert!(LeadReading::read(&o).is_some());
        o.party.as_mut().unwrap()[0].moves.pp[1] = 1;
        assert!(LeadReading::read(&o).is_none());
    }

    #[test]
    fn indigo_must_be_the_last_observed_route_sample() {
        use crate::game::crystal_care::{MOVE_SURF, MOVE_WATERFALL};
        let mut o = sample(10, (16, 2, 3, 9));
        o.party.as_mut().unwrap()[0].moves.ids = [MOVE_SURF, MOVE_WATERFALL, 0, 0];
        o.pockets.as_mut().unwrap().tm_hms = Some(vec![
            ItemCount { item: 56, count: 1 },
            ItemCount { item: 57, count: 1 },
        ]);
        let mut facts = crate::story::StoryFacts {
            johto_badges: Some(255),
            indigo_fly_unlocked: Some(true),
            ..Default::default()
        };
        for flag in ["beat_clair", "got_hm06_whirlpool", "got_hm07_waterfall"] {
            facts.flags.insert(flag.into(), true);
        }
        facts.flags.insert("dragon_quiz_wrong".into(), false);
        o.story_facts = Some(facts);
        for frame in [9, 10, 11] {
            let mut t = Tracker::default();
            t.observe(&[], &o);
            let mut terminal = o.clone();
            terminal.frame = frame;
            assert_eq!(
                t.finish(Some(&terminal)).healed_indigo.is_some(),
                frame == 10
            );
        }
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
