//! A single reversible Indigo party change through the Crystal menus.
use crate::{
    Result,
    game::methods::species_name,
    hunt::TeamProof,
    observation::{Observation, Scene},
    protocol::Segment,
    routine::Driver,
};

const A: u16 = 1;
const B: u16 = 2;
const START: u16 = 8;
const UP: u16 = 64;
const DOWN: u16 = 128;

fn ready(o: &Observation) -> Result<()> {
    crate::league_readiness::assess(o)?;
    TeamProof::read(o)?;
    if !crate::rod::fully_healed(o)
        || !o.pockets.as_ref().is_some_and(|p| {
            p.items.is_some() && p.key_items.is_some() && p.balls.is_some() && p.tm_hms.is_some()
        })
    {
        return Err("Heal the team and verify all pockets before rotating".into());
    }
    Ok(())
}

fn unchanged(expected: &Observation, o: &Observation) -> Result<()> {
    if o.game_id != expected.game_id
        || o.schema_version != expected.schema_version
        || o.battle.is_some()
        || o.travel != expected.travel
        || o.unknown.keys().any(|k| {
            matches!(
                k.split('.').next(),
                Some(
                    "scene"
                        | "party"
                        | "player"
                        | "battle"
                        | "location"
                        | "pockets"
                        | "menu"
                        | "screen_text"
                        | "story_facts"
                        | "travel"
                        | "johto_badges"
                        | "indigo_fly_unlocked"
                )
            )
        })
        || o.player != expected.player
        || o.location != expected.location
        || o.pockets != expected.pockets
        || o.story_facts != expected.story_facts
        || o.party != expected.party
    {
        return Err("Rotation lost the expected team, trainer, location or supplies".into());
    }
    Ok(())
}

pub fn verify(expected: &Observation, reopened: &Observation) -> Result<()> {
    ready(reopened)?;
    unchanged(expected, reopened)
}

fn step(
    d: &mut impl Driver,
    prior: &Observation,
    key: u16,
    expected: &Observation,
) -> Result<Observation> {
    // Allow the party redraw animation to finish with no button held.
    let o = d.run(&[
        Segment {
            keys: key,
            frames: 4,
        },
        Segment {
            keys: 0,
            frames: 146,
        },
    ])?;
    if o.frame <= prior.frame {
        return Err("Stale rotation observation".into());
    }
    unchanged(expected, &o)?;
    Ok(o)
}

fn cursor(o: &Observation) -> Result<(usize, &[String])> {
    let rows = o.screen_text.as_deref().ok_or("Missing menu rows")?;
    let menu = o.menu.as_ref().ok_or("Missing rotation cursor")?;
    let mut marked = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.contains('\u{25b6}'));
    let (i, line) = marked.next().ok_or("Missing cursor row")?;
    if o.scene != Scene::Scripted
        || marked.next().is_some()
        || line.trim() != menu.cursor_line
        || line.matches('\u{25b6}').count() != 1
    {
        return Err("Ambiguous rotation menu".into());
    }
    Ok((i, rows))
}

fn seek(
    d: &mut impl Driver,
    mut o: Observation,
    expected: &Observation,
    label: &str,
) -> Result<Observation> {
    let mut last = usize::MAX;
    for _ in 0..9 {
        let (i, rows) = cursor(&o)?;
        let mut matches = rows.iter().enumerate().filter(|(_, r)| {
            r.split('\u{25b6}').next_back().unwrap_or("").trim() == label
                || (label == "SWITCH" && r.split_whitespace().next_back() == Some(label))
        });
        let (target, _) = matches
            .next()
            .ok_or_else(|| format!("Missing {label} option"))?;
        if matches.next().is_some() || i.abs_diff(target) >= last {
            return Err("Ambiguous or stalled option".into());
        }
        if i == target
            && rows[i]
                .split_once('\u{25b6}')
                .is_some_and(|(_, s)| s.trim() == label)
        {
            return Ok(o);
        }
        if i == target {
            return Err("Unexpected selected option".into());
        }
        last = i.abs_diff(target);
        o = step(d, &o, if i < target { DOWN } else { UP }, expected)?;
    }
    Err("Option search budget exhausted".into())
}

fn check_slot(o: &Observation, slot: u8, prompt: &str) -> Result<()> {
    let (i, rows) = cursor(o)?;
    if !(1..=6).contains(&slot) {
        return Err("Invalid party cursor".into());
    }
    let mon = o
        .party
        .as_ref()
        .and_then(|p| p.get(usize::from(slot) - 1))
        .ok_or("Missing party slot")?;
    if i != usize::from(slot) * 2 - 1
        || !rows.get(16).is_some_and(|r| r.trim() == prompt)
        || !crate::league_care::selected(o, mon, slot)
    {
        return Err("Party selection did not match slot, name, HP and prompt".into());
    }
    Ok(())
}

pub fn rotate(
    d: &mut impl Driver,
    start: &Observation,
    slot: u8,
    species: &str,
) -> Result<Observation> {
    ready(start)?;
    unchanged(start, start)?;
    let mut swapped = start.clone();
    let party = swapped.party.as_mut().ok_or("Missing team")?;
    if !(2..=6).contains(&slot) || usize::from(slot) > party.len() {
        return Err("Choose an occupied reserve slot from 2 through 6".into());
    }
    let index = usize::from(slot) - 1;
    if party[0].egg
        || party[index].egg
        || !species_name(party[index].species_index).eq_ignore_ascii_case(species)
        || party[0] == party[index]
    {
        return Err("Reserve species mismatch or indistinguishable swap".into());
    }
    party.swap(0, index);
    let menu = step(d, start, START, start)?;
    let selected = seek(d, menu, start, "POK MON")?;
    let mut lead = step(d, &selected, A, start)?;
    // Crystal remembers the last party selection across menu exits and restores.
    let initial = lead
        .menu
        .as_ref()
        .ok_or("Missing initial party cursor")?
        .current_item;
    check_slot(&lead, initial, "Choose a POK MON.")?;
    for n in (1..initial).rev() {
        lead = step(d, &lead, UP, start)?;
        check_slot(&lead, n, "Choose a POK MON.")?;
    }
    let actions = step(d, &lead, A, start)?;
    let switch = seek(d, actions, start, "SWITCH")?;
    let mut o = step(d, &switch, A, start)?;
    for n in 1..=slot {
        check_slot(&o, n, "Move to where?")?;
        if n < slot {
            o = step(d, &o, DOWN, start)?
        }
    }
    let done = step(d, &o, A, &swapped)?;
    check_slot(&done, slot, "Choose a POK MON.")?;
    let menu = step(d, &done, B, &swapped)?;
    let (i, rows) = cursor(&menu)?;
    if !rows[i].trim().ends_with("\u{25b6}POK MON") {
        return Err("Unexpected party exit".into());
    }
    let end = step(d, &menu, B, &swapped)?;
    verify(&swapped, &end)?;
    Ok(end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        observation::Menu,
        testkit::{Script, mon, overworld},
    };

    fn party() -> Observation {
        let mut p = mon(60, [0; 2], 20);
        p.nickname = Some("Skipper".into());
        let mut o = overworld(vec![mon(154, [1; 2], 20), p], 0);
        o.scene = Scene::Scripted;
        let mut rows = vec![String::new(); 18];
        rows[3] = "\u{25b6}  Skipper   20/ 20".into();
        rows[16] = " Move to where?".into();
        o.menu = Some(Menu {
            cursor_line: rows[3].clone(),
            current_item: 2,
            max_item: 0,
        });
        o.screen_text = Some(rows);
        o
    }

    #[test]
    fn requires_consistent_visible_party_and_unique_cursor() {
        let o = party();
        let check = |v: &Observation| check_slot(v, 2, "Move to where?");
        check(&o).unwrap();
        assert!(check_slot(&o, 0, "Move to where?").is_err());
        assert!(check_slot(&o, 2, "Choose a POK MON.").is_err());
        let mut bad = o.clone();
        bad.party.as_mut().unwrap()[1].hp -= 1;
        assert!(check(&bad).is_err());
        let mut bad = o.clone();
        bad.party.as_mut().unwrap()[1].nickname = Some("Skip".into());
        assert!(check(&bad).is_err());
        let mut bad = o.clone();
        bad.screen_text.as_mut().unwrap()[1] = "\u{25b6}  Other".into();
        assert!(check(&bad).is_err());
        let mut bad = o.clone();
        bad.menu.as_mut().unwrap().current_item = 1;
        assert!(check(&bad).is_err());
    }

    #[test]
    fn stops_before_confirming_stalled_or_ambiguous_menu() {
        let mut o = party();
        let misleading = "\u{25b6}OTHER SWITCH".to_owned();
        o.menu.as_mut().unwrap().cursor_line = misleading.clone();
        o.screen_text.as_mut().unwrap()[3] = misleading;
        let mut d = Script::new([], o.clone());
        assert!(seek(&mut d, o.clone(), &o, "SWITCH").is_err());
        assert!(d.presses.is_empty());
        let mut o = party();
        o.screen_text.as_mut().unwrap()[7] = " SWITCH".into();
        let mut next = o.clone();
        next.frame += 1;
        let mut d = Script::new([], next);
        assert!(seek(&mut d, o.clone(), &o, "SWITCH").is_err());
        assert_eq!(d.presses, [DOWN as u8]);
        o.screen_text.as_mut().unwrap()[9] = " SWITCH".into();
        let mut d = Script::new([], o.clone());
        assert!(seek(&mut d, o.clone(), &o, "SWITCH").is_err());
        assert!(d.presses.is_empty());
    }

    #[test]
    fn stale_frames_and_collateral_changes_stop_rotation() {
        let o = party();
        unchanged(&o, &o).unwrap();
        let mut d = Script::new([], o.clone());
        assert!(step(&mut d, &o, DOWN, &o).is_err());
        let mut bad = o.clone();
        bad.unknown.insert("scene".into(), "unread".into());
        assert!(unchanged(&o, &bad).is_err());
        let mut bad = o.clone();
        bad.party.as_mut().unwrap()[0].moves.pp[0] -= 1;
        assert!(unchanged(&o, &bad).is_err());
        let mut bad = o.clone();
        bad.unknown.insert("pockets.tm_hms".into(), "unread".into());
        assert!(unchanged(&o, &bad).is_err());
        let mut bad = o.clone();
        bad.location.as_mut().unwrap().x += 1;
        assert!(unchanged(&o, &bad).is_err());
    }
}
