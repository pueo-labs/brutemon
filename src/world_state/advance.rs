//! The GBA layouts carry 16-bit identifiers. Keep those widths through the
//! read-only projection instead of passing through the older GB structures.
use super::{Result, Sections, sections::KEYS};
use crate::game::{
    Game, Platform,
    emerald_live::read_emerald_live,
    gen3::Gen3PartyDetail,
    leafgreen::Place,
    leafgreen_live::{Gen3ItemSlot, LeafGreenBattle, read_leafgreen_live},
};
use serde_json::{Value, json};

#[derive(Default)]
struct View {
    place: Option<Place>,
    badges: Option<u8>,
    game_cleared: Option<bool>,
    inventory: Value,
    party: Option<Vec<Gen3PartyDetail>>,
    battle: Option<LeafGreenBattle>,
    in_overworld: bool,
    control: bool,
}

// The same five pockets have different capacities in the two games.
struct Pockets {
    items: Vec<Gen3ItemSlot>,
    balls: Vec<Gen3ItemSlot>,
    key_items: Vec<Gen3ItemSlot>,
    machines: Vec<Gen3ItemSlot>,
    berries: Vec<Gen3ItemSlot>,
}

fn slots(items: &[Gen3ItemSlot]) -> Option<Vec<Value>> {
    items
        .iter()
        .map(|slot| {
            if slot.item_id == 0 || !(1..=999).contains(&slot.quantity) {
                return None;
            }
            Some(json!({"item":slot.item_id,"count":slot.quantity}))
        })
        .collect()
}

fn inventory(money: Option<u32>, coins: Option<u16>, pockets: Option<Pockets>) -> Value {
    let money = money.filter(|n| *n <= 999_999);
    let coins = coins.filter(|n| *n <= 9_999);
    let Some(pockets) = pockets else {
        return if money.is_some() || coins.is_some() {
            json!({"money":money,"coins":coins,"items":null,"balls":null,
                "key_items":null,"tm_hms":null,"berries":null})
        } else {
            Value::Null
        };
    };
    json!({"money":money,"coins":coins,
        "items":slots(&pockets.items),"balls":slots(&pockets.balls),
        "key_items":slots(&pockets.key_items).map(|_| pockets.key_items.iter().map(|i|i.item_id).collect::<Vec<_>>()),
        "tm_hms":slots(&pockets.machines),"berries":slots(&pockets.berries)})
}

pub(super) fn project(game: Game, memory: &[u8]) -> Result<Sections> {
    let size = Platform::GameBoyAdvance.snapshot_bytes();
    if memory.len() != 2 * size {
        return Err("Missing paired GBA observation".into());
    }
    let (before, after) = memory.split_at(size);
    let view = match game {
        Game::LeafGreen => {
            let sample =
                read_leafgreen_live(before, after).ok_or("Unread LeafGreen observation")?;
            View {
                place: sample.place,
                badges: sample.badges,
                game_cleared: sample.game_cleared,
                inventory: inventory(
                    sample.money,
                    sample.coins,
                    sample.bag.map(|b| Pockets {
                        items: b.items,
                        balls: b.balls,
                        key_items: b.key_items,
                        machines: b.tm_hms,
                        berries: b.berries,
                    }),
                ),
                party: sample.party,
                battle: sample.battle,
                in_overworld: sample.in_overworld,
                control: sample.control,
            }
        }
        Game::Emerald => {
            let sample = read_emerald_live(before, after).ok_or("Unread Emerald observation")?;
            View {
                place: sample.place,
                badges: sample.badges,
                game_cleared: sample.game_cleared,
                inventory: inventory(
                    sample.money,
                    sample.coins,
                    sample.bag.map(|b| Pockets {
                        items: b.items,
                        balls: b.balls,
                        key_items: b.key_items,
                        machines: b.tm_hms,
                        berries: b.berries,
                    }),
                ),
                party: sample.party,
                battle: sample.battle,
                in_overworld: sample.in_overworld,
                control: sample.control,
            }
        }
        _ => return Err("Expected a GBA observation".into()),
    };
    Ok(view.sections(game))
}

// Only the visible condition. Never disclose sleep or toxic counters.
fn condition(status: u32) -> Option<&'static str> {
    if status > 0x0fff || (status > 0xff && status & 0x80 == 0) {
        return None;
    }
    match status & 0xff {
        0 => Some("healthy"),
        1..=7 => Some("asleep"),
        8 | 128 => Some("poisoned"),
        16 => Some("burned"),
        32 => Some("frozen"),
        64 => Some("paralyzed"),
        _ => None,
    }
}

fn health(hp: u16, max: u16, status: u32, pp: [u8; 4]) -> Value {
    if hp > max || max == 0 {
        return Value::Null;
    }
    json!({"hp":hp,"max_hp":max,"status":condition(status),"pp":pp})
}

fn identity(species: u16, level: u8) -> Value {
    if !matches!(species, 1..=251 | 277..=411) || !(1..=100).contains(&level) {
        return Value::Null;
    }
    json!({"species_index": species,"species":null,"level":level})
}

fn active(battle: &LeafGreenBattle) -> Value {
    // The reader covers one local single battle with two active slots.
    // Unknown flags, doubles, partners, link and special modes are outside it.
    const SINGLE_TRAINER: u32 = 1 << 3;
    if !matches!(battle.battle_type_flags, 0 | SINGLE_TRAINER) || battle.outcome != 0 {
        return Value::Null;
    }
    let p = &battle.player;
    let o = &battle.opponent;
    let band = match (u32::from(o.hp), u32::from(o.max_hp)) {
        (_, 0) => None,
        (hp, max) if hp > max => None,
        (0, _) => Some("empty"),
        (hp, max) if hp * 5 <= max => Some("low"),
        (hp, max) if hp * 2 <= max => Some("half_or_less"),
        _ => Some("above_half"),
    };
    json!({"active":true, "control":battle.control,
        "player":{"member":identity(p.species,p.level),"moves":p.moves,"condition":health(p.hp,p.max_hp,p.status1,p.pp)},
        "opponent":{"member":identity(o.species,o.level),"hp_band":band,"status":condition(o.status1)}})
}

impl View {
    fn sections(self, game: Game) -> Sections {
        let mut sections: Sections = KEYS
            .iter()
            .map(|key| (key.to_string(), Value::Null))
            .collect();
        match (&self.battle, self.in_overworld) {
            (Some(battle), false) => {
                sections.insert("scene".into(), json!({"kind":"battle","menu":null}));
                sections.insert("battle".into(), active(battle));
            }
            (None, true) => {
                sections.insert(
                    "scene".into(),
                    json!({"kind":"overworld","menu":null,"accepts_movement":self.control}),
                );
                sections.insert("battle".into(), json!({"active":false}));
            }
            _ => {
                // The save blocks can survive on title, load and battle
                // transitions. Do not relabel those bytes as live facts.
                sections.insert("scene".into(), json!({"kind":"unknown","menu":null}));
                return sections;
            }
        }
        if let Some(place) = self.place.filter(|_| self.in_overworld) {
            sections.insert(
                "map".into(),
                json!({"group":place.map.0,"id":place.map.1,"name":null}),
            );
            sections.insert(
                "position".into(),
                json!({"x":place.x,"y":place.y,"facing":null,"travel":null}),
            );
        }
        if let Some(mask) = self.badges {
            let region = if game == Game::LeafGreen {
                "kanto"
            } else {
                "hoenn"
            };
            sections.insert("player".into(),json!({"role":"trainer","badges":{(region):{"mask":mask,"count":mask.count_ones()}}}));
        }
        if let Some(cleared) = self.game_cleared {
            sections.insert("progress".into(), json!({"game_cleared":cleared}));
        }
        sections.insert("inventory".into(), self.inventory);
        if let Some(party) = self.party.filter(|p| p.len() <= 6) {
            let roster = party
                .iter()
                .map(|p| {
                    if p.member.egg {
                        return json!({"egg":true});
                    }
                    let mut member = identity(p.member.species_index, p.member.level);
                    if !member.is_null() {
                        member["held_item"] = json!(p.held_item);
                        member["moves"] = json!(p.moves);
                    }
                    member
                })
                .collect();
            sections.insert("roster".into(), Value::Array(roster));
            if self.in_overworld {
                let status = party
                    .iter()
                    .map(|p| {
                        if p.member.egg {
                            Value::Null
                        } else {
                            health(p.member.hp, p.member.max_hp, p.status, p.pp)
                        }
                    })
                    .collect();
                sections.insert("party_status".into(), Value::Array(status));
            }
        }
        sections
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::gen3::{Gen3Member, Ivs};

    fn party(egg: bool) -> Gen3PartyDetail {
        Gen3PartyDetail {
            member: Gen3Member {
                species_index: 277,
                level: 24,
                hp: 28,
                max_hp: 48,
                personality: 77667788,
                nature: "PRIVATE".into(),
                ivs: Ivs::from_packed(0),
                shiny: true,
                egg,
            },
            held_item: 311,
            experience: 12000,
            moves: [301, 302, 303, 0],
            pp: [2, 5, 2, 0],
            status: 0x380,
            attack: 35,
            defense: 24,
            speed: 52,
            sp_attack: 25,
            sp_defense: 25,
        }
    }

    fn sample() -> View {
        View {
            place: Some(Place {
                map: (3, 4),
                x: 353,
                y: -1,
            }),
            badges: Some(0x81),
            game_cleared: Some(false),
            party: Some(vec![party(false), party(true)]),
            inventory: inventory(
                Some(50),
                None,
                Some(Pockets {
                    items: vec![Gen3ItemSlot {
                        item_id: 301,
                        quantity: 405,
                    }],
                    key_items: vec![Gen3ItemSlot {
                        item_id: 302,
                        quantity: 1,
                    }],
                    balls: vec![],
                    machines: vec![],
                    berries: vec![],
                }),
            ),
            in_overworld: true,
            control: false,
            ..Default::default()
        }
    }

    #[test]
    fn wide_values_survive_projection_and_the_unhatched_slot_stays_private() {
        for (game, region) in [(Game::Emerald, "hoenn"), (Game::LeafGreen, "kanto")] {
            let s = sample().sections(game);
            assert_eq!(s["position"]["x"], 353);
            assert_eq!(s["position"]["y"], -1);
            assert_eq!(s["player"]["badges"][region]["count"], 2);
            assert_eq!(s["inventory"]["items"][0], json!({"item":301,"count":405}));
            assert_eq!(s["inventory"]["key_items"], json!([302]));
            assert_eq!(s["inventory"]["balls"], json!([]));
            assert_eq!(s["roster"][0]["species_index"], 277);
            assert_eq!(s["roster"][0]["moves"][0], 301);
            assert_eq!(s["roster"][0]["held_item"], 311);
            assert_eq!(s["party_status"][0]["status"], "poisoned");
            assert_eq!(s["roster"][1], json!({"egg":true}));
            assert!(s["party_status"][1].is_null());
            let out = serde_json::to_string(&s).unwrap();
            for text in [
                "PRIVATE",
                "77667788",
                "ivs",
                "shiny",
                "personality",
                "nature",
                "trainer_id",
            ] {
                assert!(!out.contains(text));
            }
        }
    }

    #[test]
    fn never_represent_link_or_multiple_battlers_as_a_local_single() {
        use crate::game::leafgreen_live::{BattleControl, BattleMon};
        let mon = BattleMon {
            species: 277,
            level: 22,
            hp: 10,
            max_hp: 55,
            attack: 34,
            defense: 35,
            speed: 40,
            sp_attack: 45,
            sp_defense: 56,
            moves: [302, 0, 0, 0],
            pp: [8, 0, 0, 0],
            type1: 1,
            type2: 1,
            item: 0,
            status1: 0,
            status2: 0,
            stat_stages: [6; 8],
            personality: 3,
            ot_id: 8,
        };
        for game in [Game::LeafGreen, Game::Emerald] {
            for (flags, outcome, eligible) in [
                (0, 0, true),
                (8, 0, true),
                (8, 1, false),
                (1, 0, false),
                (2, 0, false),
                (9, 0, false),
                (64, 0, false),
                (1 << 15, 0, false),
                (1 << 22, 0, false),
            ] {
                let s = View {
                    in_overworld: false,
                    battle: Some(LeafGreenBattle {
                        battle_type_flags: flags,
                        outcome,
                        control: BattleControl::ChooseMove,
                        action_cursor: 0,
                        move_cursor: 0,
                        player: mon.clone(),
                        opponent: mon.clone(),
                    }),
                    ..sample()
                }
                .sections(game);
                assert_eq!(s["scene"]["kind"], "battle");
                assert_eq!(!s["battle"].is_null(), eligible);
                assert!(s["party_status"].is_null());
            }
        }
    }

    #[test]
    fn unknown_scene_clears_data_and_tears_stay_unknown() {
        let output = View {
            in_overworld: false,
            ..sample()
        }
        .sections(Game::Emerald);
        for key in KEYS.iter().copied().filter(|&k| k != "scene") {
            assert!(output[key].is_null(), "{key}");
        }
        assert!(project(Game::LeafGreen, &[0; 26]).is_err());
        assert!(
            slots(&[Gen3ItemSlot {
                item_id: 3,
                quantity: 0
            }])
            .is_none()
        );
        assert!(condition(0x100).is_none());
        assert!(condition(0x40_001).is_none());
        assert!(condition(24).is_none());
        assert_eq!(condition(6), Some("asleep"));
        assert!(health(4, 1, 0, [1; 4]).is_null());
    }
}
