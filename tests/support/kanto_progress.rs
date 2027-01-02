//! Button-only progress on the two exact English Rev 1 copies.
//! Test the shared save-block and party offsets against the games' own
//! flash records. LeafGreen 1.0 callback addresses do not apply here.
use super::{
    A, B, DOWN, FIRERED, Fixture, LEAFGREEN, LEFT, RIGHT, START, UP, confirm, continue_to_room,
    fixtures, planned_records::advance::slot, presses, runtime::Runtime, walk,
};
use pokebrute::game::{
    gen3::{self, Gen3Member, Starter},
    leafgreen::{BEDROOM, HOUSE, MENU_SAVE, OAKS_LAB, PALLET_TOWN, Place, Ram},
};
use pokebrute::search::KantoStarter;

const ROUTE_1: (u8, u8) = (3, 19);
// Observed on each exact build, in EWRAM followed by IWRAM.
const MAIN_CB2: usize = 0x430f4;
const SCRIPT_STATUS: usize = 0x40ea8;
const FIELD_LOCK: usize = 0x40f9c;
const START_MENU: usize = 0x370f0;
const PARTY: usize = 0x24284;
const FIELD: u32 = 0x0805_65c9;
const BATTLE: u32 = 0x0801_1115;
const BATTLE_FLAGS: usize = 0x22b4c;
const PLAYER: usize = 0x23be4;
const FOE: usize = PLAYER + 0x58;
const OUTCOME: usize = 0x23e8a;

fn word(m: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(m[at..at + 4].try_into().unwrap())
}

fn half(m: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(m[at..at + 2].try_into().unwrap())
}

fn field(core: &mut Runtime) -> Vec<u8> {
    let m = core.read_memory().unwrap();
    assert_eq!(word(&m, MAIN_CB2), FIELD);
    assert_eq!(m[FIELD_LOCK], 0, "field lock");
    assert_eq!(m[SCRIPT_STATUS], 2, "script still active");
    assert!(!Ram::new(&m).unwrap().moving());
    m
}

fn at(core: &mut Runtime, map: (u8, u8), x: i16, y: i16) {
    let m = field(core);
    assert_eq!(Ram::new(&m).unwrap().place(), Some(Place { map, x, y }));
}

fn starter(core: &mut Runtime, choice: KantoStarter, ball: i16, across: usize) -> Starter {
    core.run(&[0; 300], false).unwrap();
    presses(core, A, 260, 20);
    presses(core, B, 15, 20);
    at(core, BEDROOM, 6, 6);
    walk(core, RIGHT, 68, 20);
    walk(core, UP, 68, 20);
    walk(core, LEFT, 50, 120);
    at(core, HOUSE, 10, 2);
    walk(core, DOWN, 68, 20);
    walk(core, LEFT, 100, 20);
    walk(core, DOWN, 36, 20);
    walk(core, DOWN, 50, 120);
    at(core, PALLET_TOWN, 6, 8);
    walk(core, RIGHT, 100, 20);
    walk(core, UP, 116, 20);
    presses(core, A, 140, 20);
    presses(core, B, 12, 20);
    at(core, OAKS_LAB, 6, 4);
    walk(core, DOWN, 20, 20);
    walk(core, RIGHT, across, 20);
    presses(core, UP, 1, 20);
    at(core, OAKS_LAB, ball, 5);
    let m = field(core);
    let r = Ram::new(&m).unwrap();
    assert!(r.faces_up() && r.party_count() == 0);
    let trainer = r.trainer().unwrap();
    presses(core, A, 32, 20);
    presses(core, B, 60, 20);
    let m = field(core);
    let (starter, level) = Ram::new(&m).unwrap().only_member().unwrap();
    assert_eq!((starter.species_index, level), (choice.gen3_species(), 5));
    assert!(trainer == starter.trainer());
    starter
}

// The trainer flag and battlers can outlive a fight. Require an active
// battle callback, damage, a faint, a win and a return to the field.
fn fight(core: &mut Runtime, starter: Starter, rival: Option<u16>) -> u8 {
    let opening_level = if rival.is_some() { 5 } else { 6 };
    let mut level = opening_level;
    let mut first = None;
    let mut damaged = false;
    let mut used_move = false;
    let mut fainted = false;
    let rounds = if rival.is_some() { 60 } else { 30 };
    for _ in 0..rounds {
        // Advance the tutorial and choose Fight, then the first move.
        presses(core, A, 5, 20);
        let m = core.read_memory().unwrap();
        if word(&m, MAIN_CB2) != BATTLE || half(&m, FOE) == 0 {
            continue;
        }
        assert_eq!(word(&m, BATTLE_FLAGS) & 8 != 0, rival.is_some());
        assert_eq!(half(&m, PLAYER), starter.species_index);
        assert!(word(&m, PLAYER + 0x48) == starter.personality);
        assert!(word(&m, PLAYER + 0x54) == starter.trainer());
        // The wild win can raise the lead to level 7. Track the active
        // battler through the gain and compare with the party and flash.
        let active = m[PLAYER + 0x2a];
        assert!((level..=opening_level + 1).contains(&active));
        level = active;
        let species = half(&m, FOE);
        let foe_level = m[FOE + 0x2a];
        if let Some(expected) = rival {
            assert_eq!((species, foe_level), (expected, 5));
        } else {
            assert!(matches!(species, 16 | 19) && (2..=5).contains(&foe_level));
        }
        let hp = half(&m, FOE + 0x28);
        let pp = m[PLAYER + 0x24];
        let (original, full, opening_pp) = *first.get_or_insert((species, hp, pp));
        used_move |= pp < opening_pp;
        assert_eq!(species, original);
        assert_eq!(half(&m, FOE + 0x2c), full);
        damaged |= hp > 0 && hp < full;
        fainted |= hp == 0;
    }
    presses(core, B, if rival.is_some() { 70 } else { 12 }, 20);
    let (species, full, _) = first.expect("no active battle");
    let m = field(core);
    assert!(used_move, "did not spend PP");
    assert!(damaged, "missed damage before knockout");
    assert!(fainted, "foe did not faint");
    assert_eq!(m[OUTCOME], 1, "battle result");
    let (member, party_level) = Ram::new(&m).unwrap().only_member().unwrap();
    assert!(member == starter);
    assert_eq!(party_level, level, "battle and party level differ");
    eprintln!("defeated species {species} ({full} HP)");
    level
}

// Save through the game's menu. Capture the second write in flight without
// touching the writer. SAVE stays selected until a cold boot.
fn save(core: &mut Runtime, counter: u32) -> (Vec<u8>, Option<Vec<u8>>) {
    presses(core, START, 1, 60);
    if counter != 2 {
        presses(core, DOWN, 3, 20);
    }
    let m = core.read_memory().unwrap();
    let menu = &m[START_MENU..START_MENU + 15];
    let cursor = usize::from(menu[4]);
    assert!(cursor < usize::from(menu[5]).min(9));
    assert_eq!(menu[6 + cursor], MENU_SAVE);
    presses(core, A, 1, 120);
    let cut = if counter > 1 {
        presses(core, A, 18, 20);
        (counter == 2).then(|| core.save().unwrap())
    } else {
        None
    };
    let flash = confirm(core);
    presses(core, B, 12, 20);
    let m = field(core);
    let r = Ram::new(&m).unwrap();
    assert!(r.save_succeeded() && r.save_counter() == counter);
    assert!(flash == core.save().unwrap());
    (flash, cut)
}

fn verify(
    core: &mut Runtime,
    id: &str,
    flash: &[u8],
    counter: u32,
    starter: Starter,
) -> Gen3Member {
    let records = slot(id, flash, counter);
    assert!(records.iter().all(|s| !s.is_empty()));
    let (profile, world) = (records[0], records[1]);
    let m = field(core);
    let r = Ram::new(&m).unwrap();
    assert_eq!(r.save_counter(), counter);
    assert_eq!(
        r.place(),
        Some(Place {
            map: (world[4], world[5]),
            x: half(world, 0) as i16,
            y: half(world, 2) as i16,
        })
    );
    assert!(r.trainer() == Some(starter.trainer()));
    assert!(word(profile, 10) == starter.trainer());
    assert_eq!(world[0x34], 1);
    let saved = &world[0x38..0x38 + 100];
    let member = gen3::party_member(saved).unwrap();
    assert!(Starter::read(saved).unwrap().0 == starter);
    assert!(r.only_member() == Some((starter, member.level)));
    assert!(r.party().unwrap().first() == Some(&member));
    assert!(m[PARTY..PARTY + 100] == *saved, "live party record changed");
    assert!(member.hp > 0);
    member
}

fn resume(f: &Fixture, flash: &[u8], counter: u32, starter: Starter) -> Runtime {
    let mut core = f.open(flash);
    continue_to_room(&mut core);
    verify(&mut core, f.id, flash, counter, starter);
    core
}

// Keep every long route independently repeatable and identify failures by
// build and choice even when the test runner captures the trace output.
macro_rules! starter_route {
    ($name:ident, $build:ident, $choice:ident) => {
        #[test]
        #[ignore = "Requires the exact private Rev 1 ROM and the trusted native bridge"]
        fn $name() {
            fixtures([$build], |f| episode(f, KantoStarter::$choice));
        }
    };
}

starter_route!(firered_bulbasaur, FIRERED, Bulbasaur);
starter_route!(firered_charmander, FIRERED, Charmander);
starter_route!(firered_squirtle, FIRERED, Squirtle);
starter_route!(leafgreen_bulbasaur, LEAFGREEN, Bulbasaur);
starter_route!(leafgreen_charmander, LEAFGREEN, Charmander);
starter_route!(leafgreen_squirtle, LEAFGREEN, Squirtle);

fn episode(f: &Fixture, choice: KantoStarter) {
    let (ball, rival) = match choice {
        KantoStarter::Bulbasaur => (8, 4),
        KantoStarter::Squirtle => (9, 1),
        KantoStarter::Charmander => (10, 7),
    };
    // Hold for sixteen frames per tile, plus four for turning.
    let across = 4 + 16 * usize::try_from(ball - 6).unwrap();
    eprintln!("{}: new game, {}", f.id, choice.name());
    let mut core = f.open(&f.platform.blank_save());
    let lead = starter(&mut core, choice, ball, across);
    let (first, _) = save(&mut core, 1);
    let before = verify(&mut core, f.id, &first, 1, lead);
    assert_eq!(before.level, 5);
    eprintln!("{}: level 5 starter saved", f.id);
    walk(&mut core, DOWN, 100, 20);
    walk(&mut core, LEFT, across, 20);
    walk(&mut core, DOWN, 100, 20);
    assert_eq!(fight(&mut core, lead, Some(rival)), 6);
    at(&mut core, OAKS_LAB, 6, 8);
    let (second, cut) = save(&mut core, 2);
    let after = verify(&mut core, f.id, &second, 2, lead);
    assert_eq!(after.level, 6);
    drop(core);

    let cut = cut.unwrap();
    assert!(slot(f.id, &first, 1) == slot(f.id, &cut, 1));
    assert!(slot(f.id, &first, 1) == slot(f.id, &second, 1));
    let partial = slot(f.id, &cut, 2);
    let written = partial.iter().filter(|s| !s.is_empty()).count();
    assert!((1..14).contains(&written));
    for (early, latest) in partial.iter().zip(slot(f.id, &second, 2)) {
        assert!(early.is_empty() || *early == latest);
    }
    let mut old = resume(f, &cut, 1, lead);
    at(&mut old, OAKS_LAB, ball, 5);
    drop(old);
    eprintln!("{}: recovered level 5 from {written}/14 new sections", f.id);

    let mut core = resume(f, &second, 2, lead);
    at(&mut core, OAKS_LAB, 6, 8);
    walk(&mut core, DOWN, 140, 120);
    at(&mut core, PALLET_TOWN, 16, 14);
    walk(&mut core, LEFT, 68, 20);
    walk(&mut core, UP, 100, 20);
    walk(&mut core, UP, 132, 20);
    at(&mut core, ROUTE_1, 12, 39);
    walk(&mut core, UP, 124, 20);
    for _ in 0..3 {
        walk(&mut core, DOWN, 84, 20);
        walk(&mut core, UP, 84, 20);
    }
    let wild_level = fight(&mut core, lead, None);
    let (third, _) = save(&mut core, 3);
    let end = verify(&mut core, f.id, &third, 3, lead);
    assert_eq!(end.level, wild_level);
    assert!(slot(f.id, &second, 2) == slot(f.id, &third, 2));
    let here = Ram::new(&field(&mut core)).unwrap().place().unwrap();
    assert_eq!(here.map, ROUTE_1);
    drop(core);
    let mut last = resume(f, &third, 3, lead);
    at(&mut last, ROUTE_1, here.x, here.y);
    walk(&mut last, DOWN, 16, 32);
    at(&mut last, ROUTE_1, here.x, here.y + 1);
    eprintln!(
        "{}: three saves and cold resumes, Route 1 ({},{}), level {} with {}/{} HP",
        f.id, here.x, here.y, end.level, end.hp, end.max_hp
    );
}
