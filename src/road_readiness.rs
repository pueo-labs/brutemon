//! Advisory snapshot at the C23 rival approach. A PP budget says nothing
//! about surviving a turn, switch safety or permission to use medicine.
use crate::{
    den,
    game::{
        Game,
        crystal_care::{CRYSTAL_CURE_ITEMS, CRYSTAL_HEAL_ITEMS},
        effectiveness,
        methods::species_name,
        move_data, move_score, species_types,
    },
    league_shop::checked_items,
    observation::{Observation, Pokemon, Travel},
    story::{StatusCondition, decode_gen2_status},
    world::MapKey,
};
use serde::Serialize;

// Crystal maps/VictoryRoad.asm and data/trainers/parties.asm, RIVAL1 13-15.
// Never infer the rival's starter from today's party or lead.
const COMMON: [u8; 5] = [215, 42, 82, 93, 64];
const STARTERS: [u8; 3] = [154, 157, 160];
const OPENING_LEVEL: u8 = 34;

#[derive(Debug, Serialize)]
pub struct Readiness {
    pub frame: u64,
    pub lead: &'static str,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub status: StatusCondition,
    pub moves: Vec<Move>,
    pub starter_scenarios: [Scenario; 3],
    pub backup_slots: Vec<usize>,
    pub supplies: Option<Vec<Supply>>,
    pub cautions: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Move {
    pub slot: usize,
    pub name: &'static str,
    pub pp: u8,
    pub scored_against: Vec<&'static str>,
    pub super_effective_against: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Scenario {
    pub rival_starter: &'static str,
    pub one_attempt_shortfall: u8,
    pub two_attempt_shortfall: u8,
}

#[derive(Debug, Serialize)]
pub struct Supply {
    pub name: &'static str,
    pub count: u8,
    pub lead_hp_gain: u16,
    pub cures_lead_status: bool,
}

fn unread(o: &Observation, path: &str) -> bool {
    o.unknown.keys().any(|k| {
        k == path
            || k.strip_prefix(path)
                .is_some_and(|s| s.starts_with(['.', '[']))
    })
}

fn supplies(o: &Observation, lead: &Pokemon, status: StatusCondition) -> Option<Vec<Supply>> {
    if unread(o, "pockets.items") {
        return None;
    }
    let missing = lead.max_hp - lead.hp;
    let mut stock = Vec::new();
    for stack in checked_items(o).ok()? {
        let heal = CRYSTAL_HEAL_ITEMS.iter().find(|h| h.item == stack.item);
        let cure = CRYSTAL_CURE_ITEMS.iter().find(|c| c.item == stack.item);
        let Some(name) = heal.map(|h| h.name).or_else(|| cure.map(|c| c.name)) else {
            continue;
        };
        stock.push(Supply {
            name,
            count: stack.count,
            lead_hp_gain: if lead.hp == 0 {
                0
            } else {
                heal.map_or(0, |h| h.amount.unwrap_or(missing).min(missing))
            },
            cures_lead_status: lead.hp > 0 && cure.is_some_and(|c| c.effect.cures(status)),
        });
    }
    Some(stock)
}

fn screen_moves(mon: &Pokemon) -> Option<Vec<Move>> {
    let types = species_types(Game::Crystal, mon.species_index)?;
    if !(1..=100).contains(&mon.level)
        || mon.max_hp == 0
        || mon.hp > mon.max_hp
        || matches!(decode_gen2_status(mon.status), StatusCondition::Other(_))
    {
        return None;
    }
    let mut result = vec![];
    for (i, id) in mon.moves.ids.into_iter().enumerate() {
        let pp = mon.moves.pp[i];
        if id == 0 && pp == 0 {
            continue;
        }
        let data = move_data(Game::Crystal, id)?;
        if id == 0
            || i != result.len()
            || mon.moves.ids[..i].contains(&id)
            || pp > data.pp + 3 * (data.pp / 5).min(7)
        {
            return None;
        }
        let mut scored_against = vec![];
        let mut super_effective_against = vec![];
        // Match the League screen's exclusions for nonstandard damage.
        if mon.hp > 0
            && pp > 0
            && data.power > 1
            && !matches!(data.effect, "EFFECT_STATIC_DAMAGE" | "EFFECT_FUTURE_SIGHT")
        {
            for foe in COMMON.into_iter().chain(STARTERS) {
                let target = species_types(Game::Crystal, foe)?;
                if move_score(Game::Crystal, id, types, target) > 0 {
                    scored_against.push(species_name(foe));
                    if effectiveness(Game::Crystal, data.kind, target) > 10 {
                        super_effective_against.push(species_name(foe));
                    }
                }
            }
        }
        result.push(Move {
            slot: i + 1,
            name: data.name,
            pp,
            scored_against,
            super_effective_against,
        });
    }
    (!result.is_empty()).then_some(result)
}

fn scenario(moves: &[Move], starter: u8) -> Scenario {
    let mut result = Scenario {
        rival_starter: species_name(starter),
        one_attempt_shortfall: 0,
        two_attempt_shortfall: 0,
    };
    // Capacitated matching over at most four move slots. For each subset,
    // count foes whose only options lie inside it, including those with
    // no options. The largest deficit is the minimum unmet demand.
    for subset in 0..(1u8 << moves.len()) {
        let mut pp = 0;
        let mut forced = COMMON.map(species_name).to_vec();
        forced.push(result.rival_starter);
        for (i, m) in moves.iter().enumerate() {
            if subset & (1 << i) == 0 {
                forced.retain(|foe| !m.scored_against.contains(foe));
            } else {
                pp += m.pp;
            }
        }
        let demand = forced.len() as u8;
        result.one_attempt_shortfall = result.one_attempt_shortfall.max(demand.saturating_sub(pp));
        result.two_attempt_shortfall = result
            .two_attempt_shortfall
            .max((2 * demand).saturating_sub(pp));
    }
    result
}

/// Evaluate a single observation only. The enclosing tracker owns timeline
/// checks and must discard this snapshot if the route is interrupted.
pub fn assess(o: &Observation) -> Option<Readiness> {
    if !den::verified(o, MapKey::new(3, 91), true)
        || o.menu.is_some()
        || o.travel != Some(Travel::OnFoot)
        || crate::rod::at(o) != Some((13, 9))
        || o.location
            .as_ref()?
            .map
            .as_deref()
            .is_some_and(|name| name != "VICTORY_ROAD")
        || o.story_facts.as_ref()?.indigo_fly_unlocked != Some(false)
        || [
            "scene",
            "battle",
            "menu",
            "location",
            "travel",
            "party",
            "story_facts",
            "johto_badges",
            "indigo_fly_unlocked",
            "pockets.tm_hms",
        ]
        .iter()
        .any(|key| unread(o, key))
        || o.unknown.contains_key("pockets")
    {
        return None;
    }
    let team = o.party.as_ref()?;
    let lead = team.first()?;
    if team.len() > 6 || lead.egg {
        return None;
    }
    let status = decode_gen2_status(lead.status);
    let moves = screen_moves(lead)?;
    let supplies = supplies(o, lead, status);
    let mut backup_slots = vec![];
    for (i, mon) in team.iter().enumerate().skip(1).filter(|(_, m)| !m.egg) {
        let attacks = screen_moves(mon)?;
        if mon.hp == mon.max_hp
            && mon.status == 0
            && mon.level >= OPENING_LEVEL
            && attacks
                .iter()
                .any(|m| m.scored_against.contains(&species_name(COMMON[0])))
        {
            backup_slots.push(i + 1);
        }
    }
    let starter_scenarios = STARTERS.map(|dex| scenario(&moves, dex));
    let mut cautions = vec![];
    if lead.hp == 0 {
        cautions.push("The lead fainted. Recheck the active party before relying on its moves.");
    } else if lead.hp < lead.max_hp || lead.status != 0 {
        cautions.push(
            "Review recovery before the intercept. Check challenge rules before using supplies.",
        );
    }
    match &supplies {
        None => cautions
            .push("The Items pocket could not be verified. Recheck it before planning recovery."),
        Some(items) if lead.hp > 0 => {
            if lead.hp < lead.max_hp && !items.iter().any(|item| item.lead_hp_gain > 0) {
                cautions.push("No recognized HP medicine is available. Review a return to a healing point if permitted.");
            }
            if lead.status != 0 && !items.iter().any(|item| item.cures_lead_status) {
                cautions.push("No recognized medicine covers the current status. Check recovery options before the encounter.");
            }
        }
        _ => {}
    }
    if moves.iter().any(|m| m.pp == 0) {
        cautions.push("At least one move is exhausted. Check PP recovery or alternative attacks.");
    }
    if starter_scenarios
        .iter()
        .any(|s| s.two_attempt_shortfall > 0)
    {
        cautions.push("The lead cannot cover two scored attempts per foe in every lineup. Review other party members.");
    }
    if backup_slots.is_empty() {
        cautions.push(
            "No healthy reserve at or above the opening level has a scored attack against Sneasel.",
        );
    }
    cautions.push("PP scenarios exclude damage, accuracy, enemy actions and incoming hits. No switch or win is verified.");
    Some(Readiness {
        frame: o.frame,
        lead: species_name(lead.species_index),
        level: lead.level,
        hp: lead.hp,
        max_hp: lead.max_hp,
        status,
        moves,
        starter_scenarios,
        backup_slots,
        supplies,
        cautions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::crystal_care::{ITEM_ANTIDOTE, ITEM_FULL_RESTORE, ITEM_POTION},
        observation::{ItemCount, Moves},
        story::{Pockets, StoryFacts},
        testkit::{mon, overworld},
    };

    fn approach() -> Observation {
        let mut lead = mon(157, [0; 2], 7);
        lead.level = 56;
        lead.status = 8;
        lead.moves = Moves {
            ids: [33, 52, 0, 0],
            pp: [35, 1, 0, 0],
        };
        let mut o = overworld(vec![lead], 0);
        o.game_id = Game::Crystal.id().into();
        o.frame = 50;
        o.travel = Some(Travel::OnFoot);
        let site = o.location.as_mut().unwrap();
        site.map_group = Some(3);
        site.map_id = 91;
        site.map = Some("VICTORY_ROAD".into());
        site.x = 13;
        site.y = 9;
        let mut facts = StoryFacts {
            johto_badges: Some(255),
            indigo_fly_unlocked: Some(false),
            ..Default::default()
        };
        facts.flags.insert("beat_clair".into(), true);
        facts.flags.insert("got_hm06_whirlpool".into(), true);
        facts.flags.insert("dragon_quiz_wrong".into(), false);
        o.story_facts = Some(facts);
        o.pockets = Some(Pockets {
            tm_hms: Some(vec![ItemCount { item: 56, count: 1 }]),
            items: Some(vec![]),
            ..Default::default()
        });
        o
    }

    #[test]
    fn one_ember_pp_cannot_cover_two_attempts_against_haunter() {
        let mut o = approach();
        let report = assess(&o).unwrap();
        assert_eq!(report.frame, 50);
        assert!(!report.moves[0].scored_against.contains(&"Haunter"));
        assert!(report.moves[1].super_effective_against.contains(&"Sneasel"));
        assert_eq!(
            report.starter_scenarios.each_ref().map(|s| s.rival_starter),
            ["Meganium", "Typhlosion", "Feraligatr"]
        );
        for s in report.starter_scenarios {
            assert_eq!((s.one_attempt_shortfall, s.two_attempt_shortfall), (0, 1));
        }
        o.party.as_mut().unwrap()[0].moves.pp = [0; 4];
        for s in assess(&o).unwrap().starter_scenarios {
            assert_eq!((s.one_attempt_shortfall, s.two_attempt_shortfall), (6, 12));
        }
    }

    #[test]
    fn supplies_are_status_specific_capped_and_scoped_to_known_items() {
        let mut o = approach();
        let report = assess(&o).unwrap();
        assert!(report.supplies.unwrap().is_empty());
        assert!(
            report
                .cautions
                .iter()
                .any(|text| text.contains("No recognized HP medicine"))
        );
        let stack = |item| ItemCount { item, count: 2 };
        o.pockets.as_mut().unwrap().items = Some(vec![
            stack(ITEM_POTION),
            stack(ITEM_ANTIDOTE),
            stack(ITEM_FULL_RESTORE),
        ]);
        o.unknown.insert("pockets.balls".into(), "torn".into());
        let items = assess(&o).unwrap().supplies.unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(
            (items[0].lead_hp_gain, items[0].cures_lead_status),
            (13, false)
        );
        assert_eq!(
            (items[1].lead_hp_gain, items[1].cures_lead_status),
            (0, true)
        );
        assert_eq!(
            (items[2].lead_hp_gain, items[2].cures_lead_status),
            (13, true)
        );
        o.unknown.insert("pockets.items[0]".into(), "torn".into());
        assert!(assess(&o).unwrap().supplies.is_none());
        o.unknown.clear();
        o.party.as_mut().unwrap()[0].hp = 0;
        let report = assess(&o).unwrap();
        assert!(
            report
                .supplies
                .unwrap()
                .iter()
                .all(|item| item.lead_hp_gain == 0 && !item.cures_lead_status)
        );
        assert!(report.moves.iter().all(|m| m.scored_against.is_empty()));
        o.pockets
            .as_mut()
            .unwrap()
            .items
            .as_mut()
            .unwrap()
            .push(stack(ITEM_POTION));
        assert!(assess(&o).unwrap().supplies.is_none());
    }

    #[test]
    fn backup_screen_excludes_eggs_low_levels_status_injury_and_spent_pp() {
        let mut o = approach();
        let mut member = mon(154, [1; 2], 20);
        member.level = OPENING_LEVEL;
        let party = o.party.as_mut().unwrap();
        party.extend(vec![member; 5]);
        party[1].egg = true;
        party[2].level -= 1;
        party[3].hp -= 1;
        party[4].moves.pp[0] = 0;
        assert_eq!(assess(&o).unwrap().backup_slots, [6]);
        o.party.as_mut().unwrap()[5].status = 0x40;
        assert!(assess(&o).unwrap().backup_slots.is_empty());
    }

    #[test]
    fn rejects_inconsistent_site_and_partial_observations() {
        for key in [
            "location.x",
            "menu",
            "party[0].moves.pp",
            "story_facts.flags",
            "scene",
            "travel",
            "battle.kind",
        ] {
            let mut o = approach();
            o.unknown.insert(key.into(), "changed".into());
            assert!(assess(&o).is_none(), "{key}");
        }
        let mut o = approach();
        o.location.as_mut().unwrap().y = 8;
        assert!(assess(&o).is_none());
        let mut o = approach();
        o.story_facts.as_mut().unwrap().indigo_fly_unlocked = Some(true);
        assert!(assess(&o).is_none());
        let mut o = approach();
        o.party.as_mut().unwrap()[0].moves.pp[1] = 63;
        assert!(assess(&o).is_none());
        let mut o = approach();
        o.party.as_mut().unwrap()[0].hp = 21;
        assert!(assess(&o).is_none());
    }
}
