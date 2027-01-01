//! Incoming display packets replace whole sections, including explicit
//! nulls. Never pass through additional nested keys, game text or private
//! record fields. Valid shape alone establishes no trust or authority.
use crate::{
    game::{
        self, Game, crystal_campaign::CRYSTAL_CAMPAIGN, crystal_facts,
        leafgreen_live::BattleControl, methods,
    },
    observation::{BattleKind, Facing, GameClock, Story, Travel},
    story::Weekday,
};
use serde::Deserialize;
use serde_json::{Value, json};

/// Unlike serde_json::Value, reject repeated object members at every depth.
/// A relay must never interpret a replacement differently from its viewer.
pub(super) struct WireValue(pub(super) Value);

impl<'de> Deserialize<'de> for WireValue {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::{Error, MapAccess, SeqAccess, Visitor};
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = WireValue;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("an integer, string, boolean, null, array or unambiguous object")
            }
            fn visit_unit<E: Error>(self) -> Result<WireValue, E> {
                Ok(WireValue(Value::Null))
            }
            fn visit_bool<E: Error>(self, v: bool) -> Result<WireValue, E> {
                Ok(WireValue(v.into()))
            }
            fn visit_i64<E: Error>(self, v: i64) -> Result<WireValue, E> {
                Ok(WireValue(v.into()))
            }
            fn visit_u64<E: Error>(self, v: u64) -> Result<WireValue, E> {
                Ok(WireValue(v.into()))
            }
            fn visit_str<E: Error>(self, v: &str) -> Result<WireValue, E> {
                Ok(WireValue(v.into()))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<WireValue, A::Error> {
                let mut values = Vec::new();
                while let Some(WireValue(v)) = items.next_element()? {
                    values.push(v);
                }
                Ok(WireValue(Value::Array(values)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<WireValue, A::Error> {
                let mut values = serde_json::Map::new();
                while let Some(key) = map.next_key::<String>()? {
                    if values.contains_key(&key) {
                        return Err(A::Error::custom("Duplicate world field"));
                    }
                    values.insert(key, map.next_value::<WireValue>()?.0);
                }
                Ok(WireValue(Value::Object(values)))
            }
        }
        d.deserialize_any(Read)
    }
}

pub(super) fn validate(game: Game, sections: &super::Sections) -> crate::Result<()> {
    for (key, v) in sections {
        if !super::sections::KEYS.contains(&key.as_str()) {
            return Err("Unsupported world section".into());
        }
        if v.is_null() {
            continue;
        }
        let valid = match key.as_str() {
            "map" => map(game, v),
            "position" => position(game, v),
            "navigation" => !game.gen3() && grid(v),
            "scene" => scene(game, v),
            "player" => player(game, v),
            "progress" => progress(game, v),
            "calendar" => game == Game::Crystal && calendar(v),
            "inventory" => inventory(game, v),
            "roster" => list(v, 6, |m| roster_slot(game, m)),
            "party_status" => list(v, 6, |s| s.is_null() || condition(game, s)),
            "battle" => battle(game, v),
            _ => false,
        };
        if !valid {
            // This can cross the same boundary as the original packet.
            return Err("Invalid world section contents".into());
        }
    }
    Ok(())
}

fn fields(v: &Value, keys: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|obj| obj.len() == keys.len() && keys.iter().all(|k| obj.contains_key(*k)))
}

fn list(v: &Value, limit: usize, accept: impl FnMut(&Value) -> bool) -> bool {
    v.as_array()
        .is_some_and(|a| a.len() <= limit && a.iter().all(accept))
}

fn number(v: &Value, min: u64, max: u64) -> bool {
    v.as_u64().is_some_and(|n| (min..=max).contains(&n))
}

fn byte(v: &Value) -> Option<u8> {
    v.as_u64()?.try_into().ok()
}

// Only literal enum names. Serde can also read some enums from objects.
fn tag<T: serde::de::DeserializeOwned>(v: &Value) -> bool {
    v.is_string() && T::deserialize(v).is_ok()
}

fn map(game: Game, v: &Value) -> bool {
    let Some(id) = byte(&v["id"]) else {
        return false;
    };
    let group = &v["group"];
    let name = match game {
        Game::Crystal if group.is_null() => None,
        Game::Crystal => {
            let Some(group) = byte(group) else {
                return false;
            };
            methods::map_name(group, id)
        }
        Game::LeafGreen | Game::Emerald if byte(group).is_some() => None,
        _ if game.gen1() && group.is_null() => game::gen1_map_name(id),
        _ => return false,
    };
    fields(v, &["group", "id", "name"]) && v["name"] == json!(name)
}

fn position(game: Game, v: &Value) -> bool {
    let coordinate = |n: &Value| {
        if game.gen3() {
            n.as_i64().is_some_and(|x| i16::try_from(x).is_ok())
        } else {
            byte(n).is_some()
        }
    };
    fields(v, &["x", "y", "facing", "travel"])
        && coordinate(&v["x"])
        && coordinate(&v["y"])
        && (v["facing"].is_null() || game == Game::Crystal && tag::<Facing>(&v["facing"]))
        && (v["travel"].is_null() || game == Game::Crystal && tag::<Travel>(&v["travel"]))
}

fn grid(v: &Value) -> bool {
    let Some(rows) = v.as_array() else {
        return false;
    };
    // A no-grid replacement is also represented by [] in cache clients.
    rows.is_empty()
        || rows.len() == 9
            && rows.iter().enumerate().all(|(y, row)| {
                row.as_str().is_some_and(|s| {
                    s.len() == 10
                        && s.bytes().enumerate().all(|(x, cell)| {
                            if (x, y) == (4, 4) {
                                cell == b'@'
                            } else {
                                matches!(cell, b'.' | b',' | b'#' | b'o')
                            }
                        })
                })
            })
}

fn scene(game: Game, v: &Value) -> bool {
    let menu = &v["menu"];
    let Some(kind) = v["kind"].as_str() else {
        return false;
    };
    if game.gen3() {
        return menu.is_null()
            && match kind {
                "overworld" => {
                    fields(v, &["kind", "menu", "accepts_movement"])
                        && v["accepts_movement"].is_boolean()
                }
                "battle" | "unknown" => fields(v, &["kind", "menu"]),
                _ => false,
            };
    }
    if !fields(v, &["kind", "menu"]) {
        return false;
    }
    let cursor_allowed = match kind {
        "outside_map" | "battle" | "text_or_menu" => true,
        "scripted" => game == Game::Crystal,
        "overworld" | "unknown" => false,
        _ => return false,
    };
    menu.is_null()
        || (cursor_allowed
            && fields(menu, &["current_item", "max_item", "evidence"])
            && menu["evidence"] == "cursor_only"
            && byte(&menu["current_item"]).is_some()
            && if game == Game::Crystal {
                menu["max_item"].is_null()
            } else {
                byte(&menu["max_item"]).is_some()
            })
}

fn player(game: Game, v: &Value) -> bool {
    let regions: &[&str] = match game {
        Game::Crystal => &["johto", "kanto"],
        Game::Emerald => &["hoenn"],
        _ => &["kanto"],
    };
    let badges = &v["badges"];
    fields(v, &["role", "badges"])
        && v["role"] == "trainer"
        && fields(badges, regions)
        && regions.iter().all(|region| {
            let b = &badges[*region];
            (game == Game::Crystal && b.is_null())
                || (fields(b, &["mask", "count"])
                    && byte(&b["mask"]).is_some_and(|n| b["count"] == n.count_ones()))
        })
}

fn progress(game: Game, v: &Value) -> bool {
    match game {
        Game::Crystal => {
            let story = &v["story"];
            fields(v, &["story", "campaign"])
                && (story.is_null() || story.is_object() && Story::deserialize(story).is_ok())
                && (v["campaign"].is_null() || campaign(&v["campaign"]))
        }
        Game::LeafGreen | Game::Emerald => {
            fields(v, &["game_cleared"]) && v["game_cleared"].is_boolean()
        }
        _ => {
            fields(v, &["towns_visited_mask"])
                && number(&v["towns_visited_mask"], 0, u16::MAX.into())
        }
    }
}

fn campaign(v: &Value) -> bool {
    if !fields(v, &["done", "unlocked", "unknown", "pending_count"]) {
        return false;
    }
    let total = CRYSTAL_CAMPAIGN.len();
    let mut seen = [false; CRYSTAL_CAMPAIGN.len()];
    let mut pending = total;
    for key in ["done", "unknown", "unlocked"] {
        let Some(ids) = v[key].as_array().filter(|ids| ids.len() <= total) else {
            return false;
        };
        // The producer enumerates each list in graph order. A milestone
        // cannot be in more than one of these three sets.
        let mut next = 0;
        for id in ids {
            let Some(offset) = CRYSTAL_CAMPAIGN[next..]
                .iter()
                .position(|m| Some(m.id) == id.as_str())
            else {
                return false;
            };
            let index = next + offset;
            if seen[index] {
                return false;
            }
            seen[index] = true;
            next = index + 1;
        }
        if key != "unlocked" {
            pending -= ids.len();
        }
    }
    v["pending_count"] == pending
}

fn calendar(v: &Value) -> bool {
    let (Ok(weekday), Some(hour), Some(minute)) = (
        Weekday::deserialize(&v["weekday"]),
        byte(&v["hour"]),
        byte(&v["minute"]),
    ) else {
        return false;
    };
    let clock = GameClock {
        weekday,
        hour,
        minute,
    };
    let Some(period) = clock.crystal_period() else {
        return false;
    };
    *v == super::calendar::describe(clock, period)
}

fn inventory(game: Game, v: &Value) -> bool {
    let wide = game.gen3();
    let base = [
        "money",
        "items",
        "balls",
        "key_items",
        "tm_hms",
        "coins",
        "berries",
    ];
    let keys = if wide { &base[..] } else { &base[..5] };
    if !fields(v, keys)
        || !(v["money"].is_null() || number(&v["money"], 0, 999_999))
        || !(v["coins"].is_null() || number(&v["coins"], 0, 9_999))
    {
        return false;
    }
    // Counts mirror the distinct slot allocations in the live readers.
    let (items, balls, key_items, machines, berries) = match game {
        Game::LeafGreen => (42, 13, 30, 58, 43),
        Game::Emerald => (30, 16, 30, 64, 46),
        Game::Crystal => (
            crystal_facts::MAX_ITEMS,
            crystal_facts::MAX_BALLS,
            crystal_facts::MAX_KEY_ITEMS,
            crystal_facts::NUM_TMS_HMS,
            0,
        ),
        _ => (0, 20, 0, 0, 0),
    };
    let item = |id: &Value| number(id, 1, if wide { u16::MAX.into() } else { 254 });
    let stacks = |key: &str, size: usize| {
        v[key].is_null()
            || size > 0
                && list(&v[key], size, |s| {
                    fields(s, &["item", "count"])
                        && item(&s["item"])
                        && number(&s["count"], 1, if wide { 999 } else { 99 })
                })
    };
    stacks("items", items)
        && stacks("balls", balls)
        && stacks("tm_hms", machines)
        && stacks("berries", berries)
        && (v["key_items"].is_null() || key_items > 0 && list(&v["key_items"], key_items, item))
}

fn identity(game: Game, v: &Value) -> bool {
    let Some(id) = v["species_index"].as_u64() else {
        return false;
    };
    if !number(&v["level"], 1, 100) {
        return false;
    }
    match game {
        Game::Emerald | Game::LeafGreen => {
            matches!(id, 1..=251 | 277..=411) && v["species"].is_null()
        }
        Game::Crystal => (1..=251).contains(&id) && v["species"] == methods::species_name(id as u8),
        _ => byte(&v["species_index"])
            .and_then(game::gen1_species_name)
            .is_some_and(|s| v["species"] == s),
    }
}

fn four(v: &Value, max: u64) -> bool {
    v.as_array()
        .is_some_and(|a| a.len() == 4 && a.iter().all(|n| number(n, 0, max)))
}

fn moves(game: Game, v: &Value) -> bool {
    if game.gen3() {
        v.is_null() || four(v, u16::MAX.into())
    } else {
        four(v, u8::MAX.into())
    }
}

fn roster_slot(game: Game, v: &Value) -> bool {
    if v.is_null() {
        return game.gen3();
    }
    if v.get("egg").is_some() {
        return !game.gen1() && fields(v, &["egg"]) && v["egg"] == true;
    }
    let held = &v["held_item"];
    let max = if game.gen3() {
        u16::MAX.into()
    } else {
        u8::MAX.into()
    };
    fields(
        v,
        &["species_index", "species", "level", "held_item", "moves"],
    ) && identity(game, v)
        && moves(game, &v["moves"])
        && (held.is_null() || !game.gen1() && number(held, 0, max))
}

fn status(v: &Value) -> bool {
    v.is_null()
        || matches!(
            v.as_str(),
            Some("healthy" | "asleep" | "poisoned" | "burned" | "frozen" | "paralyzed")
        )
}

fn condition(game: Game, v: &Value) -> bool {
    let wide = game.gen3();
    let (hp, max, faint, pp) = (&v["hp"], &v["max_hp"], &v["fainted"], &v["pp"]);
    fields(v, &["hp", "max_hp", "status", "fainted", "pp"])
        && status(&v["status"])
        && (number(max, 1, u16::MAX.into()) || wide && max.is_null())
        && (faint.is_boolean() || wide && faint.is_null())
        && (four(pp, if wide { 255 } else { 63 }) || wide && pp.is_null())
        && (wide && hp.is_null()
            || number(hp, 0, max.as_u64().unwrap_or(u16::MAX.into())) && *faint == (*hp == 0))
        && (!wide || *faint != true || v["status"].is_null())
}

fn battle(game: Game, v: &Value) -> bool {
    if v["active"] == false {
        return fields(v, &["active"]);
    }
    let player = &v["player"];
    let opponent = &v["opponent"];
    let member = |m: &Value| fields(m, &["species_index", "species", "level"]) && identity(game, m);
    if v["active"] != true
        || !fields(player, &["member", "moves", "condition"])
        || !member(&player["member"])
        || !member(&opponent["member"])
        || !moves(game, &player["moves"])
        || !(player["condition"].is_null() || condition(game, &player["condition"]))
        || !status(&opponent["status"])
        || !(opponent["hp_band"].is_null()
            || matches!(
                opponent["hp_band"].as_str(),
                Some("empty" | "low" | "half_or_less" | "above_half")
            ))
    {
        return false;
    }
    if game.gen3() {
        fields(v, &["active", "control", "player", "opponent"])
            && (v["control"].is_null() || tag::<BattleControl>(&v["control"]))
            && fields(opponent, &["member", "hp_band", "status", "fainted"])
            && (opponent["fainted"].is_null() || opponent["fainted"].is_boolean())
            && (opponent["hp_band"].is_null()
                || opponent["fainted"] == (opponent["hp_band"] == "empty"))
            && (opponent["fainted"] != true || opponent["status"].is_null())
    } else {
        fields(v, &["active", "kind", "player", "opponent"])
            && tag::<BattleKind>(&v["kind"])
            && fields(opponent, &["member", "hp_band", "status"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        control::Owner,
        observation::{Location, Policy},
        story::StoryFacts,
        testkit,
        world_state::{Cache, Cursor, Kind, Packet, Sections, sections},
    };

    fn check(game: Game, key: &str, value: Value) -> bool {
        validate(game, &Sections::from([(key.into(), value)])).is_ok()
    }

    fn crystal() -> Sections {
        let mut egg = testkit::mon(251, [0; 2], 15);
        egg.egg = true;
        let mut obs = testkit::overworld(vec![testkit::mon(155, [0; 2], 13), egg], 4);
        obs.game_id = Game::Crystal.id().into();
        obs.location = Some(Location {
            map_group: Some(24),
            map_id: 5,
            map: None,
            x: 4,
            y: 6,
        });
        obs.travel = Some(Travel::OnFoot);
        obs.facing = Some(Facing::Left);
        let weekday = Weekday::Friday;
        let clock = GameClock {
            weekday,
            hour: 23,
            minute: 59,
        };
        obs.game_clock = Some(clock);
        obs.time_of_day = clock.crystal_period();
        obs.story = Some(Story::default());
        obs.story_facts = Some(StoryFacts {
            johto_badges: Some(1),
            weekday: Some(weekday),
            pokegear_flags: Some(crystal_facts::POKEGEAR_CLOCK),
            ..Default::default()
        });
        let mut grid = vec!["..........".to_owned(); 9];
        grid[4] = "#o,.@.....".into();
        obs.map_view = Some(grid);
        let field = sections::project(&obs).unwrap();
        validate(Game::Crystal, &field).unwrap();
        let mut fight = testkit::battle(&obs, testkit::mon(19, [0; 2], 10), &[]);
        fight.menu = Some(crate::observation::Menu {
            cursor_line: "hidden".into(),
            current_item: 1,
            max_item: 0,
        });
        let live = sections::project(&fight).unwrap();
        validate(Game::Crystal, &live).unwrap();
        let mut all = field;
        for key in ["battle", "scene"] {
            all.insert(key.into(), live[key].clone());
        }
        all
    }

    #[test]
    fn reject_additional_fields_at_every_depth_and_arbitrary_leaf_text() {
        let sample = crystal();
        for (key, section) in &sample {
            assert!(check(Game::Crystal, key, Value::Null));
            assert!(check(Game::Crystal, key, section.clone()));
            let mut paths = vec![String::new()];
            while let Some(path) = paths.pop() {
                let mut touched = section.clone();
                let value = touched.pointer_mut(&path).unwrap();
                match value {
                    Value::Array(a) => {
                        paths.extend((0..a.len()).map(|i| format!("{path}/{i}")));
                        a.push(json!("private"));
                    }
                    Value::Object(obj) => {
                        paths.extend(obj.keys().map(|k| format!("{path}/{k}")));
                        obj.insert("private".into(), Value::Null);
                    }
                    _ => *value = json!("private"),
                }
                assert!(!check(Game::Crystal, key, touched), "{key}{path}");
            }
        }
        assert!(!check(Game::Crystal, "private", Value::Null));
    }

    #[test]
    fn enforce_numeric_limits_slot_counts_and_canonical_names() {
        let sample = crystal();
        for (key, path, value) in [
            ("roster", "/0/species", json!("Pikachu")),
            ("roster", "/0/moves", json!([0, 0, 0, 256])),
            ("roster", "/0/level", json!(101)),
            ("roster", "/1", json!({"egg":true,"species_index":251})),
            ("map", "/name", json!("ROUTE_29")),
            ("position", "/x", json!(-1)),
            ("inventory", "/money", json!(1_000_000)),
            ("inventory", "/balls/0/count", json!(100)),
            ("inventory", "/key_items", json!(vec![1; 26])),
            ("party_status", "/0/pp", json!([1, 2, 3])),
            ("party_status", "/0/hp", json!(21)),
            ("party_status", "/0/fainted", json!(true)),
            ("calendar", "/hour", json!(24)),
            ("calendar", "/minute_ticks_to_midnight", json!(2)),
            ("calendar", "/event_availability", json!(true)),
            ("player", "/badges/johto/count", json!(2)),
            ("scene", "/menu/max_item", json!(0)),
            ("progress", "/campaign/done", json!(["C1", "C1"])),
            ("progress", "/campaign/pending_count", json!(u64::MAX)),
            ("navigation", "/4", json!("..........")),
        ] {
            let mut bad = sample[key].clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert!(!check(Game::Crystal, key, bad), "{key}{path}");
        }
        assert!(!check(
            Game::Crystal,
            "roster",
            json!(vec![sample["roster"][0].clone(); 7])
        ));
    }

    #[test]
    fn wide_and_partially_unread_advance_fields_stay_displayable() {
        let mon = json!({"species_index":277,"species":null,"level":24});
        let battle = json!({"active":true,"control":"choose_move",
            "player":{"member":mon,"moves":[301,0,0,0],"condition":{"hp":null,"fainted":false,"max_hp":410,"status":null,"pp":null}},
            "opponent":{"member":mon,"hp_band":null,"fainted":null,"status":null}});
        let inv = json!({"money":0,"coins":null,"items":[{"item":301,"count":405}],"key_items":[302],"balls":[],"tm_hms":null,"berries":[]});
        for game in [Game::LeafGreen, Game::Emerald] {
            assert!(check(
                game,
                "position",
                json!({"x":353,"y":-1,"facing":null,"travel":null})
            ));
            assert!(check(game, "inventory", inv.clone()));
            assert!(check(
                game,
                "roster",
                json!([null,{"egg":true},{"species":null,"species_index":277,"level":24,"moves":null,"held_item":311}])
            ));
            assert!(check(game, "battle", battle.clone()));
            for (path, value) in [
                ("/opponent/member/species_index", json!(252)),
                ("/opponent/member/species", json!("Treecko")),
                ("/player/moves/0", json!(65536)),
                ("/control", json!("attack")),
            ] {
                let mut bad = battle.clone();
                *bad.pointer_mut(path).unwrap() = value;
                assert!(!check(game, "battle", bad));
            }
            for hidden in ["moves", "hp", "trainer_id"] {
                let mut bad = battle.clone();
                bad["opponent"][hidden] = json!(1);
                assert!(!check(game, "battle", bad));
            }
        }
    }

    #[test]
    fn cache_rejects_private_nested_fields_in_both_snapshots_and_deltas() {
        for game in [Game::Yellow, Game::Red, Game::Blue] {
            let mut obs = testkit::overworld(vec![testkit::mon(84, [0; 2], 20)], 1);
            obs.game_id = game.id().into();
            let cursor = Cursor {
                stream_id: "worker".into(),
                game_id: obs.game_id.clone(),
                sequence: 1,
                epoch: 1,
                revision: 1,
                owner: Owner::Agent,
                frame: 1,
                policy: Policy::MemoryAssisted,
            };
            let mut first = Packet::new(cursor, Kind::Snapshot);
            first.sections = sections::project(&obs).unwrap();
            let mut reader = Cache::default();
            reader.apply(&serde_json::to_vec(&first).unwrap()).unwrap();
            let mut bad = first.clone();
            bad.sections.get_mut("roster").unwrap()[0]["nickname"] = json!("private");
            assert!(
                Cache::default()
                    .apply(&serde_json::to_vec(&bad).unwrap())
                    .is_err()
            );
            bad.kind = Kind::Delta;
            bad.base_sequence = Some(1);
            bad.cursor.sequence = 2;
            bad.cursor.frame = 2;
            bad.sections.retain(|k, _| k == "roster");
            assert!(reader.apply(&serde_json::to_vec(&bad).unwrap()).is_err());
            assert!(reader.latest().is_none());
        }
    }
}
