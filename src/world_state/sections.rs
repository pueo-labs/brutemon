//! The allowlist for agent observations. Never serialize a complete observation,
//! a trainer, a monster, or free-form text supplied by a game or client.
use crate::{
    Result,
    campaign::{MilestoneStatus, evaluate_campaign},
    game::{
        Game, crystal_campaign::CRYSTAL_CAMPAIGN, crystal_facts::verify_story_agreement, methods,
    },
    observation::{Location, Observation, Pokemon, Scene},
    story::{StatusCondition, decode_gen2_status},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) const KEYS: &[&str] = &[
    "map",
    "player",
    "progress",
    "calendar",
    "roster",
    "inventory",
    "position",
    "navigation",
    "scene",
    "party_status",
    "battle",
];

fn known(obs: &Observation, key: &str) -> bool {
    !obs.unknown.contains_key(key)
}

fn consistent<T: PartialEq>(a: Option<T>, b: Option<T>) -> Option<T> {
    match (a, b) {
        (Some(a), Some(b)) if a != b => None,
        (a, b) => a.or(b),
    }
}

fn badges(mask: Option<u8>) -> Value {
    mask.map_or(Value::Null, |m| json!({"mask": m, "count": m.count_ones()}))
}

pub(super) fn kanto_player(mask: u8) -> Value {
    json!({"role": "trainer", "badges": {"kanto": badges(Some(mask))}})
}

fn player_progress(obs: &Observation, game: Game) -> (Value, Value) {
    let player = obs.player.as_ref().filter(|_| known(obs, "player"));
    let local = player.map(|p| p.badges);
    let facts = obs
        .story_facts
        .as_ref()
        .filter(|_| known(obs, "story_facts"));
    let regional = facts
        .and_then(|f| f.kanto_badges)
        .filter(|_| known(obs, "story_facts.kanto_badges"));
    let mut progress = Value::Null;
    let masks = match game {
        Game::Crystal => {
            let johto = if obs.story_facts.is_some() {
                facts
                    .and_then(|f| f.johto_badges)
                    .filter(|_| known(obs, "story_facts.johto_badges"))
                    .and_then(|m| consistent(Some(m), local))
            } else {
                local
            };
            let story = obs.story.as_ref().filter(|_| known(obs, "story"));
            let conflict = story
                .zip(facts)
                .is_some_and(|(s, f)| verify_story_agreement(s, f).is_err());
            if !conflict && (facts.is_some() || story.is_some()) {
                let campaign = facts.map(|facts| {
                    // Only the graph's own IDs may leave the process. Partial flag
                    // reads keep their verified entries. Missing proofs stay unknown.
                    let mut safe = facts.clone();
                    safe.johto_badges = johto;
                    safe.kanto_badges = regional;
                    if !known(obs, "story_facts.pokegear_flags") { safe.pokegear_flags = None; }
                    if !known(obs, "story_facts.indigo_fly_unlocked") { safe.indigo_fly_unlocked = None; }
                    let result = evaluate_campaign(CRYSTAL_CAMPAIGN, &safe);
                    let done: Vec<_> = CRYSTAL_CAMPAIGN.iter()
                        .filter(|m| result.statuses[m.id] == MilestoneStatus::Done)
                        .map(|m| m.id).collect();
                    json!({"done": done, "unlocked": result.unlocked_next,
                        "unknown": result.blocked_by_unknown, "pending_count": result.pending_count})
                });
                progress = json!({"story": story, "campaign": campaign});
            }
            json!({"johto": badges(johto), "kanto": badges(regional)})
        }
        Game::LeafGreen | Game::Emerald => {
            // Both GBA adapters use the shared second badge byte.
            if let Some(clear) = facts.and_then(|f| f.flag("game_cleared")) {
                progress = json!({"game_cleared": clear});
            }
            let region = if game == Game::Emerald {
                "hoenn"
            } else {
                "kanto"
            };
            json!({(region): badges(consistent(local, regional))})
        }
        _ => {
            if let Some(bits) = obs.towns_visited.filter(|_| known(obs, "towns_visited")) {
                progress = json!({"towns_visited_mask": bits});
            }
            return (local.map_or(Value::Null, kanto_player), progress);
        }
    };
    let player = if player.is_some() || masks.as_object().unwrap().values().any(|v| !v.is_null()) {
        json!({"role":"trainer", "badges": masks})
    } else {
        Value::Null
    };
    (player, progress)
}

pub(super) fn inventory(obs: &Observation, game: Game, money: Option<u32>) -> Value {
    let money = money.filter(|amount| *amount <= 999_999);
    let bag = obs.bag.as_ref().filter(|_| known(obs, "bag"));
    let pockets = obs.pockets.as_ref().filter(|_| known(obs, "pockets"));
    let items = pockets
        .and_then(|p| p.items.as_ref())
        .filter(|_| known(obs, "pockets.items"));
    let machines = pockets
        .and_then(|p| p.tm_hms.as_ref())
        .filter(|_| known(obs, "pockets.tm_hms"));
    // A newer independent pocket read takes precedence over a legacy bag.
    // Never backfill a failed read or pick one of two contradictory answers.
    let balls = bag.map(|b| &b.balls);
    let keys = bag.filter(|_| !game.gen1()).map(|b| &b.key_items);
    let (balls, keys) = if obs.pockets.is_some() {
        (
            pockets
                .and_then(|p| p.balls.as_ref())
                .filter(|_| known(obs, "pockets.balls"))
                .and_then(|p| consistent(Some(p), balls)),
            pockets
                .and_then(|p| p.key_items.as_ref())
                .filter(|_| known(obs, "pockets.key_items"))
                .and_then(|p| consistent(Some(p), keys)),
        )
    } else {
        (balls, keys)
    };
    if money.is_none() && items.is_none() && machines.is_none() && balls.is_none() && keys.is_none()
    {
        return Value::Null;
    }
    json!({"money":money,"items":items,"balls":balls,"key_items":keys,"tm_hms":machines})
}

fn valid_grid(rows: &[String]) -> bool {
    rows.len() == 9
        && rows.iter().enumerate().all(|(y, row)| {
            row.len() == 10
                && row.bytes().enumerate().all(|(x, b)| {
                    if (x, y) == (4, 4) {
                        b == b'@'
                    } else {
                        matches!(b, b'.' | b',' | b'#' | b'o')
                    }
                })
        })
}

fn identity(game: Game, mon: &Pokemon) -> Value {
    if mon.egg {
        return json!({"egg":true});
    }
    let name = match game {
        Game::Crystal if (1..=251).contains(&mon.species_index) => {
            Some(methods::species_name(mon.species_index))
        }
        _ if game.gen1() => crate::game::gen1_species_name(mon.species_index),
        _ => None,
    };
    json!({"species_index": mon.species_index, "species":name,"level":mon.level})
}

fn status(byte: u8) -> Option<&'static str> {
    // Never expose sleep counters or other hidden bits.
    Some(match decode_gen2_status(byte) {
        StatusCondition::Healthy => "healthy",
        StatusCondition::Asleep { .. } => "asleep",
        StatusCondition::Poisoned => "poisoned",
        StatusCondition::Burned => "burned",
        StatusCondition::Frozen => "frozen",
        StatusCondition::Paralyzed => "paralyzed",
        StatusCondition::Other(_) => return None,
    })
}

fn condition(mon: &Pokemon) -> Value {
    if mon.egg || mon.max_hp == 0 || mon.hp > mon.max_hp {
        return Value::Null;
    }
    json!({"hp": mon.hp, "max_hp":mon.max_hp,"status":status(mon.status),"fainted":mon.hp == 0,"pp":mon.moves.pp})
}

fn battle(obs: &Observation, game: Game) -> Value {
    if !known(obs, "battle") || obs.scene == Scene::Unknown {
        return Value::Null;
    }
    match (&obs.battle, obs.scene) {
        (None, Scene::Battle) => Value::Null,
        (None, _) => json!({"active":false}),
        (Some(b), Scene::Battle) if !b.opponent.egg && !b.player.egg => {
            // A coarse bar only. No opponent HP numbers, moves, stats or items.
            let enemy = &b.opponent;
            let bar = match (u32::from(enemy.hp), u32::from(enemy.max_hp)) {
                (_, 0) => None,
                (hp, max) if hp > max => None,
                (0, _) => Some("empty"),
                (hp, max) if hp * 5 <= max => Some("low"),
                (hp, max) if hp * 2 <= max => Some("half_or_less"),
                _ => Some("above_half"),
            };
            json!({"active":true,"kind":b.kind,
                "player":{"member":identity(game,&b.player),"moves":b.player.moves.ids,"condition":condition(&b.player)},
                "opponent":{"member":identity(game,enemy),"hp_band":bar,"status":status(enemy.status)}})
        }
        _ => Value::Null,
    }
}

pub(super) fn map(game: Game, loc: &Location) -> Value {
    let name = match (game, loc.map_group) {
        (Game::Crystal, Some(group)) => methods::map_name(group, loc.map_id),
        (_, None) if game.gen1() => crate::game::gen1_map_name(loc.map_id),
        _ => None,
    };
    json!({"group":loc.map_group,"id":loc.map_id,"name":name})
}

pub(super) fn roster(game: Game, party: &[Pokemon]) -> Value {
    let roster: Vec<_> = party
        .iter()
        .map(|m| {
            let mut member = identity(game, m);
            if !m.egg {
                member["moves"] = json!(m.moves.ids);
                member["held_item"] = json!(m.held_item);
            }
            member
        })
        .collect();
    Value::Array(roster)
}

pub(super) fn project(obs: &Observation) -> Result<BTreeMap<String, Value>> {
    let game = Game::from_id(&obs.game_id).ok_or("unrecognized observation game")?;
    let mut sections: BTreeMap<_, _> = KEYS.iter().map(|&k| (k.to_owned(), Value::Null)).collect();
    if !known(obs, "scene") {
        return Ok(sections);
    }
    // Crystal's Start menu runs as a script. A visible cursor is evidence
    // for its numbers only, not for free movement or a specific command.
    let menu_scene = matches!(
        obs.scene,
        Scene::Battle | Scene::TextOrMenu | Scene::OutsideMap
    ) || (game == Game::Crystal && obs.scene == Scene::Scripted);
    let menu = obs
        .menu
        .as_ref()
        .filter(|_| menu_scene && known(obs, "menu"));
    sections.insert(
        "scene".into(),
        json!({"kind":obs.scene,
        "menu":menu.map(|m|json!({"current_item":m.current_item,"max_item":(game != Game::Crystal).then_some(m.max_item), "evidence":"cursor_only"}))}),
    );
    sections.insert("battle".into(), battle(obs, game));
    if matches!(obs.scene, Scene::Unknown | Scene::OutsideMap) {
        return Ok(sections);
    }
    sections.insert("calendar".into(), super::calendar::project(obs));
    if let Some(loc) = obs.location.as_ref().filter(|_| known(obs, "location")) {
        sections.insert("map".into(), map(game, loc));
        sections.insert("position".into(),json!({"x":loc.x,"y":loc.y,
            "facing":obs.facing.filter(|_| known(obs,"facing")),"travel":obs.travel.filter(|_| known(obs,"travel"))}));
        if obs.scene == Scene::Overworld
            && known(obs, "map_view")
            && let Some(grid) = obs.map_view.as_ref().filter(|r| valid_grid(r))
        {
            sections.insert("navigation".into(), json!(grid));
        }
    }
    let (player, progress) = player_progress(obs, game);
    sections.insert("player".into(), player);
    sections.insert("progress".into(), progress);
    let money = obs
        .player
        .as_ref()
        .filter(|_| known(obs, "player"))
        .map(|p| p.money);
    sections.insert("inventory".into(), inventory(obs, game, money));
    if let Some(party) = obs
        .party
        .as_ref()
        .filter(|p| known(obs, "party") && p.len() <= 6)
    {
        sections.insert("roster".into(), roster(game, party));
        // During a fight party RAM can lag active HP, moves and PP. Never
        // associate a combatant to a party slot by ordering or species.
        if sections["battle"]["active"] == false {
            sections.insert(
                "party_status".into(),
                Value::Array(party.iter().map(condition).collect()),
            );
        }
    }
    Ok(sections)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        observation::{Facing, ItemCount, Location, Player, Story},
        story::{Pockets, StoryFacts},
        testkit,
    };

    #[test]
    fn corrupt_balance_does_not_invalidate_the_party_or_pockets() {
        let mut obs = crystal();
        let good = project(&obs).unwrap();
        assert!(!good["inventory"]["balls"].is_null());
        obs.player.as_mut().unwrap().money = 1_000_000;
        let projected = project(&obs).unwrap();
        let mut expected = good;
        expected.get_mut("inventory").unwrap()["money"] = Value::Null;
        assert_eq!(projected, expected);
        super::super::validation::validate(Game::Crystal, &projected).unwrap();
    }

    const SECRET: &str = "private-test-string";

    fn crystal() -> Observation {
        let mut mon = testkit::mon(155, [0xaa; 2], 15);
        mon.nickname = Some(SECRET.into());
        mon.species = Some(SECRET.into());
        let mut obs = testkit::overworld(vec![mon], 2);
        obs.game_id = Game::Crystal.id().into();
        obs.player = Some(Player {
            name: SECRET.into(),
            trainer_id: 65432,
            money: 1250,
            badges: 7,
        });
        obs.location = Some(Location {
            map_group: Some(24),
            map_id: 5,
            map: Some(SECRET.into()),
            x: 8,
            y: 6,
        });
        obs.facing = Some(Facing::Up);
        let mut rows = vec!["..........".to_owned(); 9];
        rows[4] = "#o,.@.....".into();
        obs.map_view = Some(rows);
        obs.area = Some(vec![SECRET.into()]);
        obs.unknown.insert(SECRET.into(), SECRET.into());
        obs.story_facts = Some(StoryFacts {
            johto_badges: Some(7),
            kanto_badges: Some(0),
            flags: BTreeMap::from([(SECRET.into(), true)]),
            ..Default::default()
        });
        obs
    }

    #[test]
    fn crystal_scripted_menu_only_exposes_verified_cursor_numbers() {
        let mut obs = crystal();
        obs.scene = Scene::Scripted;
        obs.menu = Some(crate::observation::Menu {
            cursor_line: SECRET.into(),
            current_item: 2,
            max_item: 0,
        });
        let view = project(&obs).unwrap();
        assert_eq!(
            view["scene"],
            json!({
                "kind": "scripted", "menu": {"current_item": 2, "max_item": null, "evidence":"cursor_only"}
            })
        );
        assert!(view["navigation"].is_null());
        obs.unknown.insert("menu".into(), SECRET.into());
        assert!(project(&obs).unwrap()["scene"]["menu"].is_null());
    }

    #[test]
    fn a_fainted_party_member_has_a_separate_condition_from_its_ailment() {
        let mut obs = crystal();
        let lead = &mut obs.party.as_mut().unwrap()[0];
        lead.hp = 0;
        lead.status = 0;
        let view = project(&obs).unwrap();
        assert_eq!(view["party_status"][0]["hp"], 0);
        assert_eq!(view["party_status"][0]["fainted"], true);
        obs.party.as_mut().unwrap()[0].hp = 1;
        assert_eq!(project(&obs).unwrap()["party_status"][0]["fainted"], false);
    }

    #[test]
    fn map_and_roster_are_separate_from_movement_and_damage() {
        let mut obs = crystal();
        let before = project(&obs).unwrap();
        assert_eq!(before.len(), KEYS.len());
        assert_eq!(before["map"]["name"], "ELMS_LAB");
        assert_eq!(before["navigation"][4], "#o,.@.....");
        assert_eq!(before["player"]["badges"]["johto"]["count"], 3);
        assert_eq!(before["player"]["badges"]["kanto"]["count"], 0);
        assert_eq!(before["inventory"]["money"], 1250);
        assert_eq!(before["roster"][0]["species"], "Cyndaquil");
        assert_eq!(before["party_status"][0]["pp"][0], 35);
        assert_eq!(before["progress"]["campaign"]["done"][0], "C1");
        assert_eq!(before["battle"], json!({"active":false}));
        obs.location.as_mut().unwrap().x += 1;
        obs.party.as_mut().unwrap()[0].hp -= 1;
        let after = project(&obs).unwrap();
        for key in KEYS {
            assert_eq!(
                before[*key] != after[*key],
                matches!(*key, "position" | "party_status"),
                "{key}"
            );
        }
    }

    #[test]
    fn no_raw_strings_egg_contents_or_opponent_details() {
        let mut obs = crystal();
        let mut egg = testkit::mon(251, [0xff; 2], 17);
        egg.egg = true;
        obs.party.as_mut().unwrap().push(egg);
        let safe = project(&obs).unwrap();
        assert_eq!(safe["roster"][1], json!({"egg":true}));
        assert!(safe["party_status"][1].is_null());
        let mut enemy = testkit::mon(19, [0xbb; 2], 13);
        enemy.status = 5;
        enemy.moves.ids = [244; 4];
        let mut fight = testkit::battle(&obs, enemy, &["▶ private-test-string"]);
        let live = project(&fight).unwrap();
        for data in [&safe, &live] {
            let text = serde_json::to_string(data).unwrap();
            for token in [
                SECRET,
                "65432",
                "trainer_id",
                "nickname",
                "dvs",
                "stats",
                "experience",
                "shiny",
                "251",
                "244",
            ] {
                assert!(!text.contains(token), "{token}");
            }
        }
        assert_eq!(live["scene"]["menu"]["current_item"], 1);
        assert!(live["navigation"].is_null());
        assert!(live["party_status"].is_null());
        assert_eq!(
            live["battle"]["opponent"],
            json!({
                "member":{"species_index":19,"species":methods::species_name(19),"level":3},
                "hp_band":"above_half","status":"asleep"
            })
        );
        assert_eq!(live["battle"]["player"]["condition"]["hp"], 15);
        fight.battle = None;
        assert!(project(&fight).unwrap()["battle"].is_null());
        obs.unknown.insert("battle".into(), SECRET.into());
        assert!(project(&obs).unwrap()["battle"].is_null());
    }

    #[test]
    fn failed_reads_clear_dependent_sections_without_erasing_verified_zeros() {
        let mut obs = crystal();
        obs.pockets = Some(Pockets {
            items: Some(vec![]),
            balls: Some(vec![]),
            ..Default::default()
        });
        obs.map_view.as_mut().unwrap()[0] = "abcdef1234".into();
        obs.story_facts.as_mut().unwrap().johto_badges = Some(0);
        let s = project(&obs).unwrap();
        assert!(s["player"]["badges"]["johto"].is_null());
        assert_eq!(s["progress"]["campaign"]["unknown"][0], "C1");
        assert!(s["navigation"].is_null());
        assert_eq!(s["inventory"]["items"], json!([]));
        assert!(s["inventory"]["balls"].is_null());
        assert!(s["inventory"]["key_items"].is_null());
        obs.story = Some(Story::default());
        obs.story_facts
            .as_mut()
            .unwrap()
            .flags
            .insert("gave_mystery_egg".into(), true);
        obs.unknown.insert("party".into(), SECRET.into());
        obs.unknown.insert("location".into(), SECRET.into());
        let s = project(&obs).unwrap();
        for key in [
            "map",
            "position",
            "navigation",
            "roster",
            "party_status",
            "progress",
        ] {
            assert!(s[key].is_null(), "{key}");
        }
        obs.scene = Scene::Unknown;
        let s = project(&obs).unwrap();
        assert!(s.iter().all(|(k, v)| k == "scene" || v.is_null()));
    }

    #[test]
    fn regional_masks_and_unread_key_pockets_are_not_inferred_from_other_games() {
        let obs = testkit::overworld(vec![testkit::mon(1, [0; 2], 7)], 0);
        let yellow = project(&obs).unwrap();
        assert_eq!(yellow["map"]["name"], "ROUTE_1");
        assert_eq!(yellow["roster"][0]["species"], "Rhydon");
        assert_eq!(yellow["inventory"]["balls"], json!([]));
        assert!(yellow["inventory"]["key_items"].is_null());
        assert!(yellow["progress"].get("campaign").is_none());
        let mut obs = crystal();
        obs.game_id = Game::Emerald.id().into();
        obs.story_facts.as_mut().unwrap().kanto_badges = Some(7);
        let emerald = project(&obs).unwrap();
        assert_eq!(
            emerald["player"]["badges"],
            json!({"hoenn":{"mask":7,"count":3}})
        );
        assert!(emerald["map"]["name"].is_null());
        assert!(emerald["roster"][0]["species"].is_null());
    }

    #[test]
    fn full_roster_and_pockets_fit_the_compact_budget() {
        let mut obs = crystal();
        obs.party = Some(vec![testkit::mon(155, [0xaa; 2], 15); 6]);
        let stacks = |n: u8| Some((1..=n).map(|item| ItemCount { item, count: 99 }).collect());
        obs.bag = None;
        obs.pockets = Some(Pockets {
            items: stacks(20),
            key_items: Some((1..=25).collect()),
            balls: stacks(12),
            tm_hms: stacks(57),
        });
        obs.story = Some(Story::default());
        let s = project(&obs).unwrap();
        assert_eq!(s["inventory"]["tm_hms"][56]["count"], 99);
        assert!(serde_json::to_vec(&s).unwrap().len() < 7 * 1024);
    }
}
