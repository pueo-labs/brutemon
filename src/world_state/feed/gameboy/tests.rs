use super::*;
use crate::{
    control::Owner,
    game::{
        CRYSTAL_EGG,
        observe::{
            SNAPSHOT_BYTES, WRAM_BYTES, WRAM_START,
            tests::{blank, with_pikachu},
        },
    },
    observation::Policy,
    world_state::{Kind, Packet, Sections},
};
use serde_json::json;

fn cursor(game: Game, sequence: u64) -> Cursor {
    Cursor {
        stream_id: "test".into(),
        game_id: game.id().into(),
        sequence,
        epoch: 1,
        revision: 1,
        owner: Owner::Agent,
        frame: 100 + sequence,
        policy: Policy::MemoryAssisted,
    }
}

fn at(address: u16) -> usize {
    usize::from(address - WRAM_START)
}

// Use the actual Red/Blue wire layout, not already-normalized samples.
fn pair(game: Game, before: &[u8], after: &[u8]) -> Vec<u8> {
    let mut memory = [before, after].concat();
    if game.red_or_blue() {
        for sample in memory.as_chunks_mut::<SNAPSHOT_BYTES>().0 {
            sample.copy_within(at(0xcf1a)..WRAM_BYTES - 1, at(0xcf1b));
        }
    }
    memory
}

fn crystal() -> Vec<u8> {
    let mut bytes = vec![0; SNAPSHOT_BYTES];
    bytes[at(0xd432)] = 2;
    bytes[at(0xdcb5)..][..2].copy_from_slice(&[24, 5]);
    bytes[at(0xd47b)..][..6].copy_from_slice(&[0xff, 0x98, 0x80, 0x81, 0x82, 0x50]);
    bytes[at(0xdcd7)..][..4].copy_from_slice(&[2, 155, CRYSTAL_EGG, 0xff]);
    for (i, species) in [155, 251].into_iter().enumerate() {
        let record = &mut bytes[at(0xdcdf) + 48 * i..];
        record[0] = species;
        record[2] = 33;
        record[23] = 35;
        record[31] = 5;
        record[35] = 20;
        record[37] = 20;
    }
    bytes[at(0xd8bd)] = 0xff;
    bytes[at(0xd8d8)] = 0xff;
    bytes
}

fn view(game: Game, before: &[u8], after: &[u8]) -> Sections {
    display(game, cursor(game, 1), &pair(game, before, after), &[])
        .unwrap()
        .sections
}

#[test]
fn paired_display_preserves_the_map_badges_and_roster_without_relaxing_decisions() {
    for game in [Game::Red, Game::Blue, Game::Yellow, Game::Crystal] {
        let (before, x, money, hp, pp) = if game == Game::Crystal {
            (crystal(), 0xdcb8, 0xd850, 0xdd02, 0xdcf6)
        } else {
            (with_pikachu(blank()), 0xd361, 0xd348, 0xd16c, 0xd187)
        };
        let mut after = before.clone();
        after[at(x)] += 1;
        after[at(money)] += 1;
        after[at(hp)] -= 1;
        after[at(pp)] -= 1;
        let memory = pair(game, &before, &after);
        let obs = WorkerDriver::decode_samples(game, 102, &memory, None).unwrap();
        assert!(obs.location.is_none() && obs.player.is_none() && obs.party.is_none());
        let strict = World::capture(cursor(game, 2), &obs).unwrap();
        assert!(strict.sections["map"].is_null());
        assert!(strict.sections["roster"].is_null());
        let start = display(game, cursor(game, 1), &pair(game, &before, &before), &[]).unwrap();
        let moving = display(game, cursor(game, 2), &memory, &[]).unwrap();
        let delta = Packet::between(Some(&start), &moving).unwrap();
        assert_eq!(delta.kind, Kind::Delta);
        assert!(!delta.authorizes_input);
        for key in ["map", "roster", "player"] {
            assert!(!moving.sections[key].is_null(), "{game:?} {key}");
            assert!(!delta.sections.contains_key(key), "{game:?} {key}");
        }
        for key in ["position", "party_status", "navigation"] {
            assert!(moving.sections[key].is_null(), "{game:?} {key}");
        }
        assert_eq!(delta.sections["inventory"]["balls"], json!([]));
        assert!(delta.sections["inventory"]["money"].is_null());
        assert!(delta.sections["party_status"].is_null());
        let settled = view(game, &after, &after);
        assert_eq!(settled["party_status"][0]["hp"], after[at(hp)]);
        assert_eq!(settled["party_status"][0]["pp"][0], after[at(pp)]);
        if game == Game::Crystal {
            assert_eq!(moving.sections["roster"][1], json!({"egg":true}));
            let text = serde_json::to_string(&moving).unwrap();
            for private in ["65432", "ABC", "trainer_id", "nickname", "Celebi"] {
                assert!(!text.contains(private));
            }
        }
    }
}

#[test]
fn a_changed_map_or_member_and_a_torn_party_are_never_filled_from_one_side() {
    let before = crystal();
    for (field, new) in [(0xdcb5, 23), (0xdcb6, 6)] {
        let mut after = before.clone();
        after[at(field)] = new;
        assert!(view(Game::Crystal, &before, &after)["map"].is_null());
    }
    // Held item, move, level, hatching, terminator, invalid HP.
    for (field, new) in [
        (0xdce0, 3),
        (0xdce1, 5),
        (0xdcfe, 6),
        (0xdcd9, 251),
        (0xdcda, 0),
        (0xdd02, 21),
    ] {
        let mut after = before.clone();
        after[at(field)] = new;
        for (a, b) in [(&before, &after), (&after, &before)] {
            let data = view(Game::Crystal, a, b);
            assert!(data["roster"].is_null(), "{field:x}");
            assert!(data["party_status"].is_null(), "{field:x}");
        }
    }
    let mut unknown = before.clone();
    unknown[at(0xdcb5)] = 0;
    let mut step = unknown.clone();
    step[at(0xdcb8)] += 1;
    assert!(view(Game::Crystal, &unknown, &step)["map"].is_null());
    let mut bad = with_pikachu(blank());
    let good = bad.clone();
    bad[at(0xd16a) + 37] += 1; // Gen 1 stat does not match the formula.
    assert!(view(Game::Red, &good, &bad)["roster"].is_null());
}

#[test]
fn badges_and_money_are_independent_but_a_bad_trainer_never_supplies_them() {
    for (game, before, address, region, money) in [
        (Game::Yellow, blank(), 0xd355, "kanto", 3000),
        (Game::Crystal, crystal(), 0xd857, "johto", 0),
    ] {
        let mut after = before.clone();
        after[at(address)] = 1;
        let data = view(game, &before, &after);
        assert!(data["player"]["badges"][region].is_null());
        assert_eq!(data["inventory"]["money"], money);
    }
    for (field, value) in [(0xd358, 7), (0xd157, 0x80), (0xd346, 0xfa)] {
        let mut after = blank();
        after[at(field)] = value;
        let data = view(Game::Blue, &blank(), &after);
        assert!(data["player"].is_null() && data["inventory"]["money"].is_null());
    }
}

#[test]
fn no_secondary_reads_on_a_transition_title_or_partial_reply() {
    let live = crystal();
    let mut outside = live.clone();
    outside[at(0xd432)] = 0;
    let mut moving = outside.clone();
    moving[at(0xdcb8)] = 1;
    moving[at(0xdd02)] -= 1;
    for before in [live, outside] {
        let data = view(Game::Crystal, &before, &moving);
        for key in [
            "map",
            "roster",
            "player",
            "inventory",
            "position",
            "party_status",
        ] {
            assert!(data[key].is_null(), "{key}");
        }
    }
    assert!(display(Game::Crystal, cursor(Game::Crystal, 1), &moving, &[]).is_err());
}
