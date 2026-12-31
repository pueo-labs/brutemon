//! One voluntary switch on the opening turn of a Victory Road encounter.
//! The caller decides whether the reserve can safely take the hit.
use crate::{
    Result,
    game::{Game, gen2_shiny},
    hunt::TeamProof,
    observation::{Battle, BattleKind, EncounterKind, Observation, Pokemon, SCHEMA_VERSION, Scene},
    protocol::Segment,
    routine::{A, B, DOWN, Driver, RIGHT},
};

const MARK: char = '\u{25b6}';

fn party(o: &Observation) -> Result<&[Pokemon]> {
    if o.schema_version != SCHEMA_VERSION
        || o.game_id != Game::Crystal.id()
        || crate::walk::map_key(o) != Some((Some(3), 91))
        || o.unknown.keys().any(|key| {
            matches!(
                key.split(['.', '[']).next(),
                Some("party" | "player" | "location" | "menu" | "screen_text")
            )
        })
    {
        return Err("Missing Crystal Victory Road observations".into());
    }
    TeamProof::read(o)?;
    o.party
        .as_deref()
        .ok_or_else(|| "Unreadable training party".into())
}

fn same(a: &Pokemon, b: &Pokemon) -> bool {
    a.species_index == b.species_index
        && a.level == b.level
        && a.dvs == b.dvs
        && a.max_hp == b.max_hp
}

fn member(team: &[Pokemon], slot: u8) -> Result<&Pokemon> {
    let mon = slot
        .checked_sub(1)
        .and_then(|s| team.get(usize::from(s)))
        .ok_or("Missing training slot")?;
    if mon.egg
        || mon.hp == 0
        || mon.hp > mon.max_hp
        || team.iter().filter(|m| !m.egg && same(m, mon)).count() != 1
    {
        return Err("Unusable or ambiguous training member".into());
    }
    Ok(mon)
}

/// Both participants must be identifiable from the active battle record.
/// Check before leaving Indigo and again after the two have traded places.
pub(crate) fn pair(team: &[Pokemon], slot: u8) -> Result<(&Pokemon, &Pokemon)> {
    if !(2..=6).contains(&slot) {
        return Err("Expected a distinct training reserve".into());
    }
    Ok((member(team, 1)?, member(team, slot)?))
}

fn active(player: &Pokemon, expected: &Pokemon) -> bool {
    !player.egg
        && same(player, expected)
        && player.hp == expected.hp
        && player.status == expected.status
        && player.moves == expected.moves
        && player.held_item == expected.held_item
}

fn wild(o: &Observation) -> Result<&Battle> {
    encounter(o, false)
}

fn encounter(o: &Observation, greeting: bool) -> Result<&Battle> {
    let battle = o.battle.as_ref().ok_or("Missing training battle")?;
    let foe = &battle.opponent;
    // The first wild greeting precedes the player battle record. Only the
    // verified text advance may use the party lead during that interval.
    for (key, reason) in &o.unknown {
        if greeting
            && o.menu.is_none()
            && key == "battle.modifiers"
            && battle.modifiers.is_none()
            && reason == crate::game::observe_crystal::BEFORE_SEND_OUT
            && o.party.as_ref().and_then(|p| p.first()) == Some(&battle.player)
        {
            continue;
        }
        if matches!(
            key.split(['.', '[']).next(),
            Some("battle" | "encounter_kind" | "scene")
        ) {
            return Err(format!("Unread training encounter field {key}: {reason}").into());
        }
    }
    if o.scene != Scene::Battle
        || battle.kind != BattleKind::Wild
        || o.encounter_kind != Some(EncounterKind::Normal)
        || !(1..=251).contains(&foe.species_index)
        || foe.species.as_deref() != Some(crate::game::methods::species_name(foe.species_index))
        || !(1..=100).contains(&foe.level)
        || foe.egg
        || foe.hp == 0
        || foe.hp != foe.max_hp
    {
        return Err("Expected a fresh wild battle on Victory Road".into());
    }
    if foe.shiny != Some(false) || gen2_shiny(&foe.dvs) {
        return Err("Preserve shiny or unreadable opponent for review".into());
    }
    Ok(battle)
}

fn step(d: &mut impl Driver, prior: &Observation, key: u8, wait: u16) -> Result<Observation> {
    let steps = [
        Segment {
            keys: u16::from(key),
            frames: 4,
        },
        Segment {
            keys: 0,
            frames: wait,
        },
    ];
    let o = d.run(if key == 0 { &steps[1..] } else { &steps })?;
    if o.frame <= prior.frame
        || party(&o)? != party(prior)?
        || o.player != prior.player
        || o.location != prior.location
    {
        return Err("Stale observation or changed training party, trainer or location".into());
    }
    Ok(o)
}

fn cursor(o: &Observation) -> Result<(&str, usize, &[String])> {
    let rows = o.screen_text.as_deref().ok_or("Unreadable training menu")?;
    let m = o.menu.as_ref().ok_or("Missing training cursor")?;
    let mut marked = rows
        .iter()
        .enumerate()
        .filter(|(_, line)| line.contains(MARK));
    let (i, line) = marked.next().ok_or("Missing training row")?;
    if line.trim() != m.cursor_line || line.matches(MARK).count() != 1 || marked.next().is_some() {
        return Err("Ambiguous training cursor".into());
    }
    Ok((&m.cursor_line, i, rows))
}

fn main_menu(o: &Observation, on_party: bool) -> Result<()> {
    let (line, _, rows) = cursor(o)?;
    let marked = if on_party {
        "FIGHT\u{25b6}PKMN"
    } else {
        "\u{25b6}FIGHTPKMN"
    };
    if line.split_whitespace().collect::<String>() != marked
        || !rows
            .iter()
            .any(|r| r.split_whitespace().eq(["PACK", "RUN"]))
    {
        return Err("Expected the opening battle command menu".into());
    }
    Ok(())
}

/// Wait through the transition. B can only advance a verified wild greeting.
pub(crate) fn menu(d: &mut impl Driver, mut o: Observation) -> Result<Observation> {
    let lead = member(party(&o)?, 1)?.clone();
    let mut opponent = None;
    // The final punctuation can be visible before the game accepts B.
    // Permit one retry after two further matching observations. Any
    // intervening text change permanently retires the retry.
    let mut first_press = None;
    let mut retry = false;
    for _ in 0..32 {
        let mut key = 0;
        if o.battle.is_some() {
            let b = encounter(&o, true)?;
            if opponent.get_or_insert_with(|| b.opponent.clone()) != &b.opponent {
                return Err("Training opponent changed during the greeting".into());
            }
            if o.menu.is_some() {
                main_menu(&o, false)?;
                if !active(&b.player, &lead) {
                    return Err("Training lead is not active".into());
                }
                return Ok(o);
            }
            let text = o
                .screen_text
                .as_deref()
                .ok_or("Unreadable encounter greeting")?
                .iter()
                .flat_map(|s| s.split_whitespace())
                .collect::<Vec<_>>()
                .join(" ");
            let expected = format!(
                "Wild {} appeared!",
                crate::game::methods::species_name(b.opponent.species_index)
            );
            let greeting = text.strip_suffix(" \u{25bc}").unwrap_or(&text);
            if greeting.eq_ignore_ascii_case(&expected) {
                match first_press {
                    None => {
                        key = B;
                        first_press = Some(o.frame);
                        retry = true;
                    }
                    Some(frame) if retry && o.frame - frame >= 80 => {
                        key = B;
                        retry = false;
                    }
                    _ => {}
                }
            } else {
                retry = false;
                if text.contains("Wild ") && text.contains("appeared!") {
                    return Err("Greeting disagrees with the wild opponent".into());
                }
            }
        } else if opponent.is_some()
            || o.menu.is_some()
            || !matches!(o.scene, Scene::Scripted | Scene::Battle | Scene::Unknown)
        {
            return Err("Lost the Victory Road encounter".into());
        }
        o = step(d, &o, key, 40)?;
    }
    Err("Training battle menu did not settle".into())
}

fn before_confirmation(
    d: &mut impl Driver,
    o: &Observation,
    key: u8,
    wait: u16,
) -> Result<Observation> {
    let next = step(d, o, key, wait)?;
    if wild(&next)? != wild(o)? {
        return Err("Battle changed during switch selection".into());
    }
    Ok(next)
}

pub(crate) fn confirmed_pair(o: &Observation, slot: u8) -> Result<(&Battle, &Pokemon)> {
    main_menu(o, false)?;
    let team = party(o)?;
    let battle = wild(o)?;
    let (lead, reserve) = pair(team, slot)?;
    if !active(&battle.player, lead) {
        return Err("Expected active lead and distinct training reserve".into());
    }
    Ok((battle, reserve))
}

/// Switch once and hand back on the first confirmed active reading.
pub(crate) fn switch(d: &mut impl Driver, mut o: Observation, slot: u8) -> Result<Observation> {
    let (battle, target) = confirmed_pair(&o, slot)?;
    let lead = battle.player.clone();
    let target = target.clone();
    let foe = battle.opponent.clone();
    o = before_confirmation(d, &o, 0, 2)?;
    main_menu(&o, false)?;
    o = before_confirmation(d, &o, RIGHT, 65)?;
    main_menu(&o, true)?;
    o = before_confirmation(d, &o, A, 185)?;
    for current in 1..=slot {
        let (_, i, rows) = cursor(&o)?;
        if i != usize::from(current) * 2 - 1
            || !rows
                .iter()
                .any(|r| r.trim().eq_ignore_ascii_case("Choose a POK MON."))
            || o.menu.as_ref().is_none_or(|m| m.current_item != current)
        {
            return Err(format!("Expected training party row {current}").into());
        }
        if current == slot {
            if !crate::league_care::selected(&o, &target, slot) {
                return Err("Training reserve name or HP mismatch".into());
            }
            break;
        }
        o = before_confirmation(d, &o, DOWN, 65)?;
    }
    o = before_confirmation(d, &o, A, 65)?;
    let (line, _, _) = cursor(&o)?;
    if line
        .split_once(MARK)
        .is_none_or(|(_, label)| label.trim() != "SWITCH")
    {
        return Err("Missing training SWITCH option".into());
    }
    for i in 0..30 {
        o = step(d, &o, if i == 0 { A } else { 0 }, 20)?;
        let b = wild(&o)?;
        if b.opponent != foe {
            return Err("Training opponent changed after switch".into());
        }
        if active(&b.player, &target) {
            return Ok(o);
        }
        if !active(&b.player, &lead) || o.menu.is_some() && i > 3 {
            return Err("Training switch failed or wrong member entered".into());
        }
    }
    Err("Training switch was not confirmed".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::Dvs,
        observation::{Menu, Player},
        testkit::{Script, battle, mon, overworld},
    };

    fn opening() -> Observation {
        let mut lead = mon(60, [0x88; 2], 20);
        lead.nickname = Some("Bubbles".into());
        lead.held_item = Some(0);
        let mut reserve = lead.clone();
        reserve.nickname = Some("Leaf".into());
        reserve.species_index = 154;
        let mut foe = mon(42, [0x77; 2], 20);
        foe.shiny = Some(false);
        foe.species = Some("Golbat".into());
        let mut o = battle(
            &overworld(vec![lead, reserve], 0),
            foe,
            &["\u{25b6}FIGHT PKMN", "PACK RUN"],
        );
        o.game_id = Game::Crystal.id().into();
        o.player = Some(Player {
            name: "Test".into(),
            trainer_id: 9,
            money: 1,
            badges: 255,
        });
        o.encounter_kind = Some(EncounterKind::Normal);
        let place = o.location.as_mut().unwrap();
        place.map_group = Some(3);
        place.map_id = 91;
        place.map = Some("VICTORY_ROAD".into());
        o
    }

    fn shown(base: &Observation, frame: u64, current_item: u8, rows: &[&str]) -> Observation {
        let mut o = base.clone();
        o.frame = frame;
        o.screen_text = Some(rows.iter().map(|line| line.to_string()).collect());
        o.menu = rows
            .iter()
            .find(|line| line.contains(MARK))
            .map(|line| Menu {
                current_item,
                max_item: 0,
                cursor_line: line.to_string(),
            });
        o
    }

    fn sequence(o: &Observation) -> Vec<Observation> {
        let mut switched = shown(o, 7, 0, &[]);
        switched.battle.as_mut().unwrap().player = o.party.as_ref().unwrap()[1].clone();
        vec![
            shown(o, 1, 1, &["\u{25b6}FIGHT PKMN", "PACK RUN"]),
            shown(o, 2, 2, &["FIGHT\u{25b6}PKMN", "PACK RUN"]),
            shown(
                o,
                3,
                1,
                &[
                    "",
                    "\u{25b6}Bubbles 20/20",
                    "",
                    "Leaf 20/20",
                    "Choose a POK MON.",
                ],
            ),
            shown(
                o,
                4,
                2,
                &[
                    "",
                    "Bubbles 20/20",
                    "",
                    "\u{25b6}Leaf 20/20",
                    "Choose a POK MON.",
                ],
            ),
            shown(o, 5, 1, &["58 \u{25b6}SWITCH"]),
            shown(o, 6, 0, &[]),
            switched,
        ]
    }

    #[test]
    fn only_a_known_nonshiny_greeting_gets_b() {
        let start = opening();
        let mut intro = shown(&start, 0, 0, &[]);
        intro.scene = Scene::Scripted;
        intro.battle = None;
        let greeting = shown(&start, 1, 0, &["Wild GOLBAT", "appeared!"]);
        let mut fight = start.clone();
        fight.frame = 2;
        let mut d = Script::new([greeting.clone()], fight.clone());
        assert_eq!(menu(&mut d, intro).unwrap().frame, 2);
        assert_eq!(d.presses, [B]);
        for case in 0..5 {
            let mut bad = greeting.clone();
            let b = bad.battle.as_mut().unwrap();
            match case {
                0 => b.opponent.shiny = Some(true),
                1 => b.opponent.shiny = None,
                2 => b.opponent.dvs = Dvs::from_packed([0xaa, 0xaa]),
                3 => b.kind = BattleKind::Trainer,
                _ => b.opponent.species_index = 75,
            }
            let mut d = Script::new([], fight.clone());
            assert!(menu(&mut d, bad).is_err());
            assert!(d.presses.is_empty());
        }
    }

    #[test]
    fn greeting_retries_once_only_while_the_same_prompt_remains_visible() {
        let mut fight = opening();
        fight.frame = 200;
        let greeting = |frame| shown(&fight, frame, 0, &["Wild GOLBAT", "appeared!"]);
        let blink = shown(&fight, 44, 0, &["Wild GOLBAT", "appeared!", "\u{25bc}"]);
        let mut d = Script::new(
            [blink.clone(), greeting(84), greeting(128), greeting(168)],
            fight.clone(),
        );
        assert!(menu(&mut d, greeting(0)).is_ok());
        assert_eq!(d.presses, [B, B]);

        let mut d = Script::new(
            [shown(&fight, 44, 0, &["Go!"]), greeting(84)],
            fight.clone(),
        );
        assert!(menu(&mut d, greeting(0)).is_ok());
        assert_eq!(d.presses, [B]);

        let mut changed = greeting(84);
        changed.battle.as_mut().unwrap().opponent.shiny = Some(true);
        for bad in [
            changed,
            greeting(44),
            shown(
                &fight,
                84,
                0,
                &["Wild GOLBAT appeared!", "Another question"],
            ),
        ] {
            let mut d = Script::new([blink.clone(), bad], fight.clone());
            assert!(menu(&mut d, greeting(0)).is_err());
            assert_eq!(d.presses, [B]);
        }
    }

    #[test]
    fn stalled_intro_is_bounded_and_unreadable_battles_get_no_input() {
        let mut o = shown(&opening(), 0, 0, &[]);
        o.battle = None;
        o.unknown.insert("battle".into(), "changed".into());
        let frames = (1..=40).map(|frame| shown(&o, frame, 0, &[]));
        let mut d = Script::new(frames, o.clone());
        assert!(menu(&mut d, o).is_err());
        assert!(d.presses.is_empty());
        assert_eq!(d.frames(), 32 * 40);
    }

    #[test]
    fn pre_send_out_evidence_expires_at_the_command_menu() {
        let mut fight = opening();
        fight.frame = 2;
        let mut intro = shown(&fight, 1, 0, &["Wild GOLBAT", "appeared!"]);
        intro.battle.as_mut().unwrap().modifiers = None;
        intro.unknown.insert(
            "battle.modifiers".into(),
            crate::game::observe_crystal::BEFORE_SEND_OUT.into(),
        );
        let mut d = Script::new([], fight.clone());
        assert_eq!(menu(&mut d, intro.clone()).unwrap().frame, 2);
        assert_eq!(d.presses, [B]);
        assert!(wild(&intro).is_err());
        fight.unknown = intro.unknown.clone();
        fight.battle.as_mut().unwrap().modifiers = None;
        assert!(encounter(&fight, true).is_err());
        intro.unknown.insert(
            "battle.modifiers".into(),
            "changed between consecutive frames".into(),
        );
        assert!(encounter(&intro, true).is_err());
    }

    #[test]
    fn contradictory_or_unreadable_greeting_never_advances() {
        let start = opening();
        for key in ["battle.opponent.dvs", "encounter_kind.normal", "scene"] {
            let mut greeting = shown(&start, 1, 0, &["Wild GOLBAT", "appeared!"]);
            greeting.unknown.insert(key.into(), "changed".into());
            let mut d = Script::new([], start.clone());
            assert!(menu(&mut d, greeting).is_err());
            assert!(d.presses.is_empty(), "{key}");
        }
        for name in [None, Some("Graveler".into())] {
            let mut greeting = shown(&start, 1, 0, &["Wild GOLBAT", "appeared!"]);
            greeting.battle.as_mut().unwrap().opponent.species = name;
            let mut d = Script::new([], start.clone());
            assert!(menu(&mut d, greeting).is_err());
            assert!(d.presses.is_empty());
        }
    }

    #[test]
    fn lost_switch_evidence_blocks_the_next_button() {
        let o = opening();
        for (step, key) in [
            (0, "battle.modifiers"),
            (1, "battle.opponent.moves"),
            (2, "party.1.hp"),
            (3, "menu.current_item"),
            (4, "battle.opponent.shiny"),
            (0, "party[1].moves"),
            (1, "battle[0].opponent"),
            (3, "screen_text[3]"),
            (4, "party[1].hp"),
        ] {
            let mut steps = sequence(&o);
            steps[step].unknown.insert(key.into(), "torn".into());
            let mut d = Script::new(steps, o.clone());
            assert!(switch(&mut d, o.clone(), 2).is_err());
            assert_eq!(d.presses, &[RIGHT, A, DOWN, A][..step], "{key}");
        }
    }

    #[test]
    fn one_switch_returns_on_the_first_matching_member() {
        let o = opening();
        let mut d = Script::new(sequence(&o), o.clone());
        assert_eq!(switch(&mut d, o.clone(), 2).unwrap().frame, 7);
        assert_eq!(d.presses, [RIGHT, A, DOWN, A, A]);
        let mut wrong = sequence(&o);
        wrong[6].battle.as_mut().unwrap().player.species_index = 75;
        let mut d = Script::new(wrong, o.clone());
        assert!(switch(&mut d, o.clone(), 2).is_err());
        assert_eq!(d.presses, [RIGHT, A, DOWN, A, A]);
        let mut stuck = sequence(&o);
        stuck[6] = shown(&o, 7, 1, &["\u{25b6}SWITCH"]);
        let mut d = Script::new(stuck, o.clone());
        assert!(switch(&mut d, o, 2).is_err());
        assert_eq!(d.presses, [RIGHT, A, DOWN, A, A]);
    }

    #[test]
    fn preflight_needs_unique_battle_identities_only_for_the_pair() {
        let team = opening().party.unwrap();
        for slot in [0, 1, 3] {
            assert!(pair(&team, slot).is_err());
        }
        assert!(pair(&[], 2).is_err());
        for index in [0, 1] {
            let mut party = team.clone();
            let mut twin = team[index].clone();
            twin.nickname = Some("Twin".into());
            party.push(twin);
            assert!(pair(&party, 2).is_err());
            party[2].dvs = Dvs::from_packed([0x77; 2]);
            party.push(party[2].clone());
            assert_eq!(pair(&party, 2).unwrap(), (&team[0], &team[1]));
            party.swap(0, 1);
            assert_eq!(pair(&party, 2).unwrap(), (&team[1], &team[0]));
        }
    }

    #[test]
    fn no_input_for_unsafe_targets_or_stale_opening() {
        for case in 0..8 {
            let mut o = opening();
            let team = o.party.as_mut().unwrap();
            let mut slot = 2;
            match case {
                0 => slot = 0,
                1 => slot = 1,
                2 => slot = 3,
                3 => team[1].egg = true,
                4 => team[1].hp = 0,
                5 => team.push(team[1].clone()),
                6 => o.battle.as_mut().unwrap().player.hp = 0,
                _ => {}
            }
            let mut d = Script::new([], o.clone());
            assert!(switch(&mut d, o, slot).is_err());
            assert_eq!(d.frames, if case == 7 { 2 } else { 0 });
            assert!(d.presses.is_empty());
        }
    }

    #[test]
    fn changed_party_opponent_or_prompt_stops_before_confirmation() {
        let o = opening();
        for case in 0..8 {
            let mut steps = sequence(&o);
            match case {
                0 => steps[4].party.as_mut().unwrap().swap(0, 1),
                1 => steps[4].battle.as_mut().unwrap().opponent.level += 1,
                2 => steps[4].frame = 4,
                3 => steps[4] = shown(&o, 5, 1, &["\u{25b6}STATS"]),
                4 => steps[3].menu.as_mut().unwrap().current_item = 1,
                5 => steps[3].screen_text.as_mut().unwrap()[4] = "Use on which PKMN?".into(),
                6 => steps[3].screen_text.as_mut().unwrap()[3] = "\u{25b6}Other 20/20".into(),
                _ => steps[3].screen_text.as_mut().unwrap()[1] = "\u{25b6}Bubbles 20/20".into(),
            }
            let mut d = Script::new(steps, o.clone());
            assert!(switch(&mut d, o.clone(), 2).is_err());
            assert_eq!(
                d.presses,
                &[RIGHT, A, DOWN, A][..if case < 4 { 4 } else { 3 }]
            );
        }
    }
}
