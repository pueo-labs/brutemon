//! Crystal C24. Stop in the Champion script before the Hall of Fame.
mod prompts;
use crate::{
    Result,
    game::Game,
    observation::{BattleKind, Facing, Observation, SCHEMA_VERSION, Scene, Travel},
    preparation::Planner,
    protocol::Segment,
    rod::at,
    routine::{A, B, BattleOutcome, BattlePlan, Driver, LEFT, Returns, UP, fight_with_plan},
    runner::LeaguePp,
    walk::{self, Goal},
};

pub(crate) const FLAGS: [&str; 5] = [
    "beat_elite_4_will",
    "beat_elite_4_koga",
    "beat_elite_4_bruno",
    "beat_elite_4_karen",
    "beat_champion_lance",
];

fn room(o: &Observation, id: u8) -> bool {
    walk::map_key(o) == Some((Some(16), id))
}
fn compatible(o: &Observation) -> bool {
    o.game_id == Game::Crystal.id() && o.schema_version == SCHEMA_VERSION
}
fn proved(o: &Observation, n: usize) -> bool {
    compatible(o)
        && o.story_facts.as_ref().is_some_and(|f| {
            f.flag("entered_hall_of_fame") == Some(false)
                && f.johto_badges == Some(255)
                && f.indigo_fly_unlocked == Some(true)
                && FLAGS
                    .iter()
                    .enumerate()
                    .all(|(i, k)| f.flag(k) == Some(i < n))
        })
}
fn free(o: &Observation, id: u8) -> bool {
    compatible(o)
        && room(o, id)
        && o.scene == Scene::Overworld
        && o.travel == Some(Travel::OnFoot)
        && o.battle.is_none()
        && !o.unknown.contains_key("battle")
        && o.menu.is_none()
}
pub(crate) fn supported_start(obs: &Observation, done: bool) -> bool {
    if done {
        proved(obs, FLAGS.len())
            && room(obs, 7)
            && obs.scene == Scene::Scripted
            && obs.travel == Some(Travel::OnFoot)
            && obs.menu.is_none()
            && obs.battle.is_none()
            && !obs.unknown.contains_key("battle")
    } else {
        proved(obs, 0) && crate::league::supported_start(obs, true)
    }
}

fn summary(o: &Observation) -> String {
    format!(
        "map {:?}, position {:?}, scene {:?}",
        walk::map_key(o),
        at(o),
        o.scene
    )
}

fn tap(d: &mut impl Driver, o: &Observation, keys: u8) -> Result<Observation> {
    let next = walk::tap(d, keys)?;
    if next.frame <= o.frame || !compatible(&next) {
        return Err("Stale or incompatible League observation".into());
    }
    Ok(next)
}

fn idle(d: &mut impl Driver) -> Result<Observation> {
    d.run(&[Segment {
        keys: 0,
        frames: 12,
    }])
}
fn reach(d: &mut impl Driver, mut o: Observation, id: u8, tile: (u8, u8)) -> Result<Observation> {
    let limit = d.frames().saturating_add(6000);
    while d.frames() < limit {
        let prev = o.frame;
        if free(&o, id) {
            if at(&o) == Some((i32::from(tile.0), i32::from(tile.1))) {
                return Ok(o);
            }
            let remaining = limit.saturating_sub(d.frames());
            o = walk::walk(
                d,
                (Some(16), id),
                Goal::Tile(tile.0, tile.1),
                &[],
                remaining,
            )?;
        } else if o.scene == Scene::Scripted || o.scene == Scene::Unknown {
            o = idle(d)?;
        } else {
            return Err(format!("Approach {id} {tile:?} interrupted: {}", summary(&o)).into());
        }
        if !compatible(&o) || o.frame <= prev || o.battle.is_some() || o.scene == Scene::Battle {
            return Err(format!("Unexpected approach state: {}", summary(&o)).into());
        }
    }
    Err(format!("Could not reach {tile:?}: {}", summary(&o)).into())
}

fn enter(d: &mut impl Driver, o: Observation, from: u8) -> Result<Observation> {
    let (approach, dir) = if from == 2 {
        ((15, 3), LEFT)
    } else {
        ((5, 3), UP)
    };
    let mut o = reach(d, o, from, approach)?;
    if !proved(&o, usize::from(from - 2)) {
        return Err("Lost progress at League exit".into());
    }
    let mut quiet = 0;
    for _ in 0..110 {
        let prior = o.frame;
        if free(&o, from + 1) {
            quiet += 1;
            if quiet >= 4 {
                return Ok(o);
            }
        } else {
            quiet = 0
        }
        if o.scene == Scene::Battle
            || o.battle.is_some()
            || o.menu.is_some()
            || (o.location.is_some() && !room(&o, from) && !room(&o, from + 1))
        {
            return Err(format!("Unexpected room transition: {}", summary(&o)).into());
        }
        o = if free(&o, from) && at(&o) == Some((i32::from(approach.0), i32::from(approach.1))) {
            walk::tap(d, dir)?
        } else if room(&o, from + 1)
            && !o.unknown.contains_key("battle")
            && o.scene == Scene::TextOrMenu
        {
            walk::tap(d, B)?
        } else {
            idle(d)?
        };
        if !compatible(&o) || o.frame <= prior {
            return Err("Stale League arrival".into());
        }
    }
    Err(format!("Room transition stalled: {}", summary(&o)).into())
}

// Keep a stop useful even when the game never returns to the map.
// Species and move names come from local tables, never displayed nicknames.
fn faint_report(name: &str, after: &Observation) -> String {
    let mut report = format!("Lead fainted against {name}");
    if !compatible(after) || after.unknown.contains_key("battle") || after.scene != Scene::Battle {
        return report;
    }
    let Some(b) = after
        .battle
        .as_ref()
        .filter(|b| b.kind == BattleKind::Trainer && b.player.hp == 0)
    else {
        return report;
    };
    let moves = &b.player.moves;
    let empty = moves
        .ids
        .iter()
        .zip(moves.pp)
        .filter(|(_, pp)| *pp == 0)
        .filter_map(|(&id, _)| crate::game::move_data(Game::Crystal, id).map(|m| m.name))
        .collect::<Vec<_>>();
    let foe = &b.opponent;
    report.push_str(&format!(
        ". Last opponent {} level {} with {}/{} HP",
        crate::game::methods::species_name(foe.species_index),
        foe.level,
        foe.hp,
        foe.max_hp
    ));
    if !empty.is_empty() {
        report.push_str(&format!(". Out of PP for {}", empty.join(", ")));
    }
    report.push_str(". Check the original Indigo team with plan-prep --league");
    report
}

// Report slot one at each observed boundary, even if the active member changes.
// Keep names and other private party data out of the comparison.
fn lead_resources(o: &Observation) -> Option<serde_json::Value> {
    if !compatible(o)
        || o.unknown
            .keys()
            .any(|k| k.split(['.', '[']).next() == Some("party"))
    {
        return None;
    }
    let mon = o.party.as_ref()?.first()?;
    Some(
        serde_json::json!({"species":mon.species_index,"hp":mon.hp,"max_hp":mon.max_hp,"status":mon.status,"moves":mon.moves.ids,"pp":mon.moves.pp}),
    )
}

fn duel(
    d: &mut impl Driver,
    mut o: Observation,
    index: usize,
    policy: Option<LeaguePp>,
    fights: &mut Vec<serde_json::Value>,
) -> Result<Observation> {
    let id = 3 + index as u8;
    let name = FLAGS[index];
    if !free(&o, id) || !proved(&o, index) {
        return Err(format!("Unexpected progress before {name}: {}", summary(&o)).into());
    }
    if id == 7 {
        o = reach(d, o, id, (5, 6))?;
        if !proved(&o, index) {
            return Err("Lost Elite Four proof before Lance".into());
        }
        o = tap(d, &o, UP)?;
    } else {
        o = reach(d, o, id, (5, 8))?;
        if o.facing != Some(Facing::Up) {
            o = tap(d, &o, UP)?;
        }
        if !free(&o, id)
            || !proved(&o, index)
            || at(&o) != Some((5, 8))
            || o.facing != Some(Facing::Up)
        {
            return Err(format!("Cannot face {name}: {}", summary(&o)).into());
        }
        o = tap(d, &o, A)?;
    }
    let limit = d.frames().saturating_add(90000);
    let mut fought = false;
    let mut quiet = 0;
    while d.frames() < limit {
        let prior = o.frame;
        if room(&o, 2) {
            return Err(format!("Blackout against {name}: {}", summary(&o)).into());
        }
        if o.location.is_some() && !room(&o, id) {
            return Err(format!("Left the room during {name}").into());
        }
        if o.scene == Scene::Battle {
            if fought
                || o.battle
                    .as_ref()
                    .is_some_and(|b| b.kind != BattleKind::Trainer)
            {
                return Err(format!("Unexpected battle against {name}").into());
            }
            if o.battle.is_some() {
                let left = limit.saturating_sub(d.frames());
                let begin = d.frames();
                let mut plan = BattlePlan::TACTICAL;
                if index < 3 {
                    plan.move_policy = match policy {
                        Some(LeaguePp::Mixed) => crate::routine::MovePolicy::MixedLeague,
                        Some(LeaguePp::Coverage) => crate::routine::MovePolicy::CoverageLeague,
                        _ => plan.move_policy,
                    };
                }
                let mut trace = policy.map(|_| prompts::Trace::default());
                if let Some(trace) = &mut trace {
                    trace.observe(&o, id);
                }
                let result = fight_with_plan(
                    &mut prompts::Observed {
                        driver: d,
                        trace: trace.as_mut(),
                        room: id,
                    },
                    left,
                    Returns {
                        on_faint: true,
                        on_new_move: false,
                    },
                    plan,
                );
                if let Some(policy) = policy {
                    let (outcome, after) = match &result {
                        Ok((after, outcome)) => (format!("{outcome:?}"), lead_resources(after)),
                        Err(_) => ("Stopped".into(), None),
                    };
                    let record = serde_json::json!({
                        "policy":policy, "trainer":name, "frames":d.frames()-begin,
                        "before":lead_resources(&o), "after":after,"outcome":outcome, "prompts":trace,
                    });
                    eprintln!("League PP {record}");
                    fights.push(record);
                }
                let (after, outcome) = result.map_err(|e| format!("Battle {name}: {e}"))?;
                if outcome == BattleOutcome::LeadFainted {
                    return Err(faint_report(name, &after).into());
                }
                if outcome == BattleOutcome::Lost || room(&after, 2) {
                    return Err(format!("Lost against {name}: {}", summary(&after)).into());
                }
                fought = true;
                o = after;
            } else if o
                .screen_text
                .as_ref()
                .is_some_and(|lines| lines.iter().any(|s| s.contains("wants to battle!")))
            {
                o = tap(d, &o, A)?;
            } else {
                o = idle(d)?;
            }
        } else if o.scene == Scene::Unknown
            || o.location.is_none()
            || o.unknown.contains_key("battle")
        {
            o = idle(d)?;
        } else if !room(&o, id) || o.menu.is_some() || o.battle.is_some() {
            return Err(format!("Unexpected state for {name}: {}", summary(&o)).into());
        } else if fought && proved(&o, index + 1) && (id == 7 || free(&o, id)) {
            if id == 7 && !supported_start(&o, true) {
                return Err("Unexpected state after the Champion".into());
            }
            return Ok(o);
        } else if o.scene == Scene::TextOrMenu || o.scene == Scene::Scripted {
            quiet = 0;
            o = walk::tap(d, B)?;
        } else if free(&o, id) && quiet < 12 {
            quiet += 1;
            o = idle(d)?;
        } else {
            return Err(format!("Missing {name} proof: {}", summary(&o)).into());
        }
        if !compatible(&o) || o.frame <= prior {
            return Err(format!("Stale observation during {name}").into());
        }
    }
    Err(format!("Timed out on {name}: {}", summary(&o)).into())
}

// Shopping and care can return the unchanged observation if nothing was needed.
fn checked_stop(before: &Observation, after: &Observation, won: usize) -> bool {
    (after.frame > before.frame || after == before)
        && free(after, 2 + won as u8)
        && proved(after, won)
        && (if won == 0 {
            matches!(at(after), Some((3 | 11, 9))) && crate::rod::fully_healed(after)
        } else {
            at(after) == at(before)
        })
        && after
            .party
            .as_ref()
            .and_then(|p| p.first())
            .is_some_and(|m| !m.egg && m.hp > 0 && m.hp == m.max_hp && m.status == 0)
}

pub(crate) fn challenge(
    d: &mut impl Driver,
    planner: &Planner,
    current: &Observation,
    policy: Option<LeaguePp>,
    fights: &mut Vec<serde_json::Value>,
) -> Result<Observation> {
    if !supported_start(current, false) {
        return Err("Expected a healed Indigo Center start before the Elite Four".into());
    }
    let mut obs = crate::league_shop::stock(d, planner, current)?;
    if !checked_stop(current, &obs, 0) {
        return Err("Invalid League shopping result".into());
    }
    for i in 0..FLAGS.len() {
        if i == FLAGS.len() - 1 {
            // Sample the party again after the final Elite Four script.
            // A level-up or status change must settle before choosing medicine.
            let ready = d.run(&[Segment {
                keys: 0,
                frames: 16,
            }])?;
            if ready.frame <= obs.frame
                || !free(&ready, 6)
                || !proved(&ready, i)
                || ready.location != obs.location
                || ready.party != obs.party
                || ready.pockets != obs.pockets
            {
                return Err("Unstable party before the Champion".into());
            }
            obs = ready;
        }
        if i > 0 {
            let healed = crate::league_care::heal(d, &obs)?;
            if !checked_stop(&obs, &healed, i) {
                return Err("Lost League progress during care".into());
            }
            obs = healed;
        }
        let arrival = enter(d, obs, 2 + i as u8)?;
        obs = duel(d, arrival, i, policy, fights)?;
    }
    Ok(obs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::crystal_care::{MOVE_SURF, MOVE_WATERFALL},
        observation::ItemCount,
        story::{Pockets, StoryFacts},
        testkit::{Script, battle, mon, overworld},
    };
    #[test]
    fn faint_report_uses_current_opponent_and_only_depleted_moves() {
        let mut lead = mon(154, [8; 2], 0);
        lead.moves.ids = [29, 15, 0, 0];
        lead.moves.pp = [0, 5, 0, 0];
        let mut o = battle(&overworld(vec![lead], 0), mon(229, [8; 2], 12), &[]);
        o.game_id = Game::Crystal.id().into();
        o.battle.as_mut().unwrap().kind = BattleKind::Trainer;
        let report = faint_report("Karen", &o).to_uppercase();
        assert!(
            report.contains("HOUNDOOM") && report.contains("HEADBUTT") && !report.contains("CUT"),
            "{report}"
        );
        o.unknown.insert("battle".into(), "transition".into());
        assert_eq!(faint_report("Karen", &o), "Lead fainted against Karen");
    }

    fn sample(id: u8, wins: usize) -> Observation {
        let mut helper = mon(60, [0; 2], 20);
        helper.moves.ids = [MOVE_SURF, MOVE_WATERFALL, 0, 0];
        let mut o = overworld(vec![helper], 0);
        o.game_id = Game::Crystal.id().into();
        o.travel = Some(Travel::OnFoot);
        o.facing = Some(Facing::Up);
        let loc = o.location.as_mut().unwrap();
        (loc.map_group, loc.map_id) = (Some(16), id);
        (loc.x, loc.y) = if id == 2 { (3, 9) } else { (5, 8) };
        if wins == 5 {
            o.scene = Scene::Scripted;
        }
        o.pockets = Some(Pockets {
            tm_hms: Some(vec![
                ItemCount { item: 56, count: 1 },
                ItemCount { item: 57, count: 1 },
            ]),
            ..Default::default()
        });
        let mut facts = StoryFacts {
            johto_badges: Some(255),
            indigo_fly_unlocked: Some(true),
            ..Default::default()
        };
        for key in ["beat_clair", "got_hm06_whirlpool", "got_hm07_waterfall"] {
            facts.flags.insert(key.into(), true);
        }
        for key in ["dragon_quiz_wrong", "entered_hall_of_fame"] {
            facts.flags.insert(key.into(), false);
        }
        for (i, key) in FLAGS.iter().enumerate() {
            facts.flags.insert((*key).into(), i < wins);
        }
        o.story_facts = Some(facts);
        o
    }

    #[test]
    fn exact_progress_required_at_both_ends() {
        for (obs, done) in [(sample(2, 0), false), (sample(7, 5), true)] {
            assert!(supported_start(&obs, done));
            assert!(!supported_start(&obs, !done));
            for flag in FLAGS.into_iter().chain(["entered_hall_of_fame"]) {
                let mut bad = obs.clone();
                let was = bad
                    .story_facts
                    .as_mut()
                    .unwrap()
                    .flags
                    .remove(flag)
                    .unwrap();
                assert!(!supported_start(&bad, done));
                bad.story_facts
                    .as_mut()
                    .unwrap()
                    .flags
                    .insert(flag.into(), !was);
                assert!(!supported_start(&bad, done));
            }
            for change in [
                |o: &mut Observation| o.location.as_mut().unwrap().map_id += 1,
                |o: &mut Observation| o.schema_version += 1,
                |o: &mut Observation| o.scene = Scene::Battle,
                |o: &mut Observation| {
                    o.unknown.insert("battle".into(), "transition".into());
                },
            ] {
                let mut bad = obs.clone();
                change(&mut bad);
                assert!(!supported_start(&bad, done));
            }
        }
    }

    #[test]
    fn care_requires_same_tile_and_progress_and_a_healthy_lead() {
        let current = sample(3, 1);
        assert!(checked_stop(&current, &current, 1));
        let mut after = current.clone();
        after.facing = Some(Facing::Left);
        assert!(!checked_stop(&current, &after, 1));
        after.frame += 1;
        assert!(checked_stop(&current, &after, 1));
        after.location.as_mut().unwrap().x += 1;
        assert!(!checked_stop(&current, &after, 1));
        after.location.as_mut().unwrap().x -= 1;
        after.party.as_mut().unwrap()[0].hp = 0;
        assert!(!checked_stop(&current, &after, 1));
        let mut skipped = sample(3, 2);
        skipped.frame = 1;
        assert!(!checked_stop(&current, &skipped, 1));
    }

    #[test]
    fn no_followup_input_after_a_stale_reply_blackout_or_wild_encounter() {
        let current = sample(3, 0);
        let mut blackout = sample(2, 0);
        blackout.frame = 24;
        let mut wild = battle(&current, mon(60, [0xaa; 2], 20), &[]);
        wild.frame = 24;
        for first in [current.clone(), blackout, wild] {
            let mut script = Script::new([], first);
            assert!(duel(&mut script, current.clone(), 0, None, &mut Vec::new()).is_err());
            assert_eq!(script.presses, [A]);
            assert_eq!(script.frames, 24);
        }
    }

    #[test]
    fn pp_observation_rejects_unread_slots_and_never_copies_nicknames() {
        let mut o = sample(3, 0);
        o.party.as_mut().unwrap()[0].nickname = Some("Private".into());
        let snapshot = lead_resources(&o).unwrap();
        assert!(!snapshot.to_string().contains("Private"));
        assert_eq!(
            snapshot["pp"],
            serde_json::json!(o.party.as_ref().unwrap()[0].moves.pp)
        );
        o.unknown.insert("party.0.moves".into(), "unread".into());
        assert!(lead_resources(&o).is_none());
    }

    #[test]
    fn recording_a_command_leaves_the_input_and_frame_trace_unchanged() {
        let current = sample(3, 0);
        let mut trainer = battle(&current, mon(178, [0; 2], 20), &["\u{25b6}FIGHT PKMN"]);
        let b = trainer.battle.as_mut().unwrap();
        b.kind = BattleKind::Trainer;
        b.player.moves.pp = [15, 15, 0, 0];
        trainer.frame = 24;
        let mut faint = trainer.clone();
        faint.frame = 26;
        faint.battle.as_mut().unwrap().player.hp = 0;
        let mut reference = Script::new([trainer.clone()], faint.clone());
        let mut measured = Script::new([trainer], faint);
        let mut fights = Vec::new();
        assert!(duel(&mut reference, current.clone(), 0, None, &mut Vec::new()).is_err());
        assert!(
            duel(
                &mut measured,
                current,
                0,
                Some(LeaguePp::Standard),
                &mut fights
            )
            .is_err()
        );
        assert_eq!(reference.frames(), measured.frames());
        assert_eq!(reference.presses, measured.presses);
        assert_eq!(fights[0]["prompts"]["samples"][0]["frame"], 24);
    }

    #[test]
    fn a_faint_is_counted_in_the_comparison() {
        let current = sample(3, 0);
        let mut trainer = battle(&current, mon(178, [0; 2], 20), &[]);
        trainer.battle.as_mut().unwrap().kind = BattleKind::Trainer;
        trainer.frame = 24;
        let mut faint = trainer.clone();
        faint.frame = 26;
        faint.battle.as_mut().unwrap().player.hp = 0;
        let mut script = Script::new([trainer], faint);
        let mut fights = Vec::new();
        assert!(duel(&mut script, current, 0, Some(LeaguePp::Mixed), &mut fights).is_err());
        assert_eq!(fights.len(), 1);
        assert_eq!(fights[0]["policy"], "mixed");
        assert_eq!(fights[0]["trainer"], FLAGS[0]);
        assert_eq!(fights[0]["outcome"], "LeadFainted");
        assert_eq!(script.presses, [A]);
    }

    #[test]
    fn faint_stops_before_another_button() {
        let current = sample(3, 0);
        let mut trainer = battle(&current, mon(178, [0; 2], 20), &[]);
        trainer.battle.as_mut().unwrap().kind = BattleKind::Trainer;
        trainer.frame = 24;
        let mut faint = trainer.clone();
        faint.frame = 26;
        faint.battle.as_mut().unwrap().player.hp = 0;
        let mut script = Script::new([trainer], faint);
        let err = duel(&mut script, current, 0, None, &mut Vec::new()).unwrap_err();
        assert!(err.to_string().contains("Lead fainted"));
        assert_eq!(script.presses, [A]);
        assert_eq!(script.frames, 26);
    }
}
