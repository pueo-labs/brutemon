//! C23 preparation in Blackthorn City. Use an open slot or fish with the
//! registered Old Rod. Never delete a party move to make room for Waterfall.
use crate::{
    Result,
    care::verify_caught_species,
    crystal_habitats::{Habitats, Method},
    den,
    game::{crystal_care::MOVE_WATERFALL, gen2_shiny},
    hunt::{self, CatchEnd, Target},
    observation::{Bag, Observation, Pokemon, Travel},
    olivine::{find_move_knower, machine_learners, teach_hm},
    rod::{OLD_ROD, face_water},
    routine::Driver,
    world::MapKey,
};

const CITY: MapKey = MapKey::new(5, 10);
const HM07: u8 = 57;
const POLIWAG: u8 = 60;

fn party_in_city(obs: &Observation) -> Result<&[Pokemon]> {
    if !den::verified(obs, CITY, true)
        || obs.travel != Some(Travel::OnFoot)
        || obs.menu.is_some()
        || obs.pockets.as_ref().and_then(|p| p.tm_hm_count(HM07)) != Some(1)
        || obs
            .story_facts
            .as_ref()
            .and_then(|f| f.flag("got_hm07_waterfall"))
            != Some(true)
    {
        return Err("Waterfall preparation requires Blackthorn City, HM07 and Rising Badge".into());
    }
    obs.party
        .as_deref()
        .filter(|p| (1..=6).contains(&p.len()))
        .ok_or_else(|| "Unread Waterfall party".into())
}

// The catch routine uses the selected ball, so exclude pockets containing
// special balls even when the first stack is ordinary.
fn supplies(bag: &Bag) -> bool {
    bag.has_key_item(OLD_ROD)
        && !bag.balls.is_empty()
        && bag
            .balls
            .iter()
            .all(|s| matches!(s.item, 4 | 5) && s.count > 0)
}

fn fish(
    driver: &mut impl Driver,
    habitats: &Habitats,
    current: &Observation,
) -> Result<Observation> {
    let before = party_in_city(current)?;
    if before.len() == 6
        || before[0].hp == 0
        || current.registered_item != Some(OLD_ROD)
        || !current.bag.as_ref().is_some_and(supplies)
    {
        return Err(
            "Need party space, a healthy lead, registered Old Rod and only Poke or Great Balls"
                .into(),
        );
    }
    let time = current.time_of_day.ok_or("Unread Blackthorn time")?;
    if !habitats.encounters(time).any(|e| {
        e.map == CITY && e.method == Method::OldRod && e.species == POLIWAG && e.level == 10
    }) || habitats.can_learn(POLIWAG, MOVE_WATERFALL) != Some(true)
    {
        return Err("Cannot verify Blackthorn Waterfall learner".into());
    }
    let shore = face_water(driver, CITY.to_walk_key())?;
    if shore.frame <= current.frame
        || party_in_city(&shore)? != before
        || shore.registered_item != Some(OLD_ROD)
        || shore.bag != current.bag
    {
        return Err("Lost Blackthorn fishing prerequisites".into());
    }
    let played = hunt::play(
        driver,
        hunt::Method::Fishing {
            map: "BLACKTHORN_CITY",
        },
        Target::Species(POLIWAG),
        120_000,
    )?;
    if played.stop != "match" {
        return Err(format!(
            "Blackthorn fishing stopped after {} casts: {}",
            played.tries, played.stop
        )
        .into());
    }
    let reading = played.reading.ok_or("Missing Poliwag reading")?;
    if reading.species_index != Some(POLIWAG) || reading.dvs.as_ref().map(gen2_shiny) != Some(false)
    {
        return Err("Unexpected, shiny or unread Waterfall encounter".into());
    }
    let (caught, result) = hunt::catch(driver, reading, 80_000)?;
    if result.end != CatchEnd::Caught
        || result.thrown == 0
        || caught.frame <= shore.frame
        || verify_caught_species(before, &caught, POLIWAG, Some(10)) != Some(true)
        || !party_in_city(&caught)?
            .get(before.len())
            .is_some_and(|m| m.species_index == POLIWAG && Some(m.dvs) == reading.dvs && !m.egg)
    {
        return Err(format!("Waterfall catch not confirmed: {:?}", result.end).into());
    }
    Ok(caught)
}

fn learner(party: &[Pokemon], allowed: &[u8]) -> Option<usize> {
    party
        .iter()
        .enumerate()
        .filter(|(_, m)| !m.egg && allowed.contains(&m.species_index) && m.moves.ids.contains(&0))
        .min_by_key(|(i, _)| *i == 0)
        .map(|(i, _)| i)
}

pub(crate) fn prepare(
    driver: &mut impl Driver,
    habitats: &Habitats,
    current: &Observation,
) -> Result<Observation> {
    let party = party_in_city(current)?;
    let allowed = machine_learners(habitats, MOVE_WATERFALL, HM07)?;
    if let Some(slot) = find_move_knower(current, MOVE_WATERFALL) {
        if !allowed.contains(&party[slot].species_index) {
            return Err("Unexpected Waterfall user".into());
        }
        return Ok(current.clone());
    }
    let caught;
    let ready = if learner(party, &allowed).is_some() {
        current
    } else {
        caught = fish(driver, habitats, current)?;
        &caught
    };
    let before = party_in_city(ready)?;
    let slot = learner(before, &allowed).ok_or("No open Waterfall move slot")?;
    let taught = teach_hm(
        driver,
        slot,
        "WATERFALL",
        MOVE_WATERFALL,
        HM07,
        &allowed,
        Some(ready),
    )?;
    let after = party_in_city(&taught)?;
    let mut expected = before[slot].moves.ids;
    let free = expected
        .iter_mut()
        .find(|id| **id == 0)
        .ok_or("Missing free Waterfall slot")?;
    *free = MOVE_WATERFALL;
    if taught.frame <= ready.frame
        || find_move_knower(&taught, MOVE_WATERFALL) != Some(slot)
        || before.len() != after.len()
        || before.iter().zip(after).enumerate().any(|(i, (a, b))| {
            a.species_index != b.species_index
                || a.dvs != b.dvs
                || a.egg != b.egg
                || b.moves.ids != if i == slot { expected } else { a.moves.ids }
        })
    {
        return Err("Could not verify Waterfall without overwriting moves".into());
    }
    Ok(taught)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        observation::ItemCount,
        testkit::{mon, overworld},
    };

    #[test]
    fn fishing_excludes_special_balls_even_in_mixed_pockets() {
        let mut bag = Bag {
            key_items: vec![OLD_ROD],
            balls: vec![],
        };
        assert!(!supplies(&bag));
        bag.balls.push(ItemCount { item: 4, count: 3 });
        assert!(supplies(&bag));
        bag.balls.push(ItemCount { item: 1, count: 1 });
        assert!(!supplies(&bag));
    }

    #[test]
    fn waterfall_prefers_helpers_and_skips_eggs_full_moves_and_incompatible_species() {
        let mut team = vec![
            mon(160, [0; 2], 20),
            mon(98, [0; 2], 10),
            mon(POLIWAG, [0; 2], 10),
        ];
        let allowed = [160, POLIWAG];
        assert_eq!(learner(&team, &allowed), Some(2));
        team[2].egg = true;
        assert_eq!(learner(&team, &allowed), Some(0));
        team[0].moves.ids = [1, 2, 3, 4];
        assert_eq!(learner(&team, &allowed), None);
    }

    fn recipient() -> Observation {
        let mut obs = overworld(vec![mon(POLIWAG, [0; 2], 20)], 0);
        obs.game_id = crate::game::Game::Crystal.id().into();
        obs.travel = Some(Travel::OnFoot);
        obs.pockets = Some(crate::story::Pockets {
            tm_hms: Some(vec![ItemCount {
                item: HM07,
                count: 1,
            }]),
            ..Default::default()
        });
        obs
    }

    fn refuses(expected: &Observation, driver: &mut crate::testkit::Script) {
        assert!(
            teach_hm(
                driver,
                0,
                "WATERFALL",
                MOVE_WATERFALL,
                HM07,
                &[POLIWAG, 61],
                Some(expected)
            )
            .is_err()
        );
    }

    #[test]
    fn stale_swapped_or_full_recipients_stop_before_opening_the_pack() {
        let expected = recipient();
        for change in [
            |o: &mut Observation| o.frame = 0,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].species_index = 61,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].dvs.attack = 3,
            |o: &mut Observation| o.party.as_mut().unwrap()[0].moves.ids = [1, 2, 3, 4],
        ] {
            let mut fresh = expected.clone();
            fresh.frame = 1;
            change(&mut fresh);
            let mut driver = crate::testkit::Script::new([], fresh);
            refuses(&expected, &mut driver);
            assert!(driver.presses.is_empty());
        }
        let mut full = recipient();
        full.party.as_mut().unwrap()[0].moves.ids = [1, 2, 3, 4];
        let mut fresh = full.clone();
        fresh.frame = 1;
        let mut driver = crate::testkit::Script::new([], fresh);
        refuses(&full, &mut driver);
        assert!(driver.presses.is_empty());
    }

    #[test]
    fn replacement_prompts_stop_without_confirmation() {
        for prompt in ["make room for WATERFALL?", "Which move"] {
            let expected = recipient();
            let mut fresh = expected.clone();
            fresh.frame = 1;
            let mut menu = fresh.clone();
            menu.frame = 2;
            let cursor_line = "\u{25b6}YES".to_string();
            menu.screen_text = Some(vec![prompt.into(), cursor_line.clone()]);
            menu.menu = Some(crate::observation::Menu {
                cursor_line,
                current_item: 1,
                max_item: 2,
            });
            menu.scene = crate::observation::Scene::Scripted;
            let mut driver = crate::testkit::Script::new([fresh], menu);
            refuses(&expected, &mut driver);
            assert_eq!(driver.presses, vec![crate::routine::START]);
        }
    }
}
