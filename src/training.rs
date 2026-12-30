//! One supervised Crystal shared-XP trip from the Indigo nurse.
use crate::{
    Result,
    game::methods::species_name,
    observation::{Observation, Pokemon, Scene, Travel},
    protocol::Segment,
    rod, rotation,
    routine::{self, DOWN, Driver, UP, WorkerDriver},
    training_risk, training_switch,
    walk::{self, Goal, MapKey},
};
const CENTER: MapKey = (Some(16), 2);
const OUTSIDE: MapKey = (Some(16), 1);
const CAVE: MapKey = (Some(3), 91);

#[derive(Clone, Copy)]
pub struct Limits {
    pub level_cap: u8,
    pub delay: u16,
    pub budget: u64,
}

fn standing(o: &Observation, map: MapKey, tile: (u8, u8)) -> bool {
    o.scene == Scene::Overworld
        && o.travel == Some(Travel::OnFoot)
        && o.battle.is_none()
        && o.menu.is_none()
        && walk::map_key(o) == Some(map)
        && rod::at(o) == Some((tile.0.into(), tile.1.into()))
        && !o.unknown.contains_key("battle")
}

fn require(o: &Observation, base: &Observation, map: MapKey, tile: (u8, u8)) -> Result<()> {
    if o.frame <= base.frame
        || !standing(o, map, tile)
        || o.party != base.party
        || o.player != base.player
        || o.pockets != base.pockets
    {
        return Err(format!(
            "Unconfirmed training stop at {map:?} {tile:?}, saw {:?} {:?}",
            o.scene,
            rod::at(o)
        )
        .into());
    }
    Ok(())
}

fn step(d: &mut impl Driver, key: u8, wait: u16) -> Result<Observation> {
    d.run(&[
        Segment {
            keys: key.into(),
            frames: 4,
        },
        Segment {
            keys: 0,
            frames: wait,
        },
    ])
}

fn door(
    d: &mut impl Driver,
    base: &Observation,
    from: (MapKey, (u8, u8)),
    to: (MapKey, (u8, u8)),
    key: u8,
    settle: u16,
) -> Result<Observation> {
    let (x, y) = from.1;
    let here = walk::walk(d, from.0, Goal::Tile(x, y), &[], 1500)?;
    require(&here, base, from.0, from.1)?;
    let mut next = step(d, key, 65)?;
    if standing(&next, from.0, from.1) {
        require(&next, &here, from.0, from.1)?;
        next = step(d, key, 65)?;
    }
    if settle > 0 {
        next = step(d, 0, settle)?;
    }
    require(&next, &here, to.0, to.1)?;
    Ok(next)
}

fn wait_at_nurse(d: &mut impl Driver, swapped: &Observation, delay: u16) -> Result<Observation> {
    let ready = d.run(&[Segment {
        keys: 0,
        frames: 2 + delay,
    }])?;
    require(&ready, swapped, CENTER, (3, 9))?;
    Ok(ready)
}

fn encounter(d: &mut impl Driver, base: &Observation) -> Result<Observation> {
    let outside = door(d, base, (CENTER, (5, 13)), (OUTSIDE, (9, 6)), DOWN, 120)?;
    let cave = door(d, &outside, (OUTSIDE, (9, 13)), (CAVE, (13, 6)), DOWN, 0)?;
    let first = step(d, DOWN, 65)?;
    require(&first, &cave, CAVE, (13, 7))?;
    let mut prev = step(d, 0, 162)?;
    require(&prev, &first, CAVE, (13, 7))?;
    for y in [9, 7].into_iter().cycle().take(16) {
        let o = walk::walk(d, CAVE, Goal::Tile(13, y), &[], 1500)?;
        if o.scene != Scene::Overworld {
            if o.frame <= prev.frame || walk::map_key(&o) != Some(CAVE) {
                return Err("Lost training encounter".into());
            }
            let menu = training_switch::menu(d, o)?;
            if menu.party != base.party || menu.player != base.player || menu.frame <= prev.frame {
                return Err("Training participants changed".into());
            }
            return Ok(menu);
        }
        require(&o, &prev, CAVE, (13, y))?;
        prev = o;
    }
    Err("No encounter within sixteen passes".into())
}

fn award(before: &Pokemon, after: &Pokemon, gain: u32, level: u8, veteran: bool) -> Result<()> {
    let mut expected = before.clone();
    expected.experience = Some(
        before
            .experience
            .and_then(|x| x.checked_add(gain))
            .ok_or("Missing starting XP")?,
    );
    if veteran {
        if after.hp == 0
            || after.hp > before.hp
            || after
                .moves
                .pp
                .iter()
                .zip(before.moves.pp)
                .any(|(&a, b)| a > b)
        {
            return Err("Unexpected veteran HP or PP".into());
        }
        expected.moves.pp = after.moves.pp;
        expected.hp = after.hp;
    } else if level > before.level && after.max_hp >= before.max_hp && after.hp == after.max_hp {
        expected.stats = after.stats;
        expected.hp = after.hp;
        expected.max_hp = after.max_hp;
        expected.level = level;
    }
    if &expected != after || after.level != level {
        return Err("Party change did not match projected training award".into());
    }
    Ok(())
}

pub fn run(
    driver: &mut WorkerDriver<'_>,
    start: &Observation,
    slot: u8,
    species: &str,
    limits: Limits,
) -> Result<(Observation, serde_json::Value)> {
    if limits.delay > 600 {
        return Err("Training delay must be 0 to 600".into());
    }
    if !(2..=6).contains(&slot)
        || !(1..=60000).contains(&limits.budget)
        || !standing(start, CENTER, (3, 9))
    {
        return Err("Need reserve slot 2 to 6, budget 1 to 60000 and Indigo nurse start".into());
    }
    let i = usize::from(slot - 1);
    let party = start.party.as_ref().ok_or("Missing party")?;
    let (veteran, trainee) = training_switch::pair(party, slot)?;
    if party.iter().any(|p| p.egg || p.held_item != Some(0))
        || veteran.level < 40
        || trainee.level >= limits.level_cap
    {
        return Err(
            "Need item-free party without eggs, level 40+ lead and reserve below cap".into(),
        );
    }
    let tables = driver.training_tables(start, i)?;
    tables.check_training_gain(trainee, 0, limits.level_cap)?;
    tables.check_training_gain(veteran, 0, veteran.level)?;
    let begin = driver.frames();
    let d = &mut crate::skill::Budgeted::new(driver, limits.budget);
    let swapped = rotation::rotate(d, start, slot, species)?;
    let ready = wait_at_nurse(d, &swapped, limits.delay)?;
    rotation::verify(&swapped, &ready)?;
    let menu = encounter(d, &ready)?;
    d.driver().check_training_pair(&menu, i)?;
    let risk = training_risk::screen(&menu, slot)?;
    let foe = &menu.battle.as_ref().ok_or("Missing encounter")?.opponent;
    let opponent = species_name(foe.species_index);
    let gain = tables.shared_award(foe)?;
    let level = tables.check_training_gain(trainee, gain, limits.level_cap)?;
    tables.check_training_gain(veteran, gain, veteran.level)?;
    let active = training_switch::switch(d, menu, slot)?;
    let (after, outcome) = routine::fight_with(d, 9000, routine::Returns::TO_PLAYER)?;
    if outcome != routine::BattleOutcome::Won
        || after.frame <= active.frame
        || after.scene != Scene::Overworld
        || walk::map_key(&after) != Some(CAVE)
    {
        return Err("Training win unconfirmed".into());
    }
    let team = after
        .party
        .as_ref()
        .filter(|t| t.len() == party.len())
        .ok_or("Lost party")?;
    award(trainee, &team[0], gain, level, false)?;
    award(veteran, &team[i], gain, veteran.level, true)?;
    let mut expected = start.clone();
    let mut final_team = party.clone();
    final_team[i] = team[0].clone();
    final_team[0].experience = team[i].experience;
    expected.party = Some(final_team.clone());
    final_team[0] = team[i].clone();
    final_team.swap(0, i);
    if *team != final_team || after.player != start.player || after.pockets != start.pockets {
        return Err("Unexpected post-battle changes".into());
    }
    let rest = step(d, 0, 152)?;
    require(
        &rest,
        &after,
        CAVE,
        (
            13,
            match rod::at(&after) {
                Some((13, y @ 7..=9)) => y as u8,
                _ => return Err("Outside training lane".into()),
            },
        ),
    )?;
    let outside = door(d, &rest, (CAVE, (13, 6)), (OUTSIDE, (9, 13)), UP, 140)?;
    let center = door(d, &outside, (OUTSIDE, (9, 6)), (CENTER, (5, 13)), UP, 130)?;
    let healed = rod::talk(d, CENTER, (3, 9), UP, &["Shall we heal your"])?;
    if healed.frame <= center.frame
        || !standing(&healed, CENTER, (3, 9))
        || !rod::fully_healed(&healed)
    {
        return Err("Indigo healing unconfirmed".into());
    }
    let mut back = expected.clone();
    back.party.as_mut().ok_or("Lost training team")?.swap(0, i);
    rotation::verify(&back, &healed)?;
    let end = rotation::rotate(d, &healed, slot, species_name(veteran.species_index))?;
    rotation::verify(&expected, &end)?;
    let spent: Vec<_> = veteran
        .moves
        .pp
        .iter()
        .zip(team[i].moves.pp)
        .map(|(&before, after)| before - after)
        .collect();
    Ok((
        end,
        serde_json::json!({
            "veteran_pp_spent":spent,
            "money_spent":0,
            "opponent":opponent,
            "shared_xp_each":gain,
            "level_before":trainee.level,
            "level_after":level,
            "level_cap":limits.level_cap,
            "switch_damage_bound":risk.damage_bound,
            "switch_risk":risk,
            "veteran_hp_after_battle":team[i].hp,
            "frames":d.frames()-begin,
            "budget":limits.budget,
            "delay":limits.delay
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn departure_needs_a_fresh_sample_at_the_nurse() {
        use crate::testkit::{Script, mon, overworld};

        let mut swapped = overworld(vec![mon(60, [0x88; 2], 20), mon(154, [0x77; 2], 20)], 0);
        swapped.game_id = crate::game::Game::Crystal.id().into();
        swapped.frame = 100;
        swapped.travel = Some(Travel::OnFoot);
        let loc = swapped.location.as_mut().unwrap();
        loc.map_group = CENTER.0;
        loc.map_id = CENTER.1;
        loc.map = Some("INDIGO_PLATEAU_POKECENTER_1F".into());
        loc.x = 3;
        loc.y = 9;
        let mut ready = swapped.clone();
        for frame in [99, 100] {
            ready.frame = frame;
            let mut d = Script::new([], ready.clone());
            assert!(wait_at_nurse(&mut d, &swapped, 0).is_err());
            assert!(d.presses.is_empty());
        }
        ready.frame = 702;
        let mut d = Script::new([], ready.clone());
        wait_at_nurse(&mut d, &swapped, 600).unwrap();
        assert_eq!(d.frames, 602);
        assert!(d.presses.is_empty());
        ready.location.as_mut().unwrap().y += 1;
        let mut d = Script::new([], ready);
        assert!(wait_at_nurse(&mut d, &swapped, 600).is_err());
    }

    #[test]
    fn check_xp_even_without_a_level_and_reject_unapproved_changes() {
        let mut before = crate::testkit::mon(16, [0x88; 2], 20);
        before.experience = Some(50);
        let mut after = before.clone();
        assert!(award(&before, &after, 5, 3, false).is_err());
        after.experience = Some(55);
        award(&before, &after, 5, 3, false).unwrap();
        assert!(award(&before, &after, 5, 4, false).is_err());
        after.moves.pp[0] -= 1;
        assert!(award(&before, &after, 5, 3, false).is_err());
        award(&before, &after, 5, 3, true).unwrap();
        after.hp = 0;
        assert!(award(&before, &after, 5, 3, true).is_err());
        after.hp = 20;
        after.nickname = Some("Different".into());
        assert!(award(&before, &after, 5, 3, true).is_err());
    }
}
