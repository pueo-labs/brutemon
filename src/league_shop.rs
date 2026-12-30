//! Restock at the Indigo Plateau clerk before entering the League.
use crate::{
    Result,
    care::{ItemOrder, PocketKind, ShopPlan, ShoppingTarget, plan_purchase, shop_at_mart},
    crystal_shops::Shop,
    game::{
        Game,
        crystal_care::{ITEM_FULL_RESTORE, gym_shopping_target},
        crystal_facts::MAX_ITEMS,
    },
    league_readiness::unread,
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

fn items_unread(obs: &Observation) -> bool {
    obs.unknown.contains_key("pockets") || unread(obs, "pockets.items")
}

fn center(obs: &Observation) -> bool {
    obs.game_id == Game::Crystal.id()
        && obs.schema_version == SCHEMA_VERSION
        && walk::map_key(obs) == Some(CENTER.to_walk_key())
        && !matches!(
            obs.scene,
            Scene::OutsideMap | Scene::Unknown | Scene::Battle
        )
        && obs.battle.is_none()
        && !items_unread(obs)
        && !obs.unknown.contains_key("story_facts")
        && ![
            "battle",
            "scene",
            "menu",
            "party",
            "player",
            "location",
            "story_facts.johto_badges",
            "story_facts.indigo_fly_unlocked",
            "johto_badges",
            "indigo_fly_unlocked",
        ]
        .iter()
        .any(|key| unread(obs, key))
        && obs.story_facts.as_ref().is_some_and(|facts| {
            facts.johto_badges == Some(0xff) && facts.indigo_fly_unlocked == Some(true)
        })
}

fn counter(obs: &Observation) -> bool {
    center(obs)
        && !unread(obs, "facing")
        && obs.location.as_ref().map(|l| (l.x, l.y)) == Some(COUNTER)
        && obs.facing == Some(Facing::Up)
}

fn free(obs: &Observation) -> bool {
    center(obs)
        && !unread(obs, "travel")
        && obs.travel == Some(Travel::OnFoot)
        && obs.scene == Scene::Overworld
        && obs.menu.is_none()
}

/// The planning and treatment paths must agree on the available stock.
pub(crate) fn checked_items(current: &Observation) -> Result<&[ItemCount]> {
    let items = current
        .pockets
        .as_ref()
        .and_then(|p| p.items.as_deref())
        .ok_or("Unread Items pocket")?;
    if items_unread(current)
        || items.len() > MAX_ITEMS
        || items.iter().enumerate().any(|(i, item)| {
            matches!(item.item, 0 | 255)
                || !(1..=99).contains(&item.count)
                || items[..i].iter().any(|other| other.item == item.item)
        })
    {
        return Err("Invalid or duplicate Items stack".into());
    }
    Ok(items)
}

fn price(seller: &Shop, item: u8) -> Result<u32> {
    let mut listings = seller.items.iter().filter(|entry| entry.0 == item);
    let &(_, price) = listings.next().ok_or("Missing Indigo Mart price")?;
    if price == 0 || listings.next().is_some() {
        return Err("Invalid Indigo Mart price".into());
    }
    Ok(u32::from(price))
}

// A lone trained Grass starter faces both Fire and status threats. Try
// to cover two emergencies without displacing the mandatory supplies.
pub(crate) fn needs_restores(o: &Observation) -> bool {
    let Some((lead, rest)) = o.party.as_deref().and_then(|p| p.split_first()) else {
        return false;
    };
    !lead.egg
        && matches!(lead.species_index, 152..=154)
        && !rest.iter().any(|p| !p.egg && p.level >= 40)
}

pub(crate) fn plan(current: &Observation, shops: &[Shop]) -> Result<(ShoppingTarget, ShopPlan)> {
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
        order.unit_price = price(seller, order.item)?;
    }
    let cash = current.player.as_ref().ok_or("Unread balance")?.money;
    let items = checked_items(current)?;
    let mut expected = plan_purchase(Some(cash), Some(items), None, &target)
        .ok_or("Cannot plan League shopping")?;
    if !expected.shortfall.is_empty() || expected.money_after < FLOOR {
        return Err("Insufficient funds for the requested League stock and reserve".into());
    }

    let slots = items.len() + expected.buys.iter().filter(|b| b.current == 0).count();
    if slots > MAX_ITEMS {
        return Err("No room for League medicine".into());
    }
    let held = items
        .iter()
        .find(|i| i.item == ITEM_FULL_RESTORE)
        .map_or(0, |i| i.count);
    if needs_restores(current) && held < 2 && (slots < MAX_ITEMS || held > 0) {
        let unit_price = price(seller, ITEM_FULL_RESTORE)?;
        let affordable = (expected.money_after - FLOOR) / unit_price;
        let buy = affordable.min(u32::from(2 - held)) as u8;
        if buy > 0 {
            target.orders.push(ItemOrder {
                item: ITEM_FULL_RESTORE,
                name: "FULL RESTORE",
                target_count: held + buy,
                unit_price,
                pocket: PocketKind::Items,
            });
            expected = plan_purchase(Some(cash), Some(items), None, &target)
                .ok_or("Cannot plan League reserves")?;
        }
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
    if after.player.as_ref() != Some(&player) || after.party != before.party {
        return Err("Unexpected Indigo Mart balance, trainer or party".into());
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
        || unread(&obs, "facing")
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
    let unchanged = |o: &Observation| {
        counter(o)
            && o.player == current.player
            && o.party == current.party
            && o.pockets == current.pockets
    };
    if !unchanged(&obs) || !free(&obs) {
        return Err("Cannot confirm position facing Indigo clerk".into());
    }
    for attempt in 0..32 {
        let before = obs.frame;
        obs = walk::tap(driver, if attempt == 0 { A } else { B })?;
        if obs.frame <= before || !unchanged(&obs) {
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
    }) {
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
        testkit::{mon, overworld},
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
    fn restores_only_cover_an_exposed_grass_lead_with_disposable_cash() {
        let mut shop = seller();
        shop.items.push((ITEM_FULL_RESTORE, 3000));
        let shopping = |o: &Observation| plan(o, std::slice::from_ref(&shop)).unwrap().1;
        let mut o = at_center(26_000, vec![]);
        o.party = Some(vec![mon(154, [1, 2], 20), mon(129, [3, 4], 20)]);
        let order = shopping(&o);
        assert_eq!(order.money_after, FLOOR);
        assert_eq!(order.buys.len(), 3);
        assert_eq!(
            (order.buys[2].item, order.buys[2].buy),
            (ITEM_FULL_RESTORE, 2)
        );
        o.player.as_mut().unwrap().money = 25_999;
        assert_eq!(shopping(&o).buys[2].buy, 1);
        o.player.as_mut().unwrap().money = 22_999;
        assert_eq!(shopping(&o).buys.len(), 2);
        o.player.as_mut().unwrap().money = 26_000;
        o.party.as_mut().unwrap()[1].level = 40;
        assert_eq!(shopping(&o).buys.len(), 2);
        o.party.as_mut().unwrap()[1].egg = true;
        assert_eq!(shopping(&o).buys.len(), 3);
        o.party.as_mut().unwrap()[0].species_index = 157;
        assert_eq!(shopping(&o).buys.len(), 2);
    }

    #[test]
    fn restore_top_up_needs_a_slot_or_an_existing_stack() {
        let mut shop = seller();
        shop.items.push((ITEM_FULL_RESTORE, 3000));
        let mut o = at_center(
            30_000,
            (50..68).map(|item| ItemCount { item, count: 1 }).collect(),
        );
        o.party = Some(vec![mon(154, [1, 2], 20)]);
        assert_eq!(
            plan(&o, std::slice::from_ref(&shop)).unwrap().1.buys.len(),
            2
        );
        o.pockets.as_mut().unwrap().items.as_mut().unwrap()[0].item = ITEM_FULL_RESTORE;
        let buy = plan(&o, std::slice::from_ref(&shop))
            .unwrap()
            .1
            .buys
            .pop()
            .unwrap();
        assert_eq!((buy.item, buy.buy), (ITEM_FULL_RESTORE, 1));
        shop.items.push((ITEM_FULL_RESTORE, 3000));
        assert!(plan(&o, &[shop]).is_err());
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
    fn malformed_stock_or_changed_party_cannot_authorize_a_purchase() {
        for item in [0, 255] {
            let o = at_center(25_000, vec![ItemCount { item, count: 1 }]);
            assert!(plan(&o, &[seller()]).is_err());
        }
        let before = at_center(25_000, vec![]);
        for key in [
            "party",
            "party[0].level",
            "player",
            "player.money",
            "location",
            "location.map_group",
            "pockets",
            "pockets.items",
            "pockets.items[0].count",
            "pockets.items.0.item",
            "story_facts.johto_badges",
            "story_facts.indigo_fly_unlocked",
            "menu.cursor_line",
            "travel",
        ] {
            let mut uncertain = before.clone();
            uncertain.unknown.insert(key.into(), "unstable".into());
            assert!(plan(&uncertain, &[seller()]).is_err(), "{key}");
            if key.starts_with("pockets") {
                assert!(checked_items(&uncertain).is_err(), "{key}");
            }
        }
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
        for key in ["player.money", "pockets.items[1].count", "facing"] {
            let mut uncertain = after.clone();
            uncertain.unknown.insert(key.into(), "unstable".into());
            assert!(verified(&before, &uncertain, &order).is_err(), "{key}");
        }
        let mut changed = after.clone();
        changed.party = None;
        assert!(verified(&before, &changed, &order).is_err());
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
