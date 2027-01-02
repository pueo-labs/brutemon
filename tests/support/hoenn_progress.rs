//! Private, button-only progress traces for the two exact English 1.2 copies.
//! These checks do not select an adapter or accept arbitrary saves.
use super::{
    A, B, DOWN, Fixture, HOENN, LEFT, RIGHT, START, UP, confirm, continue_to_room, fixtures,
    planned_records::advance::slot, presses, runtime::Runtime, save_screens, walk,
};
use pokebrute::game::gen3::{Starter, party_member};

// pret/pokeruby include/{global,pokemon}.h and data/maps. Offsets verified
// on both builds with bridge EWRAM followed by IWRAM. A live party is
// separate from the copy written into SaveBlock1 when SAVE is confirmed.
const LOCATION: usize = 0x25734;
const PARTY_COUNT: usize = 0x44350;
const PARTY: usize = 0x44360;
const ENEMY: usize = 0x445c0;
const ACTIVE: usize = 0x24a80;
const MEMBER: usize = 100;
const SAVED_COUNT: usize = 0x234;
const SAVED_PARTY: usize = 0x238;
const TORCHIC: u16 = 280;
const POOCHYENA: u16 = 286;
const TRUCK: [u8; 6] = [2, 0, 2, 0, 25, 40];
const LAB: [u8; 6] = [6, 0, 8, 0, 1, 4];

fn callback(ram: &[u8]) -> u32 {
    u32::from_le_bytes(ram[0x41774..0x41778].try_into().unwrap())
}

fn at(core: &mut Runtime, field: u32, place: [u8; 6]) {
    let ram = core.read_memory().unwrap();
    assert_eq!(callback(&ram), field, "expected field");
    assert_eq!(&ram[LOCATION..LOCATION + 6], &place);
}

fn rescue(core: &mut Runtime, field: u32) {
    at(core, field, TRUCK);
    // Exit the truck. Follow Mom and set the upstairs clock.
    walk(core, RIGHT, 80, 0);
    presses(core, B, 160, 20);
    walk(core, UP, 140, 100);
    walk(core, LEFT, 25, 20);
    at(core, field, [5, 0, 2, 0, 1, 1]);
    presses(core, UP, 1, 20);
    presses(core, A, 43, 20);
    core.run(&[0; 90], false).unwrap();
    presses(core, UP, 1, 20);
    presses(core, A, 1, 20);
    presses(core, B, 60, 20);
    walk(core, RIGHT, 25, 20);
    walk(core, UP, 80, 80);
    presses(core, B, 70, 20);
    walk(core, RIGHT, 65, 20);
    walk(core, DOWN, 120, 100);
    at(core, field, [5, 0, 9, 0, 0, 9]);

    // Visit the rival upstairs next door, then take the eastern lane north.
    walk(core, RIGHT, 145, 20);
    walk(core, UP, 100, 100);
    presses(core, B, 40, 20);
    walk(core, UP, 145, 100);
    presses(core, B, 40, 20);
    walk(core, RIGHT, 110, 20);
    at(core, field, [6, 0, 2, 0, 1, 3]);
    presses(core, A, 1, 20);
    presses(core, B, 90, 20);
    walk(core, LEFT, 86, 20);
    walk(core, UP, 45, 80);
    walk(core, DOWN, 165, 100);
    walk(core, LEFT, 70, 20);
    walk(core, UP, 215, 100);
    presses(core, B, 40, 20);
    walk(core, RIGHT, 12, 20);
    walk(core, UP, 160, 80);
    presses(core, B, 60, 20);
    walk(core, UP, 180, 100);
    presses(core, B, 50, 20);
    walk(core, LEFT, 60, 20);
    presses(core, UP, 1, 20);
    at(core, field, [7, 0, 15, 0, 0, 16]);
    assert_eq!(core.read_memory().unwrap()[PARTY_COUNT], 0);
}

fn starter(ram: &[u8]) -> Starter {
    assert_eq!(ram[PARTY_COUNT], 1);
    let (member, level) = Starter::read(&ram[PARTY..PARTY + MEMBER]).unwrap();
    assert_eq!((member.species_index, level), (TORCHIC, 5));
    member
}

fn half(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

// A cached combatant can survive the battle. Check ongoing changes in
// Scratch PP, HP and both checksummed party records across successive turns.
fn fight(core: &mut Runtime, field: u32) -> Starter {
    presses(core, A, 4, 20);
    core.run(&[0; 400], false).unwrap();
    let chosen = starter(&core.read_memory().unwrap());
    for (pp, hp, foe_hp) in [(35, 20, 13), (34, 20, 7), (33, 18, 1), (32, 16, 0)] {
        let ram = core.read_memory().unwrap();
        assert!(starter(&ram) == chosen, "starter changed");
        assert_eq!(callback(&ram), 0x0800_f809, "expected battle");
        let player = party_member(&ram[PARTY..PARTY + MEMBER]).unwrap();
        let foe = party_member(&ram[ENEMY..ENEMY + MEMBER]).unwrap();
        assert_eq!((player.hp, player.max_hp), (hp, 20));
        assert_eq!(
            (foe.species_index, foe.level, foe.hp, foe.max_hp),
            (POOCHYENA, 2, foe_hp, 13)
        );
        assert!(!foe.egg);
        let active = &ram[ACTIVE..ACTIVE + 0x58];
        assert_eq!(half(active, 0), TORCHIC);
        assert_eq!(&active[12..20], &[10, 0, 45, 0, 0, 0, 0, 0]); // Scratch and Growl
        assert_eq!(&active[0x24..0x28], &[pp, 40, 0, 0]);
        assert_eq!(half(active, 0x28), hp);
        assert_eq!(half(&ram, ACTIVE + 0x58), POOCHYENA);
        assert_eq!(half(&ram, ACTIVE + 0x58 + 0x28), foe_hp);
        presses(core, A, 20, 20);
    }
    presses(core, A, 20, 20);
    presses(core, B, 60, 20);
    presses(core, A, 75, 20);
    presses(core, B, 15, 20);
    walk(core, DOWN, 50, 40);
    at(core, field, LAB);
    chosen
}

fn check_progress(fixture: &Fixture, field: u32) {
    let id = fixture.id;
    let mut boot = fixture.open(&fixture.platform.blank_save());
    boot.run(&[0; 300], false).unwrap();
    presses(&mut boot, A, 260, 20);
    save_screens(&mut boot, 15);
    let first = confirm(&mut boot);
    drop(boot);
    let truck = slot(id, &first, 1);
    assert!(truck.iter().all(|s| !s.is_empty()));
    assert_eq!(&truck[1][..6], &TRUCK);
    assert_eq!(truck[1][SAVED_COUNT], 0);

    let mut core = fixture.open(&first);
    continue_to_room(&mut core);
    rescue(&mut core, field);
    let chosen = fight(&mut core, field);
    let live = core.read_memory().unwrap();
    assert!(starter(&live) == chosen, "starter changed after battle");
    let record = &live[PARTY..PARTY + MEMBER];
    let healed = party_member(record).unwrap();
    assert_eq!((healed.hp, healed.max_hp), (20, 20));

    // With a party, SAVE is one entry farther down the menu.
    presses(&mut core, START, 1, 60);
    presses(&mut core, DOWN, 3, 20);
    presses(&mut core, A, 1, 120);
    let second = confirm(&mut core);
    drop(core);
    assert!(slot(id, &second, 1) == truck, "older flash slot changed");
    let lab = slot(id, &second, 2);
    assert!(lab.iter().all(|s| !s.is_empty()));
    assert_eq!(&lab[1][..6], &LAB);
    assert_eq!(lab[1][SAVED_COUNT], 1);
    assert!(
        &lab[1][SAVED_PARTY..SAVED_PARTY + MEMBER] == record,
        "party differs in flash"
    );

    // Fresh core, only the in-game flash. A step sequence after Continue
    // distinguishes resumed player control from the title's loaded buffers.
    let mut cold = fixture.open(&second);
    continue_to_room(&mut cold);
    at(&mut cold, field, LAB);
    let resumed = cold.read_memory().unwrap();
    assert!(starter(&resumed) == chosen);
    assert!(
        &resumed[PARTY..PARTY + MEMBER] == record,
        "party differs after Continue"
    );
    walk(&mut cold, DOWN, 50, 40);
    at(&mut cold, field, [6, 0, 12, 0, 1, 4]);
    eprintln!("{id}: truck, Route 101, Torchic rescue, lab save and cold Continue passed");
}

#[test]
#[ignore = "Requires private Ruby and Sapphire 1.2 ROMs and the trusted native bridge"]
fn hoenn_rescue_and_cold_continue() {
    // gMain.callback2 for the field differs even between these two builds.
    fixtures(HOENN, |fixture| match fixture.id {
        "ruby-en-1.2" => check_progress(fixture, 0x0805_43c5),
        "sapphire-en-1.2" => check_progress(fixture, 0x0805_43c9),
        _ => panic!("unknown Hoenn field callback"),
    });
}
