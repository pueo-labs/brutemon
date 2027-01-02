//! Synthetic, checksummed saves. These test ranking and redaction, not gameplay.
use super::*;
use game::{
    collection::tests::crystal_save,
    gen3::tests::{record, write_slot},
    make_valid_yellow_save,
};

fn kanto(save: &mut [u8], game: Game) -> Plan {
    save[0x3523] = !save[0x2598..0x3523]
        .iter()
        .fold(0u8, |sum, b| sum.wrapping_add(*b));
    plan(game, save).unwrap()
}

fn crystal(save: &mut [u8]) -> Plan {
    let checksum = save[0x2009..0x2b83]
        .iter()
        .fold(0u16, |sum, b| sum.wrapping_add(u16::from(*b)));
    save[0x2d0d..0x2d0f].copy_from_slice(&checksum.to_le_bytes());
    plan(Game::Crystal, save).unwrap()
}

#[test]
fn no_plan_for_unwritten_truncated_or_corrupt_sram() {
    for game in Game::ALL {
        assert!(plan(game, &[]).is_err());
        assert!(plan(game, &game.blank_save()).is_err());
    }
    let mut save = make_valid_yellow_save();
    save[0x2602] = 255;
    assert!(plan(Game::Red, &save).is_err());
}

#[test]
fn kanto_checks_recovery_before_badges_and_never_infers_victory() {
    for game in [Game::Red, Game::Blue, Game::Yellow] {
        let mut save = make_valid_yellow_save();
        save[0x2602] = 1;
        save[0x25c9..0x25cd].copy_from_slice(&[1, 0x14, 4, 255]);
        save[0x2f34 + 8] = 33;
        let p = kanto(&mut save, game);
        assert_eq!(p.context.map, Some("PALLET_TOWN"));
        assert_eq!(p.context.potions, Some(4));
        assert_eq!(p.steps[0].id, "recover_pp");
        assert_eq!(p.steps[1].rank, 2);
        assert!(!p.steps[1].summary.contains("Boulder"));
        assert!(p.steps[1].summary.contains("Cascade"));
        save[0x2f34 + 29] = 0x41;
        save[0x2602] = 255;
        let p = kanto(&mut save, game);
        assert_eq!(p.team[0].moves.as_ref().unwrap()[0].pp, 1);
        assert_eq!(p.steps[0].id, "verify_league");
        assert_eq!(p.context.hall_of_fame, None);
        assert!(!p.authorizes_input && !p.optimality_proven);
        save[0x2f34 + 2] = 0;
        assert_eq!(kanto(&mut save, game).steps[0].id, "recover_hp");
    }
}

#[test]
fn malformed_optional_fields_stay_unknown() {
    let mut save = make_valid_yellow_save();
    save[0x25c9..0x25cf].copy_from_slice(&[2, 20, 4, 20, 1, 255]);
    save[0x2f34 + 8] = 33;
    save[0x2f34 + 29] = 63;
    let p = kanto(&mut save, Game::Yellow);
    assert_eq!(p.context.potions, None);
    assert!(p.team[0].moves.is_none());
    assert_eq!(p.steps[0].id, "check_badges");
}

#[test]
fn crystal_prioritizes_local_unlocked_milestones_and_skips_eggs() {
    let mut save = crystal_save(&[(155, [0; 2]), (175, [0; 2])], &[]);
    save[0x2867] = game::CRYSTAL_EGG;
    save[0x286d + 2] = 33;
    save[0x286d + 23] = 5;
    save[0x2420..0x2424].copy_from_slice(&[1, 0x12, 3, 255]);
    let p = crystal(&mut save);
    assert_eq!(p.context.potions, Some(3));
    assert_eq!(p.team.len(), 1);
    assert_eq!(p.context.milestone, Some("mystery_egg"));
    let json = serde_json::to_string(&p).unwrap();
    for private in ["GOLD", "Togepi", "175", "trainer", "dvs", "sha256", "shiny"] {
        assert!(!json.contains(private));
    }
    // Event flags 16, 31, 43 and 92. Dance Theater is local to C5,
    // but C3 must be checked first, until event 42 is set.
    save[0x2602] = 1;
    save[0x2603] = 0x80;
    save[0x2605] = 8;
    save[0x260b] = 16;
    save[0x23e5] = 7;
    save[0x2843..0x2845].copy_from_slice(&[4, 5]);
    assert_eq!(crystal(&mut save).context.milestone, Some("C3"));
    save[0x2605] |= 4;
    let p = crystal(&mut save);
    assert_eq!(p.context.milestone, Some("C5"));
    assert!(p.steps[0].reason.contains("DANCE_THEATER"));
    save[0x2608] = 16;
    let conflict = crystal(&mut save);
    assert_eq!(conflict.state, "needs_evidence");
    assert!(conflict.steps.is_empty());
    save[0x23e5] = 255;
    let p = crystal(&mut save);
    assert_eq!(p.state, "finish_recorded");
    assert!(p.steps.is_empty());
}

#[test]
fn gba_preserves_wide_species_and_refuses_fallback_slot() {
    for (game, species) in [(Game::LeafGreen, 1), (Game::Emerald, 277)] {
        let mut save = game.blank_save();
        let party = [record(species, 1, 0xdead_beef, 0)];
        write_slot(game, &mut save, 0, &party);
        let p = plan(game, &save).unwrap();
        assert_eq!(p.team[0].species_index, species);
        assert_eq!(p.team[0].hp, 19);
        assert_eq!(p.steps[0].id, "verify_progress");
        assert!(p.missing.contains(&"badges"));
        assert!(p.context.map.is_none());
        write_slot(game, &mut save, 1, &party);
        save[14 * 4096] ^= 1;
        assert!(game.inspect_save(&save).is_ok());
        assert!(plan(game, &save).is_err());
    }
}

#[test]
fn crystal_league_checks_field_moves_before_the_road() {
    let mut save = crystal_save(&[(158, [0; 2])], &[]);
    save[0x23e5] = 255;
    for flag in facts::CRYSTAL_FLAGS {
        if flag.name != "entered_hall_of_fame" {
            save[crystal_offset(flag.address)] |= 1 << flag.bit;
        }
    }
    save[0x286d + 2] = care::MOVE_SURF;
    save[0x286d + 23] = 5;
    let p = crystal(&mut save);
    assert_eq!(p.context.milestone, Some("C23"));
    assert_eq!(p.steps[0].id, "check_waterfall");
    assert_eq!(p.steps[1].id, "C23");
    save[0x286d + 3] = care::MOVE_WATERFALL;
    save[0x286d + 24] = 1;
    assert_eq!(crystal(&mut save).steps[0].id, "C23");
}

#[test]
fn gba_progress_reads_the_latest_rotated_sections_and_masks_egg_moves() {
    use gen3::tests::write_progress;
    for game in [Game::LeafGreen, Game::Emerald] {
        let mut save = game.blank_save();
        let leaf = game == Game::LeafGreen;
        // The high bit of Emerald's second badge byte is unrelated.
        write_progress(game, &mut save, 1, [0, 0], 1);
        write_progress(
            game,
            &mut save,
            2,
            if leaf { [0x85, 0] } else { [0x80, 0xc2] },
            4,
        );
        let p = plan(game, &save).unwrap();
        let pos = p.context.saved_position.unwrap();
        assert_eq!((pos.group, pos.map_id, pos.x, pos.y), (4, 3, 4, 9));
        assert_eq!(p.context.kanto_badge_mask, leaf.then_some(0x85));
        assert_eq!(p.context.hoenn_badge_mask, (!leaf).then_some(0x85));
        assert_eq!(p.context.hall_of_fame, Some(false));
        assert_eq!(p.state, "badge_checklist");
        assert_eq!(p.team.len(), 1);
        assert_eq!(p.team[0].species_index, 277);
        let moves = p.team[0].moves.as_ref().unwrap();
        assert_eq!(
            (moves[0].id, moves[0].name, moves[0].pp),
            (280, Some("BRICK_BREAK"), 12)
        );
        assert_eq!((moves[1].id, moves[1].name, moves[1].pp), (354, None, 3));
        let json = serde_json::to_string(&p.team).unwrap();
        for private in [
            "personality",
            "trainer",
            "nature",
            "ivs",
            "held_item",
            "shiny",
        ] {
            assert!(!json.contains(private));
        }
    }
}

#[test]
fn gba_last_badge_is_not_a_finish_and_contradictions_do_not_authorize_a_route() {
    use gen3::tests::write_progress;
    for (game, all, cleared, conflict) in [
        (Game::LeafGreen, [255, 0], [255, 16], [254, 16]),
        (Game::Emerald, [128, 127], [144, 127], [16, 127]),
    ] {
        let mut save = game.blank_save();
        write_progress(game, &mut save, 0, all, 4);
        let p = plan(game, &save).unwrap();
        assert_eq!(p.steps[0].id, "check_league_access");
        assert_eq!(p.context.hall_of_fame, Some(false));
        write_progress(game, &mut save, 1, cleared, 4);
        let p = plan(game, &save).unwrap();
        assert_eq!(p.state, "finish_recorded");
        assert!(p.steps.is_empty() && !p.optimality_proven && !p.authorizes_input);
        write_progress(game, &mut save, 2, conflict, 4);
        let p = plan(game, &save).unwrap();
        assert!(p.missing.contains(&"consistent_progress") && p.steps.is_empty());
        assert_eq!(p.context.hall_of_fame, None);
        write_progress(game, &mut save, 3, cleared, 255);
        let p = plan(game, &save).unwrap();
        assert!(p.context.saved_position.is_none() && p.missing.contains(&"badges"));
        assert_eq!(p.state, "needs_evidence");
    }
}

#[test]
fn gba_invalid_moves_or_mixed_counters_do_not_look_like_valid_progress() {
    for (ids, pp) in [
        ([355, 0, 0, 0], [1, 0, 0, 0]),
        ([165, 0, 0, 0], [1, 0, 0, 0]),
        ([33, 0, 0, 0], [57, 0, 0, 0]),
        ([33, 33, 0, 0], [1, 1, 0, 0]),
        ([33, 0, 10, 0], [1, 0, 1, 0]),
        ([33, 0, 0, 0], [1, 1, 0, 0]),
    ] {
        assert!(gba_moves(ids, pp, 0).is_none());
    }
    let game = Game::LeafGreen;
    let mut save = game.blank_save();
    gen3::tests::write_progress(game, &mut save, 0, [1, 0], 4);
    save[0xffc] = 2;
    assert!(game.inspect_save(&save).is_ok());
    assert!(plan(game, &save).is_err());
}

#[test]
fn conflicting_starter_marker_never_gives_advice() {
    for (game, marker, valid) in [
        (Game::Yellow, 0xb0, Game::Red),
        (Game::Red, 0x54, Game::Yellow),
        (Game::Blue, 0x54, Game::Yellow),
    ] {
        let mut save = make_valid_yellow_save();
        save[0x29c3] = marker;
        kanto(&mut save, valid);
        assert!(game.inspect_save(&save).is_ok());
        assert!(plan(game, &save).is_err());
    }
}

#[test]
fn fallback_move_cannot_be_assessed_as_a_learned_move() {
    for game in [Game::Yellow, Game::Red, Game::Blue, Game::Crystal] {
        let mut save = vec![0; game.save_bytes()];
        let at = if game.gen1() { 0x2f34 + 8 } else { 0x286d + 2 };
        save[at] = 33;
        assert!(moves(game, &save, 0).is_some());
        save[at] = 165;
        assert!(moves(game, &save, 0).is_none());
    }
}

#[test]
fn reject_mixed_or_wrong_counters_even_in_an_older_slot() {
    for game in [Game::LeafGreen, Game::Emerald] {
        let mut save = game.blank_save();
        for counter in [0, 1] {
            gen3::tests::write_progress(game, &mut save, counter, [1, 0], 4);
        }
        assert!(plan(game, &save).is_ok());
        save[0xffc] = 2;
        assert!(game.inspect_save(&save).is_ok());
        assert!(plan(game, &save).is_err());
        save[0xffc] = 0;
        for sector in 14..28 {
            save[sector * 0x1000 + 0xffc] = 0;
        }
        assert!(game.inspect_save(&save).is_ok());
        assert!(plan(game, &save).is_err());
    }
}

#[test]
fn gba_omits_both_directions_of_an_egg_flag_mismatch() {
    for game in [Game::LeafGreen, Game::Emerald] {
        let mut header_only = record(7, 17, 3, 0);
        header_only[0x13] |= 4;
        let packed_only = record(1, 4, 5, 1 << 30);
        let party = [header_only, packed_only, record(25, 2, 3, 0)];
        let mut save = game.blank_save();
        write_slot(game, &mut save, 0, &party);
        let team = plan(game, &save).unwrap().team;
        assert_eq!(team.len(), 1);
        assert_eq!((team[0].species_index, team[0].slot), (25, 3));
    }
}

#[test]
fn sketch_cannot_have_pp_ups_even_when_depleted() {
    let mut save = vec![0; Game::Crystal.save_bytes()];
    save[0x286d + 2] = 166;
    for packed in [0, 1, 2, 0x40, 0x41, 0x80, 0xc1] {
        save[0x286d + 23] = packed;
        assert_eq!(moves(Game::Crystal, &save, 0).is_some(), packed <= 1);
    }
}

#[test]
fn rotated_gba_party_uses_the_second_moves_bonus() {
    use game::gen3::tests::record_with_moves;
    for game in [Game::LeafGreen, Game::Emerald] {
        let mut save = game.blank_save();
        // Personality 23 places Growth last. Only a PP Up on move two
        // allows six PP for the second move in this party record.
        for (bonus, valid) in [(0, false), (1, false), (4, true)] {
            let party = [record_with_moves(
                277,
                23,
                0x1234_4567,
                0,
                [280, 354, 0, 0],
                [12, 6, 0, 0],
                bonus,
            )];
            write_slot(game, &mut save, 9, &party);
            let team = plan(game, &save).unwrap().team;
            assert_eq!(team[0].moves.is_some(), valid);
            if let Some(moves) = &team[0].moves {
                assert_eq!((moves[1].id, moves[1].pp), (354, 6));
            }
        }
    }
}

#[test]
fn validate_each_learned_move_with_its_own_bonus() {
    let mut save = make_valid_yellow_save();
    save[0x2f34 + 8] = 45;
    save[0x2f34 + 29] = 64 + 47;
    assert!(moves(Game::Yellow, &save, 0).is_some());
    save[0x2f34 + 29] += 1;
    assert!(moves(Game::Yellow, &save, 0).is_none());
    let ids = [33, 354, 0, 0];
    assert!(gba_moves(ids, [35, 5, 0, 0], 0).is_some());
    assert!(gba_moves(ids, [36, 5, 0, 0], 0).is_none());
    assert!(gba_moves(ids, [35, 6, 0, 0], 1).is_none());
    assert!(gba_moves(ids, [35, 6, 0, 0], 4).is_some());
    assert!(gba_moves(ids, [35, 9, 0, 0], 12).is_none());
    assert!(gba_moves(ids, [35, 64, 0, 0], 12).is_none());
    assert!(gba_moves(ids, [35, 5, 0, 0], 16).is_none());
    assert!(gba_moves([166, 0, 0, 0], [1, 0, 0, 0], 1).is_none());

    use game::gen3_battle::{GEN3_CORE_MOVES, base_pp};
    for data in GEN3_CORE_MOVES {
        assert_eq!(base_pp(data.id), Some(data.pp));
    }
    assert!(base_pp(0).is_none() && base_pp(355).is_none());
    for n in 1..=354 {
        let base = base_pp(n).unwrap();
        assert!(base == 1 || (base <= 40 && base.is_multiple_of(5)));
    }
}
