//! The GBA layouts carry 16-bit identifiers. Keep those widths through the
//! read-only projection instead of passing through the older GB structures.
use super::{Result, Sections, sections::KEYS};
use crate::game::{
    Game, Platform, emerald_live,
    gen3::Gen3PartyDetail,
    leafgreen::Place,
    leafgreen_live::{self, BattleMon, Gen3ItemSlot, LeafGreenBattle, agree, display_slots_valid},
};
use serde_json::{Value, json};

#[derive(Default)]
struct View {
    trainer: Option<u32>,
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
    // Display agreement is finer than decision agreement. Both samples
    // must independently pass the same native pointer and record checks.
    let a = decode(game, before)?;
    let b = decode(game, after)?;
    Ok(a.paired(&b, game))
}

fn decode(game: Game, memory: &[u8]) -> Result<View> {
    let view = match game {
        Game::LeafGreen => {
            let sample = leafgreen_live::decode_leafgreen_snapshot(memory)
                .ok_or("Unread LeafGreen observation")?;
            View {
                trainer: sample.trainer_id,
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
                battle: sample
                    .battle
                    .filter(|_| display_slots_valid(memory, leafgreen_live::BATTLE_MONS)),
                in_overworld: sample.in_overworld,
                control: sample.control,
            }
        }
        Game::Emerald => {
            let sample = emerald_live::decode_emerald_snapshot(memory)
                .ok_or("Unread Emerald observation")?;
            View {
                trainer: sample.trainer_id,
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
                battle: sample
                    .battle
                    .filter(|_| display_slots_valid(memory, emerald_live::BATTLE_MONS)),
                in_overworld: sample.in_overworld,
                control: sample.control,
            }
        }
        _ => return Err("Expected a GBA observation".into()),
    };
    Ok(view)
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
    let status = if hp == 0 { None } else { condition(status) };
    json!({"hp":hp,"max_hp":max,"status":status,"fainted":hp==0,"pp":pp})
}

// Compare public fields only after establishing a common scene and
// identity. Never recover missing data from a previous update.
fn matching_fields(mut a: Value, b: &Value) -> Value {
    if let (Value::Object(left), Value::Object(right)) = (&mut a, b) {
        for (key, value) in left {
            if right.get(key) != Some(value) {
                *value = Value::Null;
            }
        }
        a
    } else {
        Value::Null
    }
}

fn matching_health(a: Value, b: Value, moves_agree: bool) -> Value {
    let mut stats = matching_fields(a, &b);
    if !moves_agree && !stats.is_null() {
        stats["pp"] = Value::Null;
    }
    stats
}

fn valid_member(species: u16, level: u8) -> bool {
    matches!(species, 1..=251 | 277..=411) && (1..=100).contains(&level)
}

fn identity(species: u16, level: u8) -> Value {
    if !valid_member(species, level) {
        return Value::Null;
    }
    json!({"species_index": species,"species":null,"level":level})
}

fn hp_band(mon: &BattleMon) -> Option<&'static str> {
    match (u32::from(mon.hp), u32::from(mon.max_hp)) {
        (_, 0) => None,
        (hp, max) if hp > max => None,
        (0, _) => Some("empty"),
        (hp, max) if hp * 5 <= max => Some("low"),
        (hp, max) if hp * 2 <= max => Some("half_or_less"),
        _ => Some("above_half"),
    }
}

fn same_battler(a: &BattleMon, b: &BattleMon) -> bool {
    a.personality == b.personality
        && a.ot_id == b.ot_id
        && a.species == b.species
        && a.level == b.level
        && valid_member(a.species, a.level)
}

// No opponent moves, exact HP, private IDs or counters leave this projection.
fn active(a: &LeafGreenBattle, b: &LeafGreenBattle) -> Value {
    const SINGLE_TRAINER: u32 = 1 << 3;
    if !matches!(a.battle_type_flags, 0 | SINGLE_TRAINER) || a.outcome != 0 {
        return Value::Null;
    }
    let (p, q) = (&a.player, &b.player);
    let (o, r) = (&a.opponent, &b.opponent);
    let stats = matching_health(
        health(p.hp, p.max_hp, p.status1, p.pp),
        health(q.hp, q.max_hp, q.status1, q.pp),
        p.moves == q.moves,
    );
    let moves = (p.moves == q.moves).then_some(p.moves);
    let status = |mon: &BattleMon| {
        if mon.hp == 0 {
            None
        } else {
            condition(mon.status1)
        }
    };
    json!({"active":true, "control":(a.control==b.control).then_some(a.control),
        "player":{"member":identity(p.species,p.level),"moves":moves,"condition":stats},
        "opponent":{"member":identity(o.species,o.level),"hp_band":agree(hp_band(o),hp_band(r)),
            "fainted":((o.hp==0)==(r.hp==0)).then_some(o.hp==0),"status":agree(status(o),status(r))}})
}

impl View {
    #[cfg(test)]
    fn sections(&self, game: Game) -> Sections {
        self.paired(self, game)
    }

    fn paired(&self, other: &Self, game: Game) -> Sections {
        let mut sections: Sections = KEYS.iter().map(|k| (k.to_string(), Value::Null)).collect();
        sections.insert("scene".into(), json!({"kind":"unknown","menu":null}));
        if self.trainer != other.trainer {
            return sections;
        }
        match (
            &self.battle,
            &other.battle,
            self.in_overworld,
            other.in_overworld,
        ) {
            (Some(a), Some(b), false, false)
                if a.battle_type_flags == b.battle_type_flags
                    && a.outcome == b.outcome
                    && same_battler(&a.player, &b.player)
                    && same_battler(&a.opponent, &b.opponent) =>
            {
                sections.insert("scene".into(), json!({"kind":"battle","menu":null}));
                let battle = active(a, b);
                if battle.is_null() {
                    return sections;
                }
                sections.insert("battle".into(), battle);
            }
            (None, None, true, true) => {
                sections.insert("scene".into(),json!({"kind":"overworld","menu":null,"accepts_movement":self.control && other.control}));
                sections.insert("battle".into(), json!({"active":false}));
            }
            _ => return sections,
        }
        if let (Some(a), Some(b)) = (self.place, other.place)
            && a.map == b.map
        {
            sections.insert(
                "map".into(),
                json!({"group":a.map.0,"id":a.map.1,"name":null}),
            );
            if self.in_overworld && a == b {
                sections.insert(
                    "position".into(),
                    json!({"x":a.x,"y":a.y,"facing":null,"travel":null}),
                );
            }
        }
        if let Some(mask) = agree(self.badges, other.badges) {
            let region = if game == Game::LeafGreen {
                "kanto"
            } else {
                "hoenn"
            };
            sections.insert("player".into(),json!({"role":"trainer","badges":{(region):{"mask":mask,"count":mask.count_ones()}}}));
        }
        if let Some(cleared) = agree(self.game_cleared, other.game_cleared) {
            sections.insert("progress".into(), json!({"game_cleared":cleared}));
        }
        sections.insert(
            "inventory".into(),
            matching_fields(self.inventory.clone(), &other.inventory),
        );
        self.project_party(other, &mut sections);
        sections
    }

    fn project_party(&self, other: &Self, sections: &mut Sections) {
        if let (Some(a), Some(b)) = (&self.party, &other.party)
            && a.len() == b.len()
            && a.len() <= 6
        {
            let mut roster = Vec::new();
            let mut status = Vec::new();
            for (p, q) in a.iter().zip(b) {
                let (m, n) = (&p.member, &q.member);
                if m.egg || n.egg {
                    roster.push(if m.egg && n.egg {
                        json!({"egg":true})
                    } else {
                        Value::Null
                    });
                    status.push(Value::Null);
                    continue;
                }
                let mut member = identity(m.species_index, m.level);
                if member.is_null()
                    || m.species_index != n.species_index
                    || m.level != n.level
                    || m.personality != n.personality
                {
                    roster.push(Value::Null);
                    status.push(Value::Null);
                    continue;
                }
                member["held_item"] = json!((p.held_item == q.held_item).then_some(p.held_item));
                member["moves"] = json!((p.moves == q.moves).then_some(p.moves));
                roster.push(member);
                if self.in_overworld {
                    status.push(matching_health(
                        health(m.hp, m.max_hp, p.status, p.pp),
                        health(n.hp, n.max_hp, q.status, q.pp),
                        p.moves == q.moves,
                    ));
                }
            }
            sections.insert("roster".into(), Value::Array(roster));
            if self.in_overworld {
                sections.insert("party_status".into(), Value::Array(status));
            }
        }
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
            pp_bonuses: 0,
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

    // Independent offsets in the bridge's EWRAM + IWRAM layout. Keep
    // decision checks beside the display tests so a tear cannot authorize
    // a move just because the display still has a valid battle identity.
    struct Layout {
        sb1_ptr: usize,
        party_count: usize,
        party: usize,
        callback: usize,
        battle: u32,
        field: u32,
        active: usize,
        flags: usize,
    }

    fn layout(game: Game) -> Layout {
        match game {
            Game::LeafGreen => Layout {
                sb1_ptr: 0x45008,
                party_count: 0x24029,
                party: 0x24284,
                callback: 0x430f4,
                battle: 0x0801_1101,
                field: 0x0805_65b5,
                active: 0x23be4,
                flags: 0x22b4c,
            },
            Game::Emerald => Layout {
                sb1_ptr: 0x45d8c,
                party_count: 0x244e9,
                party: 0x244ec,
                callback: 0x422c4,
                battle: 0x0803_8421,
                field: 0x0808_5e5d,
                active: 0x24084,
                flags: 0x22fec,
            },
            _ => unreachable!(),
        }
    }

    fn put(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn raw(l: &Layout) -> Vec<u8> {
        let mut m = vec![0; Platform::GameBoyAdvance.snapshot_bytes()];
        put(&mut m, l.sb1_ptr, 0x0202_6000);
        put(&mut m, l.sb1_ptr + 4, 0x0202_a000);
        put(&mut m, 0x26004, 0x0403);
        put(&mut m, l.callback, l.battle);
        m[l.party_count] = 1;
        m[l.party..l.party + 100].copy_from_slice(&crate::game::gen3::tests::record(
            277, 11111111, 22222222, 0,
        ));
        for (at, species) in [(l.active, 277), (l.active + 0x58, 286)] {
            put(&mut m, at, species);
            put(&mut m, at + 12, 302);
            put(&mut m, at + 0x24, 8);
            put(&mut m, at + 0x28, 19 | (5 << 16));
            put(&mut m, at + 0x2c, 20);
            put(&mut m, at + 0x48, 11111111);
            put(&mut m, at + 0x54, 22222222);
        }
        m
    }

    fn pair(game: Game, a: &[u8], b: &[u8]) -> Sections {
        project(game, &[a, b].concat()).unwrap()
    }

    #[test]
    fn paired_damage_preserves_identity_without_relaxing_decision_reads() {
        for game in [Game::LeafGreen, Game::Emerald] {
            let l = layout(game);
            let a = raw(&l);
            let mut b = a.clone();
            b[l.party + 0x56] = 10;
            b[l.active + 0x28] = 10;
            b[l.active + 0x24] = 7;
            b[l.active + 0x58 + 0x28] = 2;
            let (strict_party, strict_battle) = if game == Game::LeafGreen {
                let s = leafgreen_live::read_leafgreen_live(&a, &b).unwrap();
                (s.party, s.battle)
            } else {
                let s = emerald_live::read_emerald_live(&a, &b).unwrap();
                (s.party, s.battle)
            };
            assert!(strict_party.is_none() && strict_battle.is_none());
            let s = pair(game, &a, &b);
            assert_eq!(s, pair(game, &b, &a));
            assert_eq!(s["scene"]["kind"], "battle");
            assert_eq!(s["map"]["group"], 3);
            assert!(s["position"].is_null() && s["party_status"].is_null());
            assert_eq!(s["roster"][0]["species_index"], 277);
            assert!(s["player"]["badges"].is_object());
            assert_eq!(s["progress"]["game_cleared"], false);
            let p = &s["battle"]["player"];
            assert_eq!(p["moves"][0], 302);
            assert!(p["condition"]["pp"].is_null() && p["condition"]["hp"].is_null());
            assert_eq!(p["condition"]["max_hp"], 20);
            assert_eq!(p["condition"]["fainted"], false);
            let o = &s["battle"]["opponent"];
            assert_eq!(o["member"]["species_index"], 286);
            assert!(o["hp_band"].is_null() && o.get("hp").is_none() && o.get("moves").is_none());
            let compact = serde_json::to_string(&s).unwrap();
            assert!(!compact.contains("11111111") && !compact.contains("22222222"));

            b[l.active + 0x28] = 0;
            assert!(pair(game, &a, &b)["battle"]["player"]["condition"]["fainted"].is_null());
            let settled = pair(game, &b, &b);
            assert_eq!(settled["battle"]["player"]["condition"]["fainted"], true);
            assert!(settled["battle"]["player"]["condition"]["status"].is_null());
            assert_eq!(settled["battle"]["opponent"]["hp_band"], "low");
        }
    }

    #[test]
    fn raw_transitions_malformed_slots_and_unsafe_modes_do_not_leak() {
        for game in [Game::LeafGreen, Game::Emerald] {
            let l = layout(game);
            let a = raw(&l);
            for (at, value) in [
                (l.callback, l.field),
                (l.callback, 0),
                (l.active, 252),
                (l.active + 0x48, 11111112),
                (l.active + 0x28, 30 | (5 << 16)),
                (l.active + 0x58 + 0x14, 1 << 30),
                (l.flags, 8),
            ] {
                let mut b = a.clone();
                put(&mut b, at, value);
                let s = pair(game, &a, &b);
                assert_eq!(s["scene"]["kind"], "unknown");
                assert!(s.iter().all(|(key, v)| key == "scene" || v.is_null()));
            }
            for flags in [1, 2, 9, 0x8000_0000] {
                let mut bad = a.clone();
                put(&mut bad, l.flags, flags);
                let s = pair(game, &bad, &bad);
                assert!(s.iter().all(|(key, v)| key == "scene" || v.is_null()));
            }
            let mut field = a.clone();
            put(&mut field, l.callback, l.field);
            let mut damaged = field.clone();
            damaged[l.party + 0x56] = 0;
            damaged[0x26000] = 1;
            let moving = pair(game, &field, &damaged);
            assert_eq!(moving["map"]["id"], 4);
            assert!(moving["position"].is_null());
            assert_eq!(moving["roster"][0]["species_index"], 277);
            assert!(moving["party_status"][0]["hp"].is_null());
            assert_eq!(
                pair(game, &damaged, &damaged)["party_status"][0]["fainted"],
                true
            );
            damaged[l.party + 0x1c] ^= 1;
            assert!(pair(game, &field, &damaged)["roster"].is_null());
        }
    }
}
