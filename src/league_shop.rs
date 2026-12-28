//! Restock at the Indigo Plateau clerk before entering the League.
use crate::{
    Result,
    care::{ShopPlan, ShoppingTarget, plan_purchase, shop_at_mart},
    crystal_shops::Shop,
    game::{Game, crystal_care::gym_shopping_target, crystal_facts::MAX_ITEMS},
    observation::{Facing, ItemCount, Observation, SCHEMA_VERSION, Scene, Travel},
    preparation::Planner,
    routine::{A, B, Driver, UP},
    walk::{self, Goal},
    world::MapKey,
};

const FLOOR: u32 = 5_000;
const CENTER: MapKey = MapKey::new(16, 2);
const CLERK: (u8, u8) = (11, 7);
const COUNTER: (u8, u8) = (11, 9);

fn center(obs: &Observation) -> bool {
    obs.game_id == Game::Crystal.id()
        && obs.schema_version == SCHEMA_VERSION
        && walk::map_key(obs) == Some(CENTER.to_walk_key())
        && !matches!(
            obs.scene,
            Scene::OutsideMap | Scene::Unknown | Scene::Battle
        )
        && obs.battle.is_none()
        && !obs.unknown.contains_key("battle")
        && obs.story_facts.as_ref().is_some_and(|facts| {
            facts.johto_badges == Some(0xff) && facts.indigo_fly_unlocked == Some(true)
        })
}

fn counter(obs: &Observation) -> bool {
    center(obs)
        && obs.location.as_ref().map(|l| (l.x, l.y)) == Some(COUNTER)
        && obs.facing == Some(Facing::Up)
}

fn free(obs: &Observation) -> bool {
    center(obs)
        && obs.travel == Some(Travel::OnFoot)
        && obs.scene == Scene::Overworld
        && obs.menu.is_none()
}

fn plan(current: &Observation, shops: &[Shop]) -> Result<(ShoppingTarget, ShopPlan)> {
    if !free(current) {
        return Err("Expected a stable Indigo Center".into());
    }
    let mut sellers = shops.iter().filter(|s| {
        s.map == CENTER && s.clerk == CLERK && s.available(current.story_facts.as_ref())
    });
    let seller = sellers.next().ok_or("Missing Indigo Mart clerk")?;
    if sellers.next().is_some() {
        return Err("Ambiguous Indigo Mart stock".into());
    }
    let mut target = gym_shopping_target(0, 10, 5, 0, FLOOR);
    for order in &mut target.orders {
        let mut listings = seller.items.iter().filter(|entry| entry.0 == order.item);
        let &(_, price) = listings.next().ok_or("Missing Indigo Mart price")?;
        if price == 0 || listings.next().is_some() {
            return Err("Invalid Indigo Mart price".into());
        }
        order.unit_price = u32::from(price);
    }
    let cash = current.player.as_ref().ok_or("Unread balance")?.money;
    let items = current
        .pockets
        .as_ref()
        .and_then(|p| p.items.as_deref())
        .ok_or("Unread Items pocket")?;
    if items.iter().enumerate().any(|(i, item)| {
        !(1..=99).contains(&item.count) || items[..i].iter().any(|other| other.item == item.item)
    }) {
        return Err("Invalid or duplicate Items stack".into());
    }
    let expected = plan_purchase(Some(cash), Some(items), None, &target)
        .ok_or("Cannot plan League shopping")?;
    if !expected.shortfall.is_empty() || expected.money_after < FLOOR {
        return Err("Insufficient funds for the requested League stock and reserve".into());
    }

    if items.len() + expected.buys.iter().filter(|b| b.current == 0).count() > MAX_ITEMS {
        return Err("No room for League medicine".into());
    }

    Ok((target, expected))
}

fn verified(before: &Observation, after: &Observation, expected: &ShopPlan) -> Result<()> {
    if after.frame <= before.frame || !free(after) || !counter(after) {
        return Err("Unverified return from Indigo Mart".into());
    }
    let mut player = before.player.clone().ok_or("Unread pre-purchase balance")?;
    if player.money.checked_sub(expected.spent) != Some(expected.money_after)
        || expected.money_after < FLOOR
    {
        return Err("Unexpected Indigo Mart cost".into());
    }
    player.money = expected.money_after;
    if after.player.as_ref() != Some(&player) {
        return Err("Unexpected Indigo Mart balance or trainer".into());
    }
    let mut pockets = before
        .pockets
        .clone()
        .ok_or("Unread pre-purchase pockets")?;
    let items = pockets.items.as_mut().ok_or("Unread pre-purchase stock")?;
    for buy in &expected.buys {
        if let Some(stack) = items.iter_mut().find(|entry| entry.item == buy.item) {
            stack.count = stack
                .count
                .checked_add(buy.buy)
                .ok_or("Unexpected Indigo Mart stack")?;
        } else {
            items.push(ItemCount {
                item: buy.item,
                count: buy.buy,
            });
        }
    }
    if after.pockets.as_ref() != Some(&pockets) {
        return Err("Unexpected Indigo Mart inventory".into());
    }
    Ok(())
}

/// Buy only the deficit. Never repeat a transaction with an uncertain result.
pub(crate) fn stock(
    driver: &mut impl Driver,
    planner: &Planner,
    current: &Observation,
) -> Result<Observation> {
    let (target, expected) = plan(current, planner.shops())?;
    if expected.buys.is_empty() {
        return Ok(current.clone());
    }
    let mut obs = walk::walk(
        driver,
        CENTER.to_walk_key(),
        Goal::Tile(COUNTER.0, COUNTER.1),
        &[(5, 13), (6, 13), (0, 13), (14, 3)],
        8_000,
    )?;
    if obs.frame <= current.frame
        || !free(&obs)
        || obs.location.as_ref().map(|l| (l.x, l.y)) != Some(COUNTER)
    {
        return Err("Missed Indigo medicine counter".into());
    }
    if obs.facing != Some(Facing::Up) {
        let before = obs.frame;
        obs = walk::tap(driver, UP)?;
        if obs.frame <= before {
            return Err("Stale Indigo turn".into());
        }
    }
    if !counter(&obs) || !free(&obs) {
        return Err("Cannot confirm position facing Indigo clerk".into());
    }
    for attempt in 0..32 {
        let before = obs.frame;
        obs = walk::tap(driver, if attempt == 0 { A } else { B })?;
        if obs.frame <= before || !counter(&obs) {
            return Err("Lost position opening Indigo Mart".into());
        }
        if obs.menu.is_some() {
            break;
        }
        if obs.scene != Scene::Scripted {
            return Err("Unexpected scene opening Indigo Mart".into());
        }
    }
    if !obs.menu.as_ref().is_some_and(|m| {
        m.cursor_line
            .split_once('\u{25b6}')
            .is_some_and(|(_, label)| label.trim() == "BUY")
    }) || obs.player != current.player
        || obs.pockets != current.pockets
    {
        return Err("Unconfirmed BUY menu, balance or inventory".into());
    }

    let (after, plan) = shop_at_mart(driver, &obs, &target, 120_000)
        .map_err(|_| "Indigo Mart transaction interrupted")?;
    if plan != expected {
        return Err("Indigo Mart plan changed".into());
    }
    verified(&obs, &after, &expected)?;
    let receipt = driver.run(&[crate::protocol::Segment { keys: 0, frames: 2 }])?;
    if receipt.frame <= after.frame {
        return Err("Stale Indigo receipt".into());
    }
    verified(&obs, &receipt, &expected)?;
    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::crystal_care::{ITEM_FULL_HEAL as CURE, ITEM_HYPER_POTION as HYPER},
        observation::Player,
        story::{Pockets, StoryFacts},
        testkit::overworld,
    };

    fn seller() -> Shop {
        let mut shop = Shop::unconditional(CENTER, vec![(HYPER, 1200), (CURE, 600)]);
        shop.clerk = CLERK;
        shop
    }

    fn at_center(cash: u32, items: Vec<ItemCount>) -> Observation {
        let mut o = overworld(vec![], 0);
        o.game_id = Game::Crystal.id().into();
        let loc = o.location.as_mut().unwrap();
        loc.map_group = Some(16);
        loc.map_id = 2;
        (loc.x, loc.y) = COUNTER;
        o.travel = Some(Travel::OnFoot);
        o.facing = Some(Facing::Up);
        o.story_facts = Some(StoryFacts {
            johto_badges: Some(255),
            indigo_fly_unlocked: Some(true),
            ..Default::default()
        });
        o.player = Some(Player {
            name: "TEST".into(),
            trainer_id: 1,
            money: cash,
            badges: 8,
        });
        o.pockets = Some(Pockets {
            items: Some(items),
            ..Default::default()
        });
        o
    }

    #[test]
    fn reserve_capacity_and_rom_prices_are_enforced_before_walking() {
        let mut shop = seller();
        let o = at_center(20_000, vec![]);
        let (_, order) = plan(&o, std::slice::from_ref(&shop)).unwrap();
        assert_eq!((order.spent, order.money_after), (15_000, FLOOR));
        shop.items[0].1 += 1;
        assert!(plan(&o, &[shop]).is_err());
        let full = (50..70).map(|item| ItemCount { item, count: 1 }).collect();
        assert!(plan(&at_center(30_000, full), &[seller()]).is_err());
        let stocked = at_center(
            FLOOR,
            vec![
                ItemCount {
                    item: HYPER,
                    count: 10,
                },
                ItemCount {
                    item: CURE,
                    count: 6,
                },
            ],
        );
        assert!(plan(&stocked, &[seller()]).unwrap().1.buys.is_empty());
    }

    #[test]
    fn reject_unread_or_ambiguous_shopping_evidence() {
        let mut o = at_center(25_000, vec![]);
        assert!(plan(&o, &[]).is_err());
        assert!(plan(&o, &[seller(), seller()]).is_err());
        let mut shop = seller();
        shop.items.push((HYPER, 1));
        assert!(plan(&o, &[shop]).is_err());
        o.unknown.insert("battle".into(), "unread".into());
        assert!(plan(&o, &[seller()]).is_err());
        o.unknown.clear();
        o.pockets.as_mut().unwrap().items = None;
        assert!(plan(&o, &[seller()]).is_err());
    }

    #[test]
    fn receipt_requires_exact_stock_cash_and_fresh_position() {
        let before = at_center(
            20_000,
            vec![ItemCount {
                item: HYPER,
                count: 2,
            }],
        );
        let (_, order) = plan(&before, &[seller()]).unwrap();
        let mut after = at_center(
            7_400,
            vec![
                ItemCount {
                    item: HYPER,
                    count: 10,
                },
                ItemCount {
                    item: CURE,
                    count: 5,
                },
            ],
        );
        assert!(verified(&before, &after, &order).is_err());
        after.frame += 1;
        verified(&before, &after, &order).unwrap();
        after.player.as_mut().unwrap().money += 1;
        assert!(verified(&before, &after, &order).is_err());
        after.player = Some(Player {
            money: 7400,
            ..before.player.clone().unwrap()
        });
        after.pockets.as_mut().unwrap().items.as_mut().unwrap()[1].count = 4;
        assert!(verified(&before, &after, &order).is_err());
    }
}
