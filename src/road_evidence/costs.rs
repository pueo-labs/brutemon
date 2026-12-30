//! Endpoint differences only. An item lost or a PP drop need not mean a use.
use super::{LeadReading, RoadEvidence};
use crate::{
    game::{Game, move_data},
    observation::Moves,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
pub struct Legs {
    pub route_26: Option<Leg>,
    /// Nested in route_26. Never add this to the four main legs.
    pub rest_detour: Option<Leg>,
    pub cave: Option<Leg>,
    pub rival: Option<Leg>,
    pub to_indigo: Option<Leg>,
}

#[derive(Debug, Serialize)]
pub struct Leg {
    pub frames: u64,
    pub item_changes: Option<BTreeMap<u8, i16>>,
    pub lead: Option<LeadChange>,
}

#[derive(Debug, Serialize)]
pub struct LeadChange {
    pub hp_delta: i32,
    pub max_hp_delta: i32,
    pub levels_gained: u8,
    pub moves: Option<Vec<MoveChange>>,
}

#[derive(Debug, Serialize)]
pub struct MoveChange {
    pub id: u8,
    pub name: &'static str,
    pub pp_delta: i16,
    pub depleted: bool,
}

pub(super) fn item_changes(
    before: Option<&BTreeMap<u8, i16>>,
    after: Option<&BTreeMap<u8, i16>>,
) -> Option<BTreeMap<u8, i16>> {
    let mut changes = after?.clone();
    for (&item, &count) in before? {
        *changes.entry(item).or_default() -= count;
    }
    changes.retain(|_, delta| *delta != 0);
    Some(changes)
}

fn moves(before: &Moves, after: &Moves) -> Option<Vec<MoveChange>> {
    if before.ids != after.ids {
        return None;
    }
    let mut changes = Vec::new();
    for (i, &id) in before.ids.iter().enumerate() {
        let (a, b) = (before.pp[i], after.pp[i]);
        if id == 0 && a == 0 && b == 0 {
            continue;
        }
        if id == 0 || before.ids[..i].contains(&id) || changes.len() != i {
            return None;
        }
        let mv = move_data(Game::Crystal, id)?;
        let max = mv.pp + 3 * (mv.pp / 5).min(7);
        if a.max(b) > max {
            return None;
        }
        changes.push(MoveChange {
            id,
            name: mv.name,
            pp_delta: i16::from(b) - i16::from(a),
            depleted: a > 0 && b == 0,
        });
    }
    (!changes.is_empty()).then_some(changes)
}

fn leg(from: &Option<LeadReading>, to: &Option<LeadReading>) -> Option<Leg> {
    let (a, b) = (from.as_ref()?, to.as_ref()?);
    if b.frame <= a.frame {
        return None;
    }
    let same = a.identity.is_some() && a.identity == b.identity && b.level >= a.level;
    Some(Leg {
        frames: b.frame - a.frame,
        item_changes: item_changes(a.inventory.as_ref(), b.inventory.as_ref()),
        lead: same.then(|| LeadChange {
            hp_delta: i32::from(b.hp) - i32::from(a.hp),
            max_hp_delta: i32::from(b.max_hp) - i32::from(a.max_hp),
            levels_gained: b.level - a.level,
            moves: moves(&a.moves, &b.moves),
        }),
    })
}

impl Legs {
    pub(super) fn read(r: &RoadEvidence) -> Option<Box<Self>> {
        (!r.interrupted).then(|| {
            Box::new(Self {
                route_26: leg(&r.route_26_rest, &r.entrance),
                rest_detour: leg(&r.gate_arrival, &r.gate_return),
                cave: leg(&r.entrance, &r.before_rival),
                rival: leg(&r.before_rival, &r.after_rival),
                to_indigo: leg(&r.after_rival, &r.healed_indigo),
            })
        })
    }
}
