//! Private preflight only for the two English Gold and Silver fixtures.
//! Start with a blank cartridge. Every state change comes from ordinary
//! frame input. Read only the fields needed to verify this particular path.
use super::{
    A, B, DOWN, JOHTO, LEFT, RIGHT, START, UP, confirm, continue_to_room, fixtures,
    planned_records::johto, presses, runtime::Runtime, save_screens, walk,
};

// pret/pokegold ram/wram.asm and ram/sram.asm. The bridge returns WRAM
// starting at C000. Map fields are group, number, row, column.
const MAP: usize = 0xda00 - 0xc000;
const PARTY: usize = 0xda22 - 0xc000;
const SAVED_PARTY: usize = 0x288a;
const LIST: usize = 8;
const MEMBER: usize = 48;

fn position(core: &mut Runtime, map: u8, x: u8, y: u8) {
    let ram = core.read_memory().unwrap();
    assert_eq!(&ram[MAP..MAP + 4], &[24, map, y, x]);
}

// A single Cyndaquil, terminated list, Tackle and Leer. Do not print raw
// records on failure. The checks below are specific to this early party.
fn member(bytes: &[u8], start: usize) -> &[u8] {
    assert_eq!(&bytes[start..start + 3], &[1, 155, 0xff]);
    let p = &bytes[start + LIST..start + LIST + MEMBER];
    assert_eq!(p[0], 155);
    assert_eq!(&p[2..6], &[33, 43, 0, 0]);
    assert_eq!(p[31], 5);
    assert_eq!(p[32], 0);
    assert_eq!(&p[24..27], &[30, 0, 0]);
    assert!(p[23] <= 35);
    assert!(hp(p) > 0 && hp(p) <= u16::from_be_bytes([p[36], p[37]]));
    p
}

fn hp(p: &[u8]) -> u16 {
    u16::from_be_bytes([p[34], p[35]])
}

fn experience(p: &[u8]) -> u32 {
    u32::from_be_bytes([0, p[8], p[9], p[10]])
}

// Match the visible selection only, never a stale copy from the menu buffer.
fn selected(ram: &[u8], cursor: usize, word: &[u8]) -> bool {
    ram[cursor] == 0xed
        && word
            .iter()
            .enumerate()
            .all(|(i, ch)| ram[cursor + 1 + i] == 0x80 + (*ch - b'A'))
}

fn starter(core: &mut Runtime) {
    position(core, 7, 3, 3);
    walk(core, RIGHT, 70, 24);
    walk(core, UP, 65, 140);
    position(core, 6, 9, 1);
    // Set the weekday in the conversation downstairs and leave home.
    walk(core, DOWN, 95, 60);
    presses(core, A, 95, 20);
    presses(core, B, 30, 20);
    walk(core, LEFT, 52, 28);
    walk(core, DOWN, 94, 38);
    walk(core, RIGHT, 36, 24);
    walk(core, DOWN, 100, 140);
    walk(core, LEFT, 18, 24);
    walk(core, DOWN, 25, 140);
    position(core, 4, 13, 6);
    walk(core, LEFT, 118, 24);
    walk(core, UP, 70, 150);
    position(core, 5, 4, 3);
    presses(core, A, 65, 20);
    presses(core, B, 10, 20);
    walk(core, DOWN, 38, 22);
    walk(core, RIGHT, 36, 24);
    walk(core, UP, 4, 24);
    position(core, 5, 6, 4);
    assert_eq!(core.read_memory().unwrap()[PARTY], 0);
    presses(core, A, 22, 20);
    presses(core, B, 75, 20);
    presses(core, A, 50, 20);
    presses(core, B, 10, 20);
    walk(core, DOWN, 112, 90);
    position(core, 5, 5, 8);
    let ram = core.read_memory().unwrap();
    let before = member(&ram, PARTY);
    assert_eq!(experience(before), 135);
    assert_eq!(before[23], 35);
    assert_eq!(hp(before), u16::from_be_bytes([before[36], before[37]]));
}

fn battle(core: &mut Runtime) {
    presses(core, B, 35, 20);
    walk(core, DOWN, 90, 100);
    position(core, 4, 6, 4);
    walk(core, LEFT, 132, 35);
    walk(core, DOWN, 62, 24);
    walk(core, LEFT, 220, 22);
    position(core, 3, 49, 8);
    walk(core, LEFT, 126, 160);
    walk(core, DOWN, 116, 80);
    position(core, 3, 44, 15);
    walk(core, LEFT, 175, 300);
    presses(core, A, 24, 20);
    position(core, 3, 38, 15);
    walk(core, RIGHT, 120, 60);
    walk(core, UP, 120, 60);
    walk(core, DOWN, 120, 300);
    presses(core, A, 12, 20);
    assert!(selected(&core.read_memory().unwrap(), 0x4c1, b"FIGHT"));
    let mut saw_tackle = false;
    for _ in 0..180 {
        presses(core, A, 1, 20);
        let ram = core.read_memory().unwrap();
        saw_tackle |= selected(&ram, 0x4a9, b"TACKLE");
        if experience(&ram[PARTY + LIST..]) > 135 {
            break;
        }
    }
    assert!(saw_tackle);
    presses(core, B, 36, 20);
}

#[test]
#[ignore = "Requires private gold-en.rom and silver-en.rom and the trusted native bridge"]
fn starter_and_first_battle_survive_cold_continue() {
    fixtures(JOHTO, |fixture| {
        let blank = fixture.platform.blank_save();
        let mut intro = fixture.open(&blank);
        intro.run(&[0; 300], false).unwrap();
        presses(&mut intro, A, 260, 20);
        save_screens(&mut intro, 15);
        let bedroom = confirm(&mut intro);
        drop(intro);

        let mut core = fixture.open(&bedroom);
        continue_to_room(&mut core);
        starter(&mut core);
        let start = core.read_memory().unwrap();
        let before = member(&start, PARTY);
        battle(&mut core);
        let finish = core.read_memory().unwrap();
        let after = member(&finish, PARTY);
        assert_eq!(&finish[MAP..MAP + 2], &[24, 3]);
        assert!(before[6..8] == after[6..8] && before[21..23] == after[21..23]);
        assert!(experience(after) > experience(before));
        assert!(after[23] < before[23]);
        assert!(hp(after) < hp(before));

        presses(&mut core, START, 1, 80);
        presses(&mut core, DOWN, 4, 20);
        assert!(selected(&core.read_memory().unwrap(), 0x473, b"SAVE"));
        presses(&mut core, A, 1, 120);
        presses(&mut core, A, 18, 20);
        let saved = confirm(&mut core);
        drop(core);
        johto::matching_copies(&saved);
        assert!(member(&saved, SAVED_PARTY) == after);
        let mut reopened = fixture.open(&saved);
        continue_to_room(&mut reopened);
        let restored = reopened.read_memory().unwrap();
        assert!(restored[MAP..MAP + 4] == finish[MAP..MAP + 4]);
        assert!(member(&restored, PARTY) == after);
        let x = restored[MAP + 3];
        let y = restored[MAP + 2];
        walk(&mut reopened, RIGHT, 14, 40);
        position(&mut reopened, 3, x + 1, y);
        eprintln!(
            "{}: starter, Route 29 battle, both save checksums and cold party match with movement",
            fixture.id
        );
    });
}
