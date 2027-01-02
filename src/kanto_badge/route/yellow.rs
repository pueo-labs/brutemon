//! Yellow alternative for the first badge. Confirm each menu before
//! spending, verify a legal catch, then use the in-game party Switch command.
//! No shared co-player policy or action on an existing player's save.
use super::*;
use crate::{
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
fn buttons(d: &mut Play<'_>, keys: &[u8]) -> Result<Observation> {
    let mut last = None;
    for &key in keys {
        last = Some(walk::tap(d, key)?);
    }
    last.ok_or_else(|| "Missing input".into())
}

pub(super) fn shop(d: &mut Play<'_>) -> Result<Observation> {
    let ready = pewter_center(d)?;
    let money = player(&ready)?.money;
    require(
        journey::poke_balls(&ready) == Some(0),
        "Unexpected initial ball stock",
    )?;
    require(money >= 1600, "Not enough money for eight balls")?;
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
    // First quantity is one. Seven increments select eight balls.
    let confirm = buttons(d, &[A, 0, 0, A, 0, 0])?;
    cursor(&confirm, 0, 1, "YES")?;
    buttons(d, &[A, 0, 0, A, 0])?;
    dialogue(d, SHOP, 2, 5)?;
    let bought = check_map(d, SHOP)?;
    require(
        journey::poke_balls(&bought) == Some(8),
        "Purchase count mismatch",
    )?;
    require(
        player(&bought)?.money == money - 1600,
        "Purchase price mismatch",
    )?;
    d.report.balls_bought = 8;
    Ok(bought)
}

fn grass(d: &mut Play<'_>) -> Result<()> {
    walk_to(d, PEWTER, Goal::Edge(DOWN), ROUTE_TWO)?;
    check_map(d, ROUTE_TWO)?;
    tile(d, ROUTE_TWO, 9, 3)
}
fn encounter(d: &mut Play<'_>, mut o: Observation) -> Result<Observation> {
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
fn leave(d: &mut Play<'_>) -> Result<Observation> {
    let (next, fled) = journey::flee(d, 6000)?;
    if !matches!(fled, Fled::Away) {
        return Err("Failed to flee".into());
    }
    Ok(next)
}

fn check_stock(continued: &Observation) -> Result<()> {
    require(
        journey::poke_balls(continued) == Some(8),
        "Expected eight balls after continuing the purchase",
    )
}

pub(super) fn recruit(d: &mut Play<'_>, continued: &Observation) -> Result<Observation> {
    check_stock(continued)?;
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
            require(matches!(caught, catch::End::Caught), "Catch failed")?;
            let after = check_map(d, ROUTE_TWO)?;
            require(
                journey::poke_balls(&after).is_some_and(|n| n < 8),
                "No ball consumption",
            )?;
            return Ok(after);
        }
        o = leave(d)?;
    }
    Err("No suitable ally".into())
}

fn switch(d: &mut Play<'_>, start: &Observation) -> Result<Observation> {
    let Some([starter, ally]) = start.party.as_deref() else {
        return Err("Expected two party members".into());
    };
    require(
        starter.species.as_deref() == Some("Pikachu"),
        "Unexpected starter",
    )?;
    require(ally.species.as_deref() == Some(ALLY), "Unexpected ally")?;
    require(ally.level == 6, "Unexpected ally level")?;
    require(ally.hp == ally.max_hp, "Ally needs healing")?;
    // The party screen has no reliable map coordinates. Check its two-slot
    // cursor, the Switch command and both records when back on Route 2.
    cursor(&buttons(d, &[START, DOWN])?, 1, 7, "POK")?;
    cursor(&buttons(d, &[A, 0, 0, 0, 0, DOWN])?, 1, 1, "")?;
    cursor(&buttons(d, &[A, 0, 0, DOWN])?, 1, 2, "SWITCH")?;
    cursor(&buttons(d, &[A, 0, 0, UP])?, 0, 1, "")?;
    buttons(d, &[A, 0, 0, B, 0, B, 0])?;
    let next = check_map(d, ROUTE_TWO)?;
    require(
        matches!(next.party.as_deref(),Some([a,b]) if a==ally && b==starter),
        "Party swap failed",
    )?;
    Ok(next)
}

pub(super) fn prepare(d: &mut Play<'_>, start: &Observation) -> Result<Observation> {
    let mut o = switch(d, start)?;
    let mut wins = 0;
    let mut heals = 0;
    for _ in 0..70 {
        o = encounter(d, o)?;
        let battle = o.battle.as_ref().ok_or("Missing encounter")?;
        let foe = &battle.opponent;
        if foe.level.saturating_add(2) > battle.player.level || foe.level > 5 {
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
            require(p.moves.ids.contains(&KICK), "Double Kick missing")?;
            d.report.training_wins = wins;
            d.report.training_heals = heals;
            d.event("trained", Some(p.level));
            check_map(d, ROUTE_TWO)?;
            return return_to_city(d);
        }
        if u32::from(p.hp) * 100 < u32::from(p.max_hp) * 85 || p.moves.pp[1] < 5 {
            return_to_city(d)?;
            pewter_center(d)?;
            heals += 1;
            grass(d)?;
            o = check_map(d, ROUTE_TWO)?;
        }
    }
    Err("Training budget exceeded".into())
}
fn return_to_city(d: &mut Play<'_>) -> Result<Observation> {
    walk_to(d, ROUTE_TWO, Goal::Edge(UP), PEWTER)?;
    check_map(d, PEWTER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        observation::{Bag, ItemCount},
        testkit,
    };

    #[test]
    fn new_worker_must_read_the_eight_purchased_balls_before_leaving() {
        let mut seen = testkit::overworld(vec![testkit::mon(1, [0, 0], 5)], 0);
        seen.bag = None;
        assert!(check_stock(&seen).is_err());
        for count in [0, 1, 7, 8, 9] {
            seen.bag = Some(Bag {
                balls: vec![ItemCount {
                    item: journey::POKE_BALL,
                    count,
                }],
                key_items: Vec::new(),
            });
            assert_eq!(check_stock(&seen).is_ok(), count == 8);
        }
    }
}
