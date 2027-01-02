//! Private Gen 1 pilot. Every run starts a new cartridge in its own temporary
//! session. Only ordinary inputs advance it. Verify the result from published
//! SRAM in a second fresh session without checkpoints or native state.
use pokebrute::{
    Result,
    client::Client,
    game::{
        Game,
        observe::{self, Snapshot},
    },
    grind,
    journey::{self, Fled, Walked, Wild},
    observation::{BattleKind, Observation, Scene},
    protocol::Segment,
    routine::{self, A, B, DOWN, Driver, UP, WorkerDriver},
    search, session,
    walk::{self, Goal},
};
use std::{
    env,
    path::{Path, PathBuf},
};
#[path = "support/scratch.rs"]
mod scratch;
#[path = "support/pewter_yellow.rs"]
mod yellow;
const PARCEL: u8 = 0x46;
const CITY: u8 = journey::VIRIDIAN_CITY;
const MART: u8 = 42;
const PALLET: u8 = routine::PALLET_TOWN;
const LAB: u8 = routine::OAKS_LAB;
const ROUTE_TWO: u8 = 13;
const SOUTH_GATE: u8 = 50;
const FOREST: u8 = 51;
const NORTH_GATE: u8 = 47;
const PEWTER: u8 = 2;
const GYM: u8 = 54;
const CENTER: u8 = 58;

fn backend() -> PathBuf {
    env::var_os("POKEBRUTE_BACKEND")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(if cfg!(windows) {
                    "build/native/Release"
                } else {
                    "build/native"
                })
                .join(format!(
                    "{}pokebrute_runtime{}",
                    env::consts::DLL_PREFIX,
                    env::consts::DLL_SUFFIX
                ))
        })
}

fn here(o: &Observation, map: u8) -> bool {
    o.scene == Scene::Overworld && routine::position(o).is_some_and(|p| p.0 == map)
}
fn check_map(d: &mut WorkerDriver<'_>, map: u8) -> Result<Observation> {
    let o = routine::settle(d, 1000)?;
    if !here(&o, map) {
        return Err(format!(
            "Expected overworld map {map}, got {:?} at {:?}",
            o.scene,
            routine::position(&o)
        )
        .into());
    }
    Ok(o)
}

// Use the same Gen 1 bag layout as game/observe.rs. The public Bag exposes
// balls only. Read this one item independently in two fresh settled samples.
fn parcel_in(bag: &[u8]) -> Option<bool> {
    let n = usize::from(*bag.first()?);
    if n > 20 || bag.get(1 + 2 * n) != Some(&255) {
        return None;
    }
    let mut seen = [false; 256];
    for &[item, count] in bag[1..1 + 2 * n].as_chunks::<2>().0 {
        if matches!(item, 0 | 255) || !(1..=99).contains(&count) {
            return None;
        }
        if seen[usize::from(item)] || (item == PARCEL && count != 1) {
            return None;
        }
        seen[usize::from(item)] = true;
    }
    Some(seen[usize::from(PARCEL)])
}
fn check_parcel(d: &mut WorkerDriver<'_>, map: u8, expected: bool) -> Result<()> {
    for _ in 0..2 {
        check_map(d, map)?;
        let raw = Snapshot::new(d.memory().to_vec())?;
        let snapshot = if d.game.red_or_blue() {
            observe::from_red_blue(&raw)
        } else {
            raw
        };
        if parcel_in(snapshot.slice(0xd31c, 42)) != Some(expected) {
            return Err("Parcel state not confirmed".into());
        }
    }
    Ok(())
}

fn walked(w: Walked) -> Result<Observation> {
    match w {
        Walked::Arrived(o) => Ok(o),
        Walked::HandedBack(why, _) => Err(why.reason().to_string().into()),
    }
}
fn visit_city(d: &mut WorkerDriver<'_>) -> Result<()> {
    let o = walked(journey::to_viridian(d, Wild::Flee)?)?;
    if !here(&o, CITY) {
        return Err("No free control in Viridian".into());
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Arrived,
    Won,
    Lost,
    Poison,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Travel,
    FirstTrainer,
    Recovery(Stop),
    OneTrainer,
}

fn walk_to(d: &mut WorkerDriver<'_>, map: u8, goal: Goal, to: u8) -> Result<()> {
    assert_eq!(leg(d, map, goal, to, Purpose::Travel)?, Stop::Arrived);
    Ok(())
}
fn leg(d: &mut WorkerDriver<'_>, map: u8, goal: Goal, to: u8, purpose: Purpose) -> Result<Stop> {
    let mut won = false;
    let stop = d.frames() + 60000;
    for _ in 0..80 {
        if d.frames() >= stop {
            break;
        }
        let mut o = walk::walk(d, (None, map), goal, &[], 9000)?;
        let on = routine::position(&o);
        if on.is_some_and(|p| p.0 != map) {
            if purpose == Purpose::Recovery(Stop::Poison) && on == Some((CITY, 23, 26)) {
                return Ok(Stop::Poison);
            }
            if map == to {
                return Err("Unexpected map transition".into());
            }
            check_map(d, to)?;
            return Ok(Stop::Arrived);
        }
        match o.scene {
            Scene::Battle => {
                // Battle setup can briefly go unread. Wait through unknowns and
                // advance only opening text, never select an action without a record.
                for _ in 0..80 {
                    match o.scene {
                        Scene::Battle if o.battle.is_some() => break,
                        Scene::Battle => o = walk::tap(d, B)?,
                        Scene::Unknown | Scene::Scripted => o = walk::tap(d, 0)?,
                        _ => break,
                    }
                }
                if o.scene != Scene::Battle {
                    if matches!(o.scene, Scene::TextOrMenu | Scene::Overworld)
                        && routine::position(&o).is_some_and(|p| p.0 == map)
                    {
                        continue;
                    }
                    return Err(format!("Unstable battle on {map} {:?}", o.scene).into());
                }
                match o.battle.as_ref().ok_or("Unread battle")?.kind {
                    BattleKind::Wild => {
                        if !matches!(journey::flee(d, 9000)?.1, Fled::Away) {
                            return Err("Could not escape".into());
                        }
                    }
                    BattleKind::Trainer if purpose != Purpose::Travel && !won => {
                        if purpose == Purpose::Recovery(Stop::Poison) {
                            return Err("Unexpected battle before poison recovery".into());
                        }
                        let loss = purpose == Purpose::Recovery(Stop::Lost);
                        let (after, outcome) = routine::fight_with(
                            d,
                            20000,
                            routine::Returns {
                                on_faint: !loss,
                                on_new_move: true,
                            },
                        )?;
                        if loss && matches!(outcome, routine::BattleOutcome::Lost) {
                            return Ok(Stop::Lost);
                        }
                        if !matches!(outcome, routine::BattleOutcome::Won) || !here(&after, map) {
                            return Err(format!("Trainer stopped with {outcome:?}").into());
                        }
                        if purpose == Purpose::FirstTrainer {
                            return Ok(Stop::Won);
                        }
                        won = true;
                    }
                    _ => return Err("Unexpected trainer".into()),
                }
            }
            Scene::Overworld => {
                if purpose != Purpose::Travel && !won {
                    return Err("Reached destination without confirming a trainer".into());
                }
                if let Goal::Tile(x, y) = goal
                    && on == Some((map, x, y))
                {
                    return Ok(Stop::Arrived);
                }
                return Err("Unconfirmed walk destination".into());
            }
            Scene::TextOrMenu => {
                walk::tap(d, B)?;
            }
            Scene::Scripted => {
                walk::tap(d, 0)?;
            }
            _ => return Err("Unread walk state".into()),
        }
    }
    Err("Walk budget exceeded".into())
}
fn tile(d: &mut WorkerDriver<'_>, map: u8, x: u8, y: u8) -> Result<()> {
    walk_to(d, map, Goal::Tile(x, y), map)
}
fn door(d: &mut WorkerDriver<'_>, from: u8, to: u8, direction: u8) -> Result<()> {
    check_map(d, from)?;
    for _ in 0..5 {
        let o = walk::tap(d, direction)?;
        if let Some((current, _, _)) = routine::position(&o) {
            if current == to {
                return Ok(());
            }
            if current != from {
                return Err("Entered the wrong map".into());
            }
        }
        if o.scene == Scene::Battle {
            return Err("Unexpected battle at door".into());
        }
    }
    Err("Expected door not reached".into())
}

fn dialogue(d: &mut WorkerDriver<'_>, map: u8, x: u8, y: u8) -> Result<()> {
    for _ in 0..320 {
        let o = walk::tap(d, B)?;
        if o.scene == Scene::Battle || routine::position(&o).is_some_and(|p| p.0 != map) {
            return Err("Unexpected dialogue state".into());
        }
        if here(&o, map) && routine::position(&o) == Some((map, x, y)) {
            let end = routine::settle(d, 500)?;
            if here(&end, map) && routine::position(&end) == Some((map, x, y)) {
                return Ok(());
            }
        }
    }
    Err("Dialogue did not end".into())
}

fn route(d: &mut WorkerDriver<'_>) -> Result<Observation> {
    let game = d.game;
    match game {
        Game::Yellow => search::route_to_starter(d)?,
        Game::Red => search::route_to_kanto_starter(d, search::KantoStarter::Bulbasaur)?,
        Game::Blue => search::route_to_kanto_starter(d, search::KantoStarter::Squirtle)?,
        _ => return Err("Wrong game".into()),
    };
    let mut o = d.run(&[
        Segment {
            keys: u16::from(A),
            frames: 4,
        },
        Segment {
            keys: 0,
            frames: 12,
        },
    ])?;
    for _ in 0..400 {
        if here(&o, LAB) && o.party.as_ref().is_some_and(|p| p.len() == 1) {
            break;
        }
        o = walk::tap(d, B)?;
    }
    if !here(&o, LAB) || !o.party.is_some_and(|p| p.len() == 1) {
        return Err("No starter in lab".into());
    }
    let o = grind::to_route_1(d)?;
    if !here(&o, journey::ROUTE_1) {
        return Err("Route 1 not reached".into());
    }
    visit_city(d)?;
    check_parcel(d, CITY, false)?;
    tile(d, CITY, 29, 20)?;
    door(d, CITY, MART, UP)?;
    dialogue(d, MART, 2, 5)?;
    check_parcel(d, MART, true)?;
    eprintln!("{game:?} parcel acquired {}", d.frames());
    tile(d, MART, 3, 7)?;
    door(d, MART, CITY, DOWN)?;
    check_map(d, CITY)?;
    walk_to(d, CITY, Goal::Edge(DOWN), journey::ROUTE_1)?;
    walk_to(d, journey::ROUTE_1, Goal::Edge(DOWN), PALLET)?;
    tile(d, PALLET, 12, 12)?;
    door(d, PALLET, LAB, UP)?;
    check_parcel(d, LAB, true)?;
    tile(d, LAB, 5, 3)?;
    let faced = walk::tap(d, UP)?;
    if !here(&faced, LAB) || routine::position(&faced) != Some((LAB, 5, 3)) {
        return Err("Not at Oak".into());
    }
    walk::tap(d, A)?;
    dialogue(d, LAB, 5, 3)?;
    check_parcel(d, LAB, false)?;
    eprintln!("{game:?} parcel delivered {}", d.frames());
    grind::to_route_1(d)?;
    visit_city(d)?;
    let healed = walked(journey::heal_at_center(d, Wild::Flee)?)?;
    let lead = healed
        .party
        .as_ref()
        .and_then(|party| party.first())
        .ok_or("Unread healed party")?;
    if lead.hp == 0 || lead.hp != lead.max_hp || lead.status != 0 {
        return Err("Center did not restore lead".into());
    }
    visit_city(d)?;
    walk_to(d, CITY, Goal::Edge(UP), ROUTE_TWO)?;
    eprintln!("{game:?} route 2 {}", d.frames());
    tile(d, ROUTE_TWO, 3, 44)?;
    door(d, ROUTE_TWO, SOUTH_GATE, UP)?;
    check_map(d, SOUTH_GATE)?;
    tile(d, SOUTH_GATE, 5, 1)?;
    door(d, SOUTH_GATE, FOREST, UP)?;
    // Yellow can stand still for several samples while the follower enters.
    if game == Game::Yellow {
        routine::wait_until(d, 1200, |o| here(o, FOREST))?;
    }
    check_map(d, FOREST)
}

// A stage ends in a normal save and a new process with only the SRAM copy.
// Only this private new-game fixture opts into playing through a loss. No
// retry on unknown state and no reload of a previous revision to avoid it.
fn solo(o: &Observation) -> Result<&pokebrute::observation::Pokemon> {
    match o.party.as_deref() {
        Some([lead]) if lead.hp > 0 && lead.hp <= lead.max_hp => Ok(lead),
        _ => Err("Expected one live lead".into()),
    }
}
fn lead(o: &Observation) -> Result<&pokebrute::observation::Pokemon> {
    match o.party.as_deref() {
        Some([first, second])
            if first.hp > 0
                && second.hp > 0
                && [
                    (Some("Pikachu"), Some("NidoranM")),
                    (Some("NidoranM"), Some("Pikachu")),
                ]
                .contains(&(first.species.as_deref(), second.species.as_deref())) =>
        {
            Ok(first)
        }
        _ => solo(o),
    }
}
fn full(o: &Observation) -> Result<()> {
    let p = lead(o)?;
    if p.status != 0 || p.hp != p.max_hp {
        return Err("Center did not restore lead".into());
    }
    Ok(())
}
fn player(o: &Observation) -> Result<&pokebrute::observation::Player> {
    o.player.as_ref().ok_or_else(|| "Missing player".into())
}

fn north(d: &mut WorkerDriver<'_>) -> Result<Observation> {
    door(d, FOREST, NORTH_GATE, UP)?;
    routine::wait_until(d, 1200, |o| here(o, NORTH_GATE))?;
    tile(d, NORTH_GATE, 5, 1)?;
    check_map(d, NORTH_GATE)?;
    door(d, NORTH_GATE, ROUTE_TWO, UP)?;
    routine::wait_until(d, 1200, |o| here(o, ROUTE_TWO))?;
    walk_to(d, ROUTE_TWO, Goal::Edge(UP), PEWTER)?;
    check_map(d, PEWTER)
}

fn first_pass(d: &mut WorkerDriver<'_>, continued: &Observation) -> Result<Observation> {
    check_parcel(d, FOREST, false)?;
    let before = solo(continued)?
        .experience
        .ok_or("Unread starting experience")?;
    assert_eq!(
        leg(d, FOREST, Goal::Tile(1, 1), FOREST, Purpose::FirstTrainer)?,
        Stop::Won
    );
    let after = check_map(d, FOREST)?;
    let lead = solo(&after)?;
    if lead.experience.is_none_or(|now| now <= before) {
        return Err("No verified experience gain".into());
    }
    eprintln!("{:?} trainer won {}", d.game, d.frames());
    let expected = match d.game {
        Game::Blue if lead.status == 8 && lead.hp <= 3 => Stop::Poison,
        Game::Red if lead.status == 0 && lead.hp <= 3 => Stop::Lost,
        Game::Yellow if lead.status == 0 && lead.hp > lead.max_hp / 2 => Stop::Arrived,
        _ => return Err("Unexpected lead condition after first trainer".into()),
    };
    let reached = leg(
        d,
        FOREST,
        Goal::Tile(1, 1),
        FOREST,
        Purpose::Recovery(expected),
    )?;
    assert_eq!(reached, expected);
    if reached == Stop::Arrived {
        check_map(d, FOREST)?;
        return north(d);
    }
    let recovered = check_map(d, CITY)?;
    assert_eq!(routine::position(&recovered), Some((CITY, 23, 26)));
    full(&recovered)?;
    let healed = solo(&recovered)?;
    assert_eq!(
        (healed.species_index, healed.experience),
        (lead.species_index, lead.experience)
    );
    assert_eq!(player(&recovered)?.money, player(&after)?.money / 2);
    eprintln!("{:?} recovered from {reached:?} {}", d.game, d.frames());
    Ok(recovered)
}

fn retrain(d: &mut WorkerDriver<'_>, continued: &Observation) -> Result<Observation> {
    full(continued)?;
    let target = match solo(continued)?.species.as_deref() {
        Some("Bulbasaur") => 12,
        Some("Squirtle") => 10,
        _ => return Err("Unexpected lead after blackout".into()),
    };
    walked(journey::to_route_1_grass(d, Wild::Flee)?)?;
    check_map(d, journey::ROUTE_1)?;
    let report = grind::grind(
        d,
        grind::Goal {
            target_level: target,
            heal_below_percent: 50,
            max_battles: 40,
            wild: Wild::Fight,
        },
        |d| grind::heal(d, grind::HealAt::Center, Wild::Flee),
        180000,
        |_| {},
    )?;
    if report.interventions_needed != 0
        || !report.on_map
        || report.end_level < target
        || report.won == 0
    {
        return Err("Training stopped before a safe return".into());
    }
    check_map(d, journey::ROUTE_1)?;
    walked(journey::heal_at_center(d, Wild::Flee)?)?;
    let ready = check_map(d, CITY)?;
    full(&ready)?;
    assert_eq!(solo(&ready)?.level, target);
    eprintln!(
        "{:?} training {} fights {} heals",
        d.game, report.battles, report.heals
    );
    Ok(ready)
}

fn retry(d: &mut WorkerDriver<'_>) -> Result<Observation> {
    walk_to(d, CITY, Goal::Edge(UP), ROUTE_TWO)?;
    check_map(d, ROUTE_TWO)?;
    tile(d, ROUTE_TWO, 3, 44)?;
    check_map(d, ROUTE_TWO)?;
    door(d, ROUTE_TWO, SOUTH_GATE, UP)?;
    check_map(d, SOUTH_GATE)?;
    tile(d, SOUTH_GATE, 5, 1)?;
    check_map(d, SOUTH_GATE)?;
    door(d, SOUTH_GATE, FOREST, UP)?;
    check_map(d, FOREST)?;
    assert_eq!(
        leg(d, FOREST, Goal::Tile(1, 1), FOREST, Purpose::OneTrainer)?,
        Stop::Arrived
    );
    check_map(d, FOREST)?;
    north(d)
}

fn pewter_center(d: &mut WorkerDriver<'_>) -> Result<Observation> {
    tile(d, PEWTER, 13, 26)?;
    check_map(d, PEWTER)?;
    door(d, PEWTER, CENTER, UP)?;
    if d.game == Game::Yellow {
        routine::wait_until(d, 1000, |o| here(o, CENTER))?;
    } else {
        check_map(d, CENTER)?;
    }
    tile(d, CENTER, 3, 3)?;
    check_map(d, CENTER)?;
    walk::tap(d, UP)?;
    walk::tap(d, A)?;
    routine::advance_until(d, 6000, |o| here(o, CENTER))?;
    full(&check_map(d, CENTER)?)?;
    tile(d, CENTER, 3, 7)?;
    check_map(d, CENTER)?;
    door(d, CENTER, PEWTER, DOWN)?;
    if d.game == Game::Yellow {
        return routine::wait_until(d, 1000, |o| here(o, PEWTER));
    }
    check_map(d, PEWTER)
}
fn enter_gym(d: &mut WorkerDriver<'_>) -> Result<Observation> {
    let ready = pewter_center(d)?;
    full(&ready)?;
    tile(d, PEWTER, 16, 18)?;
    check_map(d, PEWTER)?;
    door(d, PEWTER, GYM, UP)?;
    if d.game == Game::Yellow {
        return routine::wait_until(d, 1200, |o| here(o, GYM));
    }
    check_map(d, GYM)
}
fn gym(d: &mut WorkerDriver<'_>) -> Result<Observation> {
    enter_gym(d)?;
    assert_eq!(
        leg(d, GYM, Goal::Tile(4, 2), GYM, Purpose::OneTrainer)?,
        Stop::Arrived
    );
    let mut before = check_map(d, GYM)?;
    if d.game == Game::Yellow {
        tile(d, GYM, 4, 13)?;
        check_map(d, GYM)?;
        door(d, GYM, PEWTER, DOWN)?;
        routine::wait_until(d, 1000, |o| here(o, PEWTER))?;
        enter_gym(d)?;
        tile(d, GYM, 4, 2)?;
        before = check_map(d, GYM)?;
        full(&before)?;
    }
    assert_eq!(player(&before)?.badges, 0);
    let lead = lead(&before)?;
    let attack = match lead.species.as_deref() {
        Some("Squirtle") => 145,
        Some("NidoranM") => 24,
        Some("Bulbasaur") => 22,
        _ => return Err("No proven answer for Brock".into()),
    };
    if lead.status != 0
        || !lead
            .moves
            .ids
            .iter()
            .zip(lead.moves.pp)
            .any(|(&id, pp)| id == attack && pp >= 2)
    {
        return Err("Missing effective move or PP".into());
    }
    let faced = walk::tap(d, UP)?;
    assert_eq!(routine::position(&faced), Some((GYM, 4, 2)));
    walk::tap(d, A)?;
    routine::advance_until(d, 3000, |s| s.scene == Scene::Battle)?;
    let (after, outcome) = routine::fight_with(d, 20000, routine::Returns::TO_PLAYER)?;
    assert!(matches!(outcome, routine::BattleOutcome::Won));
    assert_eq!(routine::position(&after), Some((GYM, 4, 2)));
    dialogue(d, GYM, 4, 2)?;
    let badge = check_map(d, GYM)?;
    assert_eq!(player(&badge)?.badges, 1);
    Ok(badge)
}

#[derive(Debug)]
enum Stage {
    New,
    Forest,
    Shop,
    Recruit,
    Raise,
    Train,
    Return,
    Pewter,
    Verify,
}
fn pilot(game: Game, name: &str) -> Result<()> {
    let tmp = scratch::Scratch::new();
    let rom = env::var_os(format!("POKEBRUTE_{}_ROM", name.to_ascii_uppercase()))
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(".local/fixtures/{name}/{name}.gb"))
        });
    let exe = Path::new(env!("CARGO_BIN_EXE_pokebrute"));
    let mut stage = Stage::New;
    let mut saved: Option<(PathBuf, Observation)> = None;
    for i in 0..7 {
        let dir = session::prepare(&rom, saved.as_ref().map(|s| s.0.as_path()), &tmp.0)?;
        let mut c = Client::spawn_headless(exe, &dir, &backend())?;
        let mut driver = WorkerDriver::start(&mut c)?;
        let d = &mut driver;
        assert_eq!(game, d.game);
        let (end, next) = if let Some((_, first)) = saved {
            let continued = routine::continue_saved_game(d, 8000)?;
            assert_eq!(continued.scene, Scene::Overworld);
            assert_eq!(routine::position(&continued), routine::position(&first));
            assert!(continued.party == first.party && continued.player == first.player);
            eprintln!("{game:?} cold {stage:?} {}", d.frames());
            match stage {
                Stage::New => return Err("Unexpected restart".into()),
                Stage::Forest => (
                    first_pass(d, &continued)?,
                    if game == Game::Yellow {
                        Stage::Shop
                    } else {
                        Stage::Train
                    },
                ),
                Stage::Shop => (yellow::shop(d)?, Stage::Recruit),
                Stage::Recruit => (yellow::recruit(d)?, Stage::Raise),
                Stage::Raise => (yellow::prepare(d, &continued)?, Stage::Pewter),
                Stage::Train => (retrain(d, &continued)?, Stage::Return),
                Stage::Return => (retry(d)?, Stage::Pewter),
                Stage::Pewter => (gym(d)?, Stage::Verify),
                Stage::Verify => {
                    assert!(here(&continued, GYM));
                    assert_eq!(player(&continued)?.badges, 1);
                    return c.stop();
                }
            }
        } else {
            let first = route(d)?;
            assert!(matches!(
                routine::position(&first),
                Some((FOREST, 16 | 17, 47))
            ));
            assert_eq!(player(&first)?.badges, 0);
            (first, Stage::Forest)
        };
        lead(&end)?;
        assert_eq!(end.scene, Scene::Overworld);
        d.save_and_confirm()?;
        let revision = d.flush()?;
        eprintln!("{game:?} {stage:?} save {}", d.frames());
        c.stop()?;
        let reopened = session::Session::open(&dir)?;
        assert!(reopened.recovery().is_none());
        assert_eq!(reopened.revision(), revision);
        let path = tmp.0.join(format!("{i}.sav"));
        session::write_new(&path, &reopened.revision_save(revision)?)?;
        saved = Some((path, end));
        stage = next;
    }
    Err("Stage budget exceeded".into())
}
#[test]
fn invalid_bag_is_not_evidence_of_delivery() {
    assert_eq!(parcel_in(&[0, 255]), Some(false));
    assert_eq!(parcel_in(&[1, PARCEL, 1, 255]), Some(true));
    for bad in [
        &[][..],
        &[0, 0],
        &[21, 255],
        &[1, PARCEL, 0, 255],
        &[1, PARCEL, 2, 255],
        &[2, PARCEL, 1, PARCEL, 1, 255],
        &[1, 0, 1, 255],
        &[1, 20, 1],
    ] {
        assert_eq!(parcel_in(bad), None);
    }
}

#[test]
#[ignore = "Requires the private Yellow ROM and trusted native bridge"]
fn yellow_parcel_recruit_and_boulder_badge() -> Result<()> {
    pilot(Game::Yellow, "yellow")
}
#[test]
#[ignore = "Requires the private Blue ROM and trusted native bridge"]
fn blue_parcel_recovery_and_boulder_badge() -> Result<()> {
    pilot(Game::Blue, "blue")
}
#[test]
#[ignore = "Requires the private Red ROM and trusted native bridge"]
fn red_parcel_recovery_and_boulder_badge() -> Result<()> {
    pilot(Game::Red, "red")
}
