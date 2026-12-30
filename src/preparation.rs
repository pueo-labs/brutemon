//! Read-only Crystal supply and field move recommendations.
//! A route is evidence about static terrain, never authority to send input.
use crate::{
    Result,
    care::{ItemOrder, PocketKind, ShopPlan, ShoppingTarget, plan_purchase},
    crystal_habitats::{Habitats, Method},
    crystal_shops::Shop,
    game::{
        Game,
        crystal_care::*,
        methods::{Rod, species_name},
    },
    observation::{Observation, SCHEMA_VERSION, Scene},
    world::{Capabilities, MapKey, MapNode, TileKind, WorldGraph, WorldStep},
};
use serde::Serialize;
use std::collections::BTreeMap;

mod solo;
pub use solo::SoloNext;
pub mod team;

pub struct Planner {
    graph: WorldGraph,
    shops: Vec<Shop>,
    habitats: Habitats,
}

#[derive(Debug, Serialize)]
pub struct Destination {
    pub map: MapKey,
    pub name: Option<String>,
    /// Reachable tile on the destination map, not a button schedule.
    pub tile: (u8, u8),
    pub transitions: Vec<WorldStep>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Advice {
    SoloMagikarp {
        party_slot: u8,
        nickname: Option<String>,
        level: u8,
        hp: u16,
        max_hp: u16,
        status: u8,
        pp: BTreeMap<&'static str, u8>,
        pp_to_struggle: u8,
        next: SoloNext,
        steps: Vec<&'static str>,
    },
    Team {
        requested: Vec<team::MemberAdvice>,
        party_full: bool,
        targets_met: bool,
    },
    Stocked {
        count: u8,
    },
    Shop {
        destination: Destination,
        clerk: (u8, u8),
        plan: ShopPlan,
    },
    Known {
        party_slot: usize,
    },
    Compatible {
        party_slot: usize,
        machine_owned: Option<bool>,
        free_slot: bool,
    },
    Habitat {
        destination: Destination,
        species: u8,
        name: &'static str,
        method: Method,
        base_level: u8,
        machine_owned: Option<bool>,
        party_full: bool,
        poke_balls: Option<u8>,
    },
    Unreachable,
}

struct Start<'a> {
    node: &'a MapNode,
    tile: (u8, u8),
    caps: Capabilities,
}

fn supply(id: u8) -> Option<(&'static str, PocketKind)> {
    if id == ITEM_POKE_BALL {
        return Some(("POKE BALL", PocketKind::Balls));
    }
    CRYSTAL_HEAL_ITEMS
        .iter()
        .map(|e| (e.item, e.name))
        .chain(CRYSTAL_CURE_ITEMS.iter().map(|e| (e.item, e.name)))
        .find(|(item, _)| *item == id)
        .map(|(_, name)| (name, PocketKind::Items))
}

fn fishing_tile(node: &MapNode, x: u8, y: u8) -> bool {
    matches!(node.tile_at(x, y), Some(TileKind::Floor | TileKind::Grass))
        && [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .any(
                |(dx, dy)| match (x.checked_add_signed(dx), y.checked_add_signed(dy)) {
                    (Some(a), Some(b)) => node.tile_at(a, b) == Some(TileKind::Water),
                    _ => false,
                },
            )
}

impl Planner {
    /// Quote the exact Indigo shopping plan without opening a menu.
    /// A refused quote must preserve the party report and explain why.
    pub fn league(&self, obs: &Observation) -> Result<serde_json::Value> {
        let mut report = crate::league_readiness::with_reserves(obs, self.habitats())?;
        report["shopping"] = match crate::league_shop::plan(obs, self.shops()) {
            Ok((target, plan)) => {
                serde_json::json!({"available":true,"money_floor":target.money_floor,"plan":plan})
            }
            Err(reason) => serde_json::json!({"available":false,"reason":reason.to_string()}),
        };
        Ok(report)
    }

    pub fn graph(&self) -> &WorldGraph {
        &self.graph
    }
    pub fn habitats(&self) -> &Habitats {
        &self.habitats
    }
    pub fn shops(&self) -> &[Shop] {
        &self.shops
    }
    /// The graph verifies the complete image before either table reader runs.
    pub fn from_rom(rom: &[u8]) -> Result<Self> {
        let graph = WorldGraph::from_crystal_rom(rom)?;
        let shops = crate::crystal_shops::read(rom)?;
        let habitats = crate::crystal_habitats::read(rom)?;
        Ok(Self {
            graph,
            shops,
            habitats,
        })
    }

    fn start(&self, obs: &Observation, limits: &Capabilities) -> Result<Start<'_>> {
        if obs.game_id != Game::Crystal.id()
            || obs.schema_version != SCHEMA_VERSION
            || obs.scene != Scene::Overworld
            || obs.battle.is_some()
            || ["battle", "party", "location"]
                .iter()
                .any(|key| obs.unknown.contains_key(*key))
        {
            return Err("Expected a Crystal 1.1 overworld observation".into());
        }
        let loc = obs.location.as_ref().ok_or("Unread location")?;
        let key = MapKey {
            group: loc.map_group.ok_or("Unread map group")?,
            map_id: loc.map_id,
        };
        let node = self.graph.map(key).ok_or("Unknown map")?;
        if node.tile_at(loc.x, loc.y).is_none()
            || loc
                .map
                .as_ref()
                .is_some_and(|name| Some(name) != node.name.as_ref())
        {
            return Err("Inconsistent map or tile".into());
        }
        let party = obs.party.as_ref().ok_or("Unread party")?;
        if party.is_empty()
            || party.len() > 6
            || party
                .iter()
                .any(|m| !m.egg && !(1..=251).contains(&m.species_index))
        {
            return Err("Invalid party".into());
        }
        let knows = |id| party.iter().any(|m| !m.egg && m.moves.ids.contains(&id));
        let facts = obs.story_facts.as_ref();
        let mut caps = limits.clone();
        caps.johto_badges = facts.and_then(|s| s.johto_badges).unwrap_or(0);
        caps.kanto_badges = facts.and_then(|s| s.kanto_badges).unwrap_or(0);
        caps.require_badges = true;
        caps.cut = knows(MOVE_CUT);
        caps.strength = knows(MOVE_STRENGTH);
        caps.surf = knows(MOVE_SURF);
        caps.whirlpool = caps.can_surf() && knows(MOVE_WHIRLPOOL);
        caps.waterfall = caps.can_surf() && knows(MOVE_WATERFALL);
        match node.tile_at(loc.x, loc.y) {
            Some(TileKind::Wall | TileKind::Pit) => return Err("Invalid starting tile".into()),
            Some(TileKind::Water) if !caps.can_surf() => return Err("Surf unavailable".into()),
            _ => (),
        }
        Ok(Start {
            node,
            tile: (loc.x, loc.y),
            caps,
        })
    }

    /// Inspect the observed party on a validated overworld tile.
    pub fn level_budget(
        &self,
        obs: &Observation,
        projected_xp: Option<u32>,
    ) -> Result<serde_json::Value> {
        self.start(obs, &Capabilities::none())?;
        crate::level_budget::assess(obs, &self.habitats, projected_xp)
    }

    fn nearest(
        &self,
        start: &Start<'_>,
        goal: impl Fn(&MapNode, u8, u8) -> bool,
    ) -> Option<Destination> {
        let ((map, x, y), transitions) =
            self.graph
                .find_tile(start.node, Some(start.tile), None, &start.caps, goal)?;
        Some(Destination {
            map,
            name: self.graph.map(map)?.name.clone(),
            tile: (x, y),
            transitions,
        })
    }

    /// Find the nearest known seller for one stack, using its ROM price.
    /// Only blocked maps, warps and edges are inherited from limits.
    pub fn restock(
        &self,
        obs: &Observation,
        limits: &Capabilities,
        item: u8,
        count: u8,
        money_floor: u32,
    ) -> Result<Advice> {
        let start = self.start(obs, limits)?;
        let (name, pocket) = supply(item).ok_or("Expected a healing item, cure or Poke Ball")?;
        if !(1..=99).contains(&count) {
            return Err("Stock target must be 1 through 99".into());
        }
        let bag = obs.pockets.as_ref().ok_or("Unread pockets")?;
        let have = match pocket {
            PocketKind::Items => bag.item_count(item),
            PocketKind::Balls => bag.ball_count(item),
        }
        .ok_or("Unread stock")?;
        if have >= count {
            return Ok(Advice::Stocked { count: have });
        }
        let money = obs.player.as_ref().ok_or("Unread money")?.money;
        let mut sellers = BTreeMap::new();
        for shop in &self.shops {
            if !shop.available(obs.story_facts.as_ref()) {
                continue;
            }
            if let Some(&(_, price)) = shop.items.iter().find(|&&(i, p)| i == item && p > 0) {
                sellers.entry(shop.map).or_insert((shop.clerk, price));
            }
        }
        let Some(destination) = self.nearest(&start, |map, _, _| sellers.contains_key(&map.key))
        else {
            return Ok(Advice::Unreachable);
        };
        let (clerk, price) = sellers[&destination.map];
        let target = ShoppingTarget {
            money_floor,
            orders: vec![ItemOrder {
                item,
                name,
                target_count: count,
                unit_price: price.into(),
                pocket,
            }],
        };
        let plan = plan_purchase(
            Some(money),
            bag.items.as_deref(),
            bag.balls.as_deref(),
            &target,
        )
        .ok_or("Cannot verify purchase")?;
        Ok(Advice::Shop {
            destination,
            clerk,
            plan,
        })
    }

    /// Prefer a current user, then a compatible non-egg with space. A full
    /// moveset is reported for review and never authorizes forgetting a move.
    pub fn field_move(&self, obs: &Observation, limits: &Capabilities, id: u8) -> Result<Advice> {
        let start = self.start(obs, limits)?;
        let machine = self.habitats.hm_slot(id).ok_or("Expected an HM move")?;
        let party = obs.party.as_ref().ok_or("Unread party")?;
        if let Some(slot) = party
            .iter()
            .position(|m| !m.egg && m.moves.ids.contains(&id))
        {
            return Ok(Advice::Known {
                party_slot: slot + 1,
            });
        }
        let bag = obs.pockets.as_ref();
        let machine_owned = bag.and_then(|b| b.tm_hm_count(machine)).map(|n| n > 0);
        if let Some((slot, m)) = party
            .iter()
            .enumerate()
            .filter(|(_, m)| !m.egg && self.habitats.can_learn(m.species_index, id) == Some(true))
            .min_by_key(|(_, m)| !m.moves.ids.contains(&0))
        {
            return Ok(Advice::Compatible {
                party_slot: slot + 1,
                machine_owned,
                free_slot: m.moves.ids.contains(&0),
            });
        }
        self.habitat(obs, &start, machine_owned, |species| {
            self.habitats.can_learn(species, id) == Some(true)
        })
    }

    fn habitat(
        &self,
        obs: &Observation,
        start: &Start<'_>,
        machine_owned: Option<bool>,
        accepts: impl Fn(u8) -> bool,
    ) -> Result<Advice> {
        let party = obs.party.as_ref().ok_or("Unread party")?;
        let bag = obs.pockets.as_ref();
        let time = obs.time_of_day.ok_or("Unread time of day")?;
        let has_rod = |rod| {
            bag.and_then(|b| b.key_items.as_ref())
                .is_some_and(|keys| keys.iter().any(|&k| Rod::from_item(k) == Some(rod)))
        };
        let mut targets = BTreeMap::new();
        for e in self.habitats.encounters(time) {
            let usable = match e.method {
                Method::Grass => true,
                Method::Surf => start.caps.can_surf(),
                Method::OldRod => has_rod(Rod::Old),
                Method::GoodRod => has_rod(Rod::Good),
                Method::SuperRod => has_rod(Rod::Super),
            };
            if usable && accepts(e.species) {
                targets.entry(e.map).or_insert_with(Vec::new).push(e);
            }
        }
        let candidate = |node: &MapNode, x, y| {
            let rows = targets.get(&node.key)?;
            rows.iter()
                .filter(|e| match e.method {
                    Method::Grass => {
                        node.tile_at(x, y) == Some(TileKind::Grass)
                            || (node.environment == 4
                                && node.tile_at(x, y) == Some(TileKind::Floor))
                    }
                    Method::Surf => node.tile_at(x, y) == Some(TileKind::Water),
                    _ => fishing_tile(node, x, y),
                })
                .max_by_key(|e| e.weight)
                .copied()
        };
        let Some(destination) = self.nearest(start, |n, x, y| candidate(n, x, y).is_some()) else {
            return Ok(Advice::Unreachable);
        };
        let (x, y) = destination.tile;
        let e = candidate(self.graph.map(destination.map).ok_or("Missing map")?, x, y)
            .ok_or("Missing encounter")?;
        Ok(Advice::Habitat {
            destination,
            species: e.species,
            name: species_name(e.species),
            method: e.method,
            base_level: e.level,
            party_full: party.len() == 6,
            machine_owned,
            poke_balls: bag.and_then(|b| b.ball_count(ITEM_POKE_BALL)),
        })
    }
}

pub fn supply_id(name: &str) -> Option<u8> {
    let normalize = |s: &str| {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_uppercase())
            .collect::<String>()
    };
    let needle = normalize(name);
    (1..=255).find(|&id| supply(id).is_some_and(|(label, _)| normalize(label) == needle))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        crystal_habitats::Encounter,
        observation::{Location, Player, TimeOfDay},
        story::Pockets,
        testkit::{mon, overworld},
    };
    const MAP: MapKey = MapKey::new(1, 1);

    #[test]
    fn league_quote_requires_current_money_and_items_but_keeps_party_advice() {
        use crate::observation::{ItemCount, Travel};
        let (mut p, mut obs) = sample(Method::Grass);
        let mut seller = Shop::unconditional(
            MapKey::new(16, 2),
            vec![(ITEM_HYPER_POTION, 1200), (ITEM_FULL_HEAL, 600)],
        );
        seller.clerk = (11, 7);
        p.shops = vec![seller];
        let loc = obs.location.as_mut().unwrap();
        loc.map_group = Some(16);
        loc.map_id = 2;
        obs.travel = Some(Travel::OnFoot);
        obs.story_facts = Some(crate::story::StoryFacts {
            johto_badges: Some(255),
            indigo_fly_unlocked: Some(true),
            ..Default::default()
        });
        obs.player.as_mut().unwrap().money = 25_000;
        obs.pockets.as_mut().unwrap().items = Some(vec![ItemCount {
            item: ITEM_FULL_HEAL,
            count: 1,
        }]);
        let baseline = p.league(&obs).unwrap();
        assert_eq!(baseline["shopping"]["available"], true);
        for (key, available, stock_known) in [
            ("player.money", false, true),
            ("pockets.items[0].count", false, false),
            ("pockets.tm_hms[0].count", true, true),
        ] {
            let mut uncertain = obs.clone();
            uncertain.unknown.insert(key.into(), "unread".into());
            let report = p.league(&uncertain).unwrap();
            assert_eq!(report["party"], baseline["party"], "{key}");
            assert_eq!(!report["supplies"].is_null(), stock_known, "{key}");
            assert_eq!(report["shopping"]["available"], available, "{key}");
            assert_eq!(report["shopping"]["plan"].is_object(), available, "{key}");
        }
    }

    #[test]
    fn solo_replans_when_the_party_or_supplies_change() {
        use crate::observation::ItemCount;
        let (p, mut obs) = sample(Method::Grass);
        let mut fish = mon(129, [0; 2], 20);
        fish.species = Some("Magikarp".into());
        fish.level = 10;
        fish.moves.ids = [150, 0, 0, 0];
        fish.moves.pp = [40, 0, 0, 0];
        obs.party.as_mut().unwrap().push(fish);
        let plan = |o: &Observation, slot| {
            serde_json::to_value(p.solo_magikarp(o, slot).unwrap()).unwrap()["next"].clone()
        };
        assert_eq!(plan(&obs, 2)["action"], "change_lead");
        obs.party.as_mut().unwrap().swap(0, 1);
        assert!(p.solo_magikarp(&obs, 2).is_err());
        assert_eq!(plan(&obs, 1)["action"], "find_splash_opponent");
        obs.party.as_mut().unwrap()[0].moves.pp[0] = 0;
        assert_eq!(plan(&obs, 1)["action"], "assess_recoil");
        obs.party.as_mut().unwrap()[0].hp = 10;
        assert_eq!(plan(&obs, 1)["action"], "seek_healing");
        obs.pockets.as_mut().unwrap().items = None;
        assert_eq!(plan(&obs, 1)["action"], "inspect_items");
        obs.pockets.as_mut().unwrap().items = Some(
            [
                ITEM_FULL_RESTORE,
                ITEM_HYPER_POTION,
                ITEM_POTION,
                ITEM_ANTIDOTE,
            ]
            .map(|item| ItemCount { item, count: 2 })
            .to_vec(),
        );
        assert_eq!(
            plan(&obs, 1),
            serde_json::json!({"action":"consider_medicine","item":"POTION","count":2})
        );
        obs.party.as_mut().unwrap()[0].status = 8;
        assert_eq!(plan(&obs, 1)["item"], "ANTIDOTE");
        obs.unknown
            .insert("pockets.items".into(), "changing".into());
        assert_eq!(plan(&obs, 1)["action"], "inspect_items");
        obs.party.as_mut().unwrap()[0].status = 0xff;
        assert_eq!(plan(&obs, 1)["action"], "inspect_status");
        obs.party.as_mut().unwrap()[0].hp = 0;
        assert_eq!(plan(&obs, 1)["action"], "seek_revival");
        obs.unknown.insert("party".into(), "changing".into());
        assert!(p.solo_magikarp(&obs, 1).is_err());
        obs.unknown.clear();
        let fish = &mut obs.party.as_mut().unwrap()[0];
        fish.status = 0;
        fish.hp = 3;
        fish.level = 30;
        fish.moves.ids[1] = 175;
        fish.moves.pp[1] = 1;
        assert_eq!(plan(&obs, 1)["action"], "assess_matchup");
    }

    #[test]
    fn solo_counts_current_pp_and_rejects_ambiguous_or_impossible_moves() {
        let (p, mut o) = sample(Method::Grass);
        assert!(p.solo_magikarp(&o, 1).is_err());
        let mut fish = mon(129, [0; 2], 10);
        fish.species = Some("Magikarp".into());
        fish.level = 30;
        fish.moves.ids = [150, 33, 175, 0];
        fish.moves.pp = [0xc0 | 61, 2, 3, 0];
        let mut plan = |fish| {
            o.party = Some(vec![fish]);
            p.solo_magikarp(&o, 1)
        };
        assert!(matches!(
            plan(fish.clone()),
            Ok(Advice::SoloMagikarp {
                pp_to_struggle: 66,
                ..
            })
        ));
        // Native observations have already stripped both PP Up bits.
        fish.moves.pp = [61, 56, 24, 0];
        assert!(matches!(
            plan(fish.clone()),
            Ok(Advice::SoloMagikarp {
                pp_to_struggle: 141,
                ..
            })
        ));
        for bad in [
            [62, 0, 0, 0],
            [0, 57, 0, 0],
            [0, 0, 25, 0],
            [0x40 | 48, 0, 0, 0],
        ] {
            fish.moves.pp = bad;
            assert!(plan(fish.clone()).is_err());
        }
        fish.moves.pp = [0xc0, 0, 0, 0];
        assert!(matches!(
            plan(fish.clone()),
            Ok(Advice::SoloMagikarp {
                pp_to_struggle: 0,
                ..
            })
        ));
        fish.moves.pp[0] = 62 | 0xc0;
        assert!(plan(fish.clone()).is_err());
        fish.moves.pp[0] = 0;
        fish.level = 29;
        assert!(plan(fish.clone()).is_err());
        fish.level = 30;
        fish.moves.ids[1] = 150;
        assert!(plan(fish.clone()).is_err());
        fish.moves.ids[1] = 0;
        assert!(plan(fish.clone()).is_err());
        fish.moves.ids[1] = 33;
        fish.egg = true;
        assert!(plan(fish).is_err());
    }
    #[test]
    fn roster_search_uses_party_evidence_and_the_current_habitat() {
        let (p, mut o) = sample(Method::Grass);
        let plan = |o: &Observation| {
            p.team(o,&Capabilities::none(),team::Roster::parse(br#"[{"species":"Pidgey","level":10,"target":"any","nickname":"SKY"},{"species":"Krabby","level":10,"target":"any"}]"#).unwrap()).map(|r|serde_json::to_value(r).unwrap())
        };
        let r = plan(&o).unwrap();
        assert_eq!(r["targets_met"], false);
        assert_eq!(
            r["requested"][0]["needs"],
            serde_json::json!(["check_nickname", "train"])
        );
        assert_eq!(r["requested"][0]["levels_needed"], 7);
        assert_eq!(r["requested"][1]["wild_search"]["species"], 98);
        assert_eq!(r["requested"][1]["wild_search"]["result"], "habitat");
        o.time_of_day = None;
        assert!(plan(&o).is_err());
        let party = o.party.as_mut().unwrap();
        party[0].level = 10;
        party[0].nickname = Some("SKY".into());
        party.push(mon(98, [0; 2], 10));
        party[1].level = 15;
        assert_eq!(plan(&o).unwrap()["targets_met"], true);
        o.party.as_mut().unwrap()[0].dvs.hp = 14;
        assert!(plan(&o).is_err());
    }

    fn sample(method: Method) -> (Planner, Observation) {
        let mut obs = overworld(vec![mon(16, [0; 2], 10)], 0);
        obs.game_id = Game::Crystal.id().into();
        obs.time_of_day = Some(TimeOfDay::Day);
        obs.location = Some(Location {
            map_group: Some(1),
            map_id: 1,
            map: None,
            x: 0,
            y: 0,
        });
        obs.player = Some(Player {
            name: String::new(),
            trainer_id: 0,
            money: 1050,
            badges: 0,
        });
        obs.pockets = Some(Pockets {
            items: Some(vec![]),
            balls: Some(vec![]),
            ..Default::default()
        });
        let mut collisions = vec![0; 16];
        collisions[1] = 0x18;
        collisions[4] = 0x21;
        let graph = WorldGraph::from_nodes(vec![MapNode {
            key: MAP,
            name: None,
            width_blocks: 2,
            height_blocks: 2,
            border_block: 0,
            tileset: 0,
            environment: 1,
            landmark: 0,
            connections: vec![],
            warps: vec![],
            collisions,
        }])
        .unwrap();
        let shops = vec![Shop::unconditional(MAP, vec![(ITEM_POTION, 275)])];
        let habitats = Habitats::synthetic(
            vec![Encounter {
                map: MAP,
                method,
                species: 98,
                level: 10,
                weight: 25,
            }],
            &[98],
        );
        (
            Planner {
                graph,
                shops,
                habitats,
            },
            obs,
        )
    }
    #[test]
    fn prices_and_limits() {
        let (p, mut o) = sample(Method::Grass);
        let mut caps = Capabilities::none();
        assert_eq!(supply_id("poke-ball"), Some(ITEM_POKE_BALL));
        let buy = |o: &Observation, c: &Capabilities| p.restock(o, c, ITEM_POTION, 4, 500);
        let Advice::Shop { plan, .. } = buy(&o, &caps).unwrap() else {
            panic!()
        };
        assert_eq!(plan.spent, 550);
        assert_eq!(plan.shortfall, vec![(ITEM_POTION, 2)]);
        caps.blocked_maps.insert(MAP);
        assert!(matches!(buy(&o, &caps), Ok(Advice::Unreachable)));
        o.pockets = None;
        assert!(buy(&o, &caps).is_err());
    }
    #[test]
    fn never_require_the_missing_move_to_find_its_user() {
        for method in [Method::Surf, Method::OldRod, Method::Grass] {
            let (p, mut o) = sample(method);
            let surf = |o: &Observation| p.field_move(o, &Capabilities::all(), MOVE_SURF).unwrap();
            if method == Method::Grass {
                assert!(matches!(
                    surf(&o),
                    Advice::Habitat {
                        species: 98,
                        destination: Destination { tile: (1, 0), .. },
                        ..
                    }
                ))
            } else {
                assert!(matches!(surf(&o), Advice::Unreachable))
            }
            let mut egg = mon(98, [0; 2], 10);
            egg.egg = true;
            egg.moves.ids[0] = MOVE_SURF;
            o.party.as_mut().unwrap().extend([egg, mon(98, [0; 2], 10)]);
            assert!(matches!(
                surf(&o),
                Advice::Compatible {
                    party_slot: 3,
                    free_slot: true,
                    machine_owned: None
                }
            ));
            o.party.as_mut().unwrap()[2].moves.ids[0] = MOVE_SURF;
            assert!(matches!(surf(&o), Advice::Known { party_slot: 3 }));
        }
    }
    #[test]
    fn refuse_uncertain_state() {
        assert!(Planner::from_rom(&[]).is_err());
        let (p, mut o) = sample(Method::Grass);
        o.unknown.insert("battle".into(), "unstable".into());
        assert!(p.field_move(&o, &Capabilities::none(), MOVE_SURF).is_err());
    }
}
