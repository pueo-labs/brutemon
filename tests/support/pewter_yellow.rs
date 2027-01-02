//! Private Yellow alternative for the first badge. Confirm each menu before
//! spending, verify a legal catch, then use the in-game party Switch command.
//! No shared co-player policy or action on an existing player's save.
use super::*;
use pokebrute::{
    catch,
    routine::{LEFT, START},
};

const SHOP: u8 = 56;
const ALLY: &str = "NidoranM";
const KICK: u8 = 24;

fn cursor(o: &Observation, row: u8, max: u8, word: &str) -> Result<()> {
    if !o.menu.as_ref().is_some_and(|m| {
        m.current_item == row
            && m.max_item == max
            && m.cursor_line.to_ascii_uppercase().contains(word)
    }) {
        return Err("Unexpected menu".into());
    }
    Ok(())
}
fn buttons(d: &mut WorkerDriver<'_>, keys: &[u8]) -> Result<Observation> {
    let mut last = None;
    for &key in keys {
        last = Some(walk::tap(d, key)?);
    }
    last.ok_or_else(|| "Missing input".into())
}

pub(super) fn shop(d: &mut WorkerDriver<'_>) -> Result<Observation> {
    let ready = pewter_center(d)?;
    let money = player(&ready)?.money;
    assert_eq!(journey::poke_balls(&ready), Some(0));
    assert!(money >= 1600);
    tile(d, PEWTER, 23, 18)?;
    check_map(d, PEWTER)?;
    door(d, PEWTER, SHOP, UP)?;
    routine::wait_until(d, 1000, |o| here(o, SHOP))?;
    tile(d, SHOP, 2, 5)?;
    check_map(d, SHOP)?;
    let buy = buttons(d, &[LEFT, A, 0, 0, A, 0])?;
    cursor(&buy, 0, 2, "BUY")?;
    let item = buttons(d, &[A, 0, 0, 0, 0, 0])?;
    cursor(&item, 0, 2, "BALL")?;
    buttons(d, &[A, 0, 0, 0])?;
    buttons(d, &[UP; 7])?;
    let confirm = buttons(d, &[A, 0, 0, A, 0, 0])?;
    cursor(&confirm, 0, 1, "YES")?;
    buttons(d, &[A, 0, 0, A, 0])?;
    dialogue(d, SHOP, 2, 5)?;
    let bought = check_map(d, SHOP)?;
    assert_eq!(journey::poke_balls(&bought), Some(8));
    assert_eq!(player(&bought)?.money, money - 1600);
    Ok(bought)
}

fn grass(d: &mut WorkerDriver<'_>) -> Result<()> {
    walk_to(d, PEWTER, Goal::Edge(DOWN), ROUTE_TWO)?;
    check_map(d, ROUTE_TWO)?;
    tile(d, ROUTE_TWO, 9, 3)
}
fn encounter(d: &mut WorkerDriver<'_>, mut o: Observation) -> Result<Observation> {
    let start = d.frames();
    while d.frames() - start < 9000 {
        o = match o.scene {
            Scene::Battle if o.battle.is_some() => {
                if !o
                    .battle
                    .as_ref()
                    .is_some_and(|b| b.kind == BattleKind::Wild)
                {
                    return Err("Unexpected trainer".into());
                }
                return Ok(o);
            }
            Scene::Battle => walk::tap(d, B)?,
            Scene::Overworld if here(&o, ROUTE_TWO) => {
                let key = grind::grass_direction(o.map_view.as_deref().ok_or("No view")?)
                    .ok_or("No grass")?;
                walk::tap(d, key)?
            }
            Scene::Unknown | Scene::Scripted => walk::tap(d, 0)?,
            _ => return Err("Unexpected grass state".into()),
        };
    }
    Err("No encounter in budget".into())
}
fn leave(d: &mut WorkerDriver<'_>) -> Result<Observation> {
    let (next, fled) = journey::flee(d, 6000)?;
    if !matches!(fled, Fled::Away) {
        return Err("Failed to flee".into());
    }
    Ok(next)
}

pub(super) fn recruit(d: &mut WorkerDriver<'_>) -> Result<Observation> {
    tile(d, SHOP, 3, 7)?;
    check_map(d, SHOP)?;
    door(d, SHOP, PEWTER, DOWN)?;
    check_map(d, PEWTER)?;
    grass(d)?;
    let mut o = check_map(d, ROUTE_TWO)?;
    for _ in 0..40 {
        o = encounter(d, o)?;
        let foe = &o.battle.as_ref().ok_or("Missing foe")?.opponent;
        if foe.species.as_deref() == Some(ALLY) && foe.level == 6 {
            let (_, caught) = catch::throw(d, 9000)?;
            assert!(matches!(caught, catch::End::Caught));
            let after = check_map(d, ROUTE_TWO)?;
            assert!(journey::poke_balls(&after).is_some_and(|n| n < 8));
            return Ok(after);
        }
        o = leave(d)?;
    }
    Err("No suitable ally".into())
}

fn switch(d: &mut WorkerDriver<'_>, start: &Observation) -> Result<Observation> {
    let Some([starter, ally]) = start.party.as_deref() else {
        return Err("Expected two party members".into());
    };
    assert_eq!(starter.species.as_deref(), Some("Pikachu"));
    assert_eq!(ally.species.as_deref(), Some(ALLY));
    assert_eq!(ally.level, 6);
    assert_eq!(ally.hp, ally.max_hp);
    cursor(&buttons(d, &[START, DOWN])?, 1, 7, "POK")?;
    cursor(&buttons(d, &[A, 0, 0, 0, 0, DOWN])?, 1, 1, "")?;
    cursor(&buttons(d, &[A, 0, 0, DOWN])?, 1, 2, "SWITCH")?;
    cursor(&buttons(d, &[A, 0, 0, UP])?, 0, 1, "")?;
    buttons(d, &[A, 0, 0, B, 0, B, 0])?;
    let next = check_map(d, ROUTE_TWO)?;
    assert!(matches!(next.party.as_deref(),Some([a,b]) if a==ally && b==starter));
    Ok(next)
}

pub(super) fn prepare(d: &mut WorkerDriver<'_>, start: &Observation) -> Result<Observation> {
    let mut o = switch(d, start)?;
    let mut wins = 0;
    let mut heals = 0;
    for _ in 0..70 {
        o = encounter(d, o)?;
        let battle = o.battle.as_ref().ok_or("Missing encounter")?;
        let foe = &battle.opponent;
        if foe.level + 2 > battle.player.level || foe.level > 5 {
            o = leave(d)?;
        } else {
            let (next, result) = routine::fight_with(d, 10000, routine::Returns::TO_PLAYER)?;
            if !matches!(result, routine::BattleOutcome::Won) {
                return Err(format!("Stop {result:?}").into());
            }
            wins += 1;
            o = next;
        }
        if !here(&o, ROUTE_TWO) {
            return Err("Not back on route".into());
        }
        let p = lead(&o)?;
        if p.level >= 12 {
            assert!(p.moves.ids.contains(&KICK));
            eprintln!("Yellow training {wins} wins {heals} heals");
            check_map(d, ROUTE_TWO)?;
            return return_to_city(d);
        }
        if p.hp * 100 < p.max_hp * 85 || p.moves.pp[1] < 5 {
            return_to_city(d)?;
            pewter_center(d)?;
            heals += 1;
            grass(d)?;
            o = check_map(d, ROUTE_TWO)?;
        }
    }
    Err("Training budget exceeded".into())
}
fn return_to_city(d: &mut WorkerDriver<'_>) -> Result<Observation> {
    walk_to(d, ROUTE_TWO, Goal::Edge(UP), PEWTER)?;
    check_map(d, PEWTER)
}
