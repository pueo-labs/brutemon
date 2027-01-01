use super::*;
use crate::{
    observation::{Player, Scene},
    testkit::{mon, overworld},
};
use serde_json::json;

fn observation(frame: u64) -> Observation {
    let mut obs = overworld(vec![mon(84, [0xab, 0xbc], 20)], 3);
    obs.frame = frame;
    obs.game_id = Game::Yellow.id().into();
    obs.player = Some(Player {
        name: "private-name".into(),
        trainer_id: 36974,
        badges: 1,
        money: 1234,
    });
    obs
}

fn cursor(sequence: u64, frame: u64) -> Cursor {
    Cursor {
        stream_id: "worker-1".into(),
        game_id: Game::Yellow.id().into(),
        sequence,
        epoch: 2,
        revision: 3,
        owner: Owner::Agent,
        frame,
        policy: Policy::MemoryAssisted,
    }
}

fn wire(packet: &Packet) -> Vec<u8> {
    let bytes = serde_json::to_vec(packet).unwrap();
    assert!(bytes.len() < MAX_BYTES);
    assert!(!String::from_utf8_lossy(&bytes).contains("private-name"));
    bytes
}

fn world(sequence: u64, obs: &Observation) -> World {
    World::capture(cursor(sequence, obs.frame), obs).unwrap()
}

#[test]
fn walking_hp_and_inventory_changes_have_independent_updates() {
    let mut obs = observation(42);
    let mut state = world(1, &obs);
    let initial = Packet::between(None, &state).unwrap();
    let mut cache = Cache::default();
    cache.apply(&wire(&initial)).unwrap();
    assert_eq!(cache.latest(), Some(&state));
    assert_eq!(initial.kind, Kind::Snapshot);
    obs.frame += 2;
    assert!(Packet::between(Some(&state), &world(2, &obs)).is_none());

    let mut update = |sample: &Observation, key: &str| {
        let next = world(state.cursor.sequence + 1, sample);
        let event = Packet::between(Some(&state), &next).unwrap();
        assert_eq!(event.kind, Kind::Delta);
        assert_eq!(event.base_sequence, Some(state.cursor.sequence));
        assert_eq!(event.sections.keys().collect::<Vec<_>>(), [key]);
        assert!(wire(&event).len() < wire(&initial).len());
        cache.apply(&wire(&event)).unwrap();
        assert_eq!(cache.latest(), Some(&next));
        state = next;
    };
    obs.location.as_mut().unwrap().x += 1;
    update(&obs, "position");
    obs.frame += 1;
    obs.party.as_mut().unwrap()[0].hp -= 2;
    update(&obs, "party_status");
    obs.frame += 2;
    obs.player.as_mut().unwrap().money = 10;
    update(&obs, "inventory");
    obs.frame += 2;
    obs.player.as_mut().unwrap().badges |= 2;
    update(&obs, "player");
    obs.frame += 1;
    obs.scene = Scene::Unknown;
    let next = world(state.cursor.sequence + 1, &obs);
    let clear = Packet::between(Some(&state), &next).unwrap();
    for key in ["position", "roster", "party_status", "inventory"] {
        assert_eq!(clear.sections.get(key), Some(&Value::Null), "{key}");
    }
    cache.apply(&wire(&clear)).unwrap();
    assert_eq!(cache.latest(), Some(&next));
}

#[test]
fn nested_duplicates_do_not_hide_behind_a_valid_replacement() {
    let start = world(1, &observation(400));
    let initial = wire(&Packet::between(None, &start).unwrap());
    let text = String::from_utf8(initial.clone()).unwrap();
    let duplicate = text.replacen(r#""hp":"#, r#""h\u0070":12,"hp":"#, 1);
    assert_ne!(text, duplicate);
    let mut cache = Cache::default();
    assert!(cache.apply(duplicate.as_bytes()).is_err());
    assert!(cache.latest().is_none());
    cache.apply(&initial).unwrap();
    assert_eq!(cache.latest(), Some(&start));
}

#[test]
fn a_silent_game_expires_and_a_late_delta_needs_a_replacement_view() {
    let start = world(1, &observation(400));
    let mut next = world(2, &observation(401));
    next.sections.insert("inventory".into(), Value::Null);
    let initial = wire(&Packet::between(None, &start).unwrap());
    let delta = wire(&Packet::between(Some(&start), &next).unwrap());
    let mut cache = Cache::default();
    cache.apply(&initial).unwrap();
    assert!(cache.latest().is_some());
    cache.observed = Some(cache.observed.unwrap() - MAX_AGE);
    assert!(cache.latest().is_none());
    assert!(cache.apply(&delta).is_err());
    assert!(cache.apply(&initial).is_err());
    next.cursor.sequence = 3;
    let replace = wire(&Packet::between(None, &next).unwrap());
    cache.apply(&replace).unwrap();
    assert_eq!(cache.latest(), Some(&next));
    cache.invalidate();
    assert!(cache.latest().is_none());
    assert!(cache.apply(&replace).is_err());
}

#[test]
fn a_lost_base_restore_or_handoff_cannot_splice_an_old_world_into_the_view() {
    let first = world(1, &observation(400));
    let initial = Packet::between(None, &first).unwrap();
    let mut second = world(2, &observation(450));
    second.sections.insert("navigation".into(), json!([]));
    let mut third = second.clone();
    third.cursor.sequence = 3;
    third.cursor.frame = 500;
    third.sections.insert("navigation".into(), Value::Null);
    let delta = Packet::between(Some(&second), &third).unwrap();
    let mut cache = Cache::default();
    assert!(cache.apply(&wire(&delta)).is_err());
    assert!(cache.latest().is_none());
    assert!(cache.apply(&wire(&initial)).is_err());

    for miss in [false, true] {
        let mut reader = Cache::default();
        reader.apply(&wire(&initial)).unwrap();
        if !miss {
            let step = Packet::between(Some(&first), &second).unwrap();
            reader.apply(&wire(&step)).unwrap();
        }
        assert_eq!(reader.apply(&wire(&delta)).is_err(), miss);
        assert_eq!(reader.latest().is_none(), miss);
        let mut restored = world(4, &observation(12));
        restored.cursor.epoch += 1;
        restored.cursor.owner = Owner::Manual;
        let refresh = Packet::between(Some(&third), &restored).unwrap();
        assert_eq!(refresh.kind, Kind::Snapshot);
        reader.apply(&wire(&refresh)).unwrap();
        assert_eq!(reader.latest(), Some(&restored));
        let mut paused = restored.cursor.clone();
        paused.sequence += 1;
        paused.owner = Owner::Paused;
        paused.epoch += 1;
        reader
            .apply(&wire(&Packet::new(paused.clone(), Kind::Reset)))
            .unwrap();
        assert!(reader.latest().is_none());
        paused.sequence += 1;
        reader
            .apply(&wire(&Packet::new(paused, Kind::Closed)))
            .unwrap();
        assert!(reader.latest().is_none());
        assert!(reader.apply(&wire(&refresh)).is_err());
    }
}

#[test]
fn stale_partial_and_foreign_packets_clear_the_display_without_authority() {
    let first = world(1, &observation(20));
    let initial = Packet::between(None, &first).unwrap();
    let mut next = world(2, &observation(32));
    next.cursor.revision += 1;
    let delta = Packet::between(Some(&first), &next).unwrap();
    assert!(delta.sections.is_empty());
    assert_eq!(delta.kind, Kind::Delta);
    let mut bad = vec![vec![0; MAX_BYTES + 1], b"{}".to_vec(), wire(&initial)];
    for (key, value) in [
        ("stream_id", json!("other")),
        ("game_id", json!(Game::Crystal.id())),
        ("revision", json!(0)),
        ("frame", json!(0)),
        ("owner", json!("Manual")),
        ("sequence", json!(4)),
        ("epoch", json!(42)),
    ] {
        let mut changed = json!(delta);
        changed["cursor"][key] = value;
        bad.push(serde_json::to_vec(&changed).unwrap());
    }
    for (key, value) in [
        ("schema_version", json!(0)),
        ("authorizes_input", json!(true)),
        ("base_sequence", json!(7)),
        ("sections", json!({"password":123})),
        ("kind", json!("snapshot")),
        ("tokens", json!(1)),
    ] {
        let mut changed = json!(delta);
        changed[key] = value;
        bad.push(serde_json::to_vec(&changed).unwrap());
    }
    let duplicate = String::from_utf8(wire(&delta)).unwrap().replace(
        r#""sections":{}"#,
        r#""sections":{"position":{"x":4},"position":null}"#,
    );
    bad.push(duplicate.into_bytes());
    for bytes in bad {
        let mut reader = Cache::default();
        reader.apply(&wire(&initial)).unwrap();
        assert!(reader.apply(&bytes).is_err());
        assert!(reader.latest().is_none());
        assert!(reader.apply(&wire(&delta)).is_err());
    }
}

#[test]
fn capture_checks_the_adapter_and_the_sample_clock() {
    let obs = observation(10);
    let cursor = cursor(1, 10);
    for invalid in [
        Cursor {
            frame: 11,
            ..cursor.clone()
        },
        Cursor {
            sequence: 0,
            ..cursor.clone()
        },
        Cursor {
            game_id: Game::Crystal.id().into(),
            ..cursor.clone()
        },
        Cursor {
            owner: Owner::Paused,
            ..cursor.clone()
        },
        Cursor {
            stream_id: "../different".into(),
            ..cursor.clone()
        },
    ] {
        assert!(World::capture(invalid, &obs).is_err());
    }
    let bad = Observation {
        schema_version: 0,
        ..obs.clone()
    };
    assert!(World::capture(cursor.clone(), &bad).is_err());
    let gba = Observation {
        game_id: Game::Emerald.id().into(),
        ..obs
    };
    assert!(
        World::capture(
            Cursor {
                game_id: gba.game_id.clone(),
                ..cursor
            },
            &gba
        )
        .is_err()
    );
}
