//! Read-only checks of the exact English new-game traces only.
//! See docs/coverage-plan.md for layout references and evidence limits.
//! These functions do not select a playable build or write any data.

pub mod johto {
    const START: usize = 0x2009;
    const END: usize = 0x2d69;
    const PARTY: usize = 0x288a;
    const MAP: usize = 0x2868;

    fn word(bytes: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([bytes[at], bytes[at + 1]])
    }

    fn sum(bytes: &[u8]) -> u16 {
        bytes.iter().fold(0, |s, &b| s.wrapping_add(u16::from(b)))
    }

    // Player blocks 1, 2, 3, current map and Pokémon data, in logical
    // order. In English Gold and Silver block 2 begins at 0x3d96.
    fn backup(save: &[u8]) -> Vec<u8> {
        [
            &save[0x15c7..0x17ed],
            &save[0x3d96..0x3f40],
            &save[0x0c6b..0x10e8],
            &save[0x7e39..0x7e6d],
            &save[0x10e8..0x15c7],
        ]
        .concat()
    }

    fn check(save: &[u8], primary_valid: bool) -> Vec<u8> {
        assert_eq!(save.len(), 0x8000);
        for (first, last) in [(0x2008, 0x2d6b), (0x7e38, 0x7e6f)] {
            assert_eq!((save[first], save[last]), (99, 127));
        }
        let other = backup(save);
        assert_eq!(other.len(), END - START);
        assert!(sum(&other) == word(save, 0x7e6d), "invalid backup checksum");
        assert_eq!(sum(&save[START..END]) == word(save, END), primary_valid);
        other
    }

    pub fn matching_copies(save: &[u8]) {
        let other = check(save, true);
        assert!(other == save[START..END], "completed save copies differ");
    }

    fn completed(save: &[u8]) {
        matching_copies(save);
        assert_eq!(save[0xc60], 0, "RTC status flags");
        assert_eq!(save[0x2724], 0, "current box");
        // Each empty list has count 0 and a species terminator. Check both
        // the active box and the seven boxes in each of two storage banks.
        for offset in [PARTY, 0x2d6c] {
            assert_eq!(&save[offset..offset + 2], &[0, 255]);
        }
        for bank in [0x4000, 0x6000] {
            for i in 0..7 {
                let offset = bank + i * 0x450;
                assert_eq!(&save[offset..offset + 2], &[0, 255]);
            }
        }
        assert_eq!(&save[0x23e4..0x23e6], &[0, 0], "badges");
        assert!(save[0x2055..=0x2057].iter().all(|&b| b < 60));
    }

    fn clock(save: &[u8]) -> i32 {
        let [day, hour, min, sec] = save[0x2048..0x204c] else {
            unreachable!()
        };
        assert!(hour < 24 && min < 60 && sec < 60);
        ((i32::from(day) * 24 + i32::from(hour)) * 60 + i32::from(min)) * 60 + i32::from(sec)
    }

    fn movement(first: &[u8], second: &[u8]) {
        assert!(
            first[START..START + 13] == second[START..START + 13],
            "trainer changed"
        );
        assert!(
            first[0x2044..0x2048] == second[0x2044..0x2048],
            "initial clock changed"
        );
        assert!(
            second[0x2053..0x2058] > first[0x2053..0x2058],
            "play timer stalled"
        );
        assert!(
            first[MAP..MAP + 3] == second[MAP..MAP + 3],
            "map or row changed"
        );
        assert_eq!(first[MAP + 3].checked_sub(1), Some(second[MAP + 3]));
    }

    pub fn same_core(first: &[u8], later: &[u8]) {
        completed(first);
        completed(later);
        movement(first, later);
        assert!(clock(later) > clock(first), "same-core clock stalled");
    }

    pub fn cold(id: &str, first: &[u8], interrupted: &[u8], repaired: &[u8], second: &[u8]) {
        completed(first);
        completed(second);
        movement(first, second);
        // A cold boot can update the timer when it refreshes a redundant
        // record. Compare the earlier trainer, map and party, not every byte.
        let prior = check(interrupted, false);
        let restored = check(repaired, true);
        for r in [START..START + 13, MAP..MAP + 4, PARTY..END] {
            let relative = r.start - START..r.end - START;
            assert!(prior[relative.clone()] == first[r.clone()]);
            assert!(restored[relative] == first[r.clone()]);
            assert!(repaired[r.clone()] == first[r]);
        }
        // Report the signed difference independently. The native bridge
        // exports SRAM without the MBC3 footer and resets its time origin.
        let delta = clock(second) - clock(first);
        eprintln!(
            "{id}: saved RTC delta across cold restart {delta:+} s, clock continuity unqualified"
        );
    }
}

pub mod advance {
    const SECTOR: usize = 0x1000;
    const DATA: usize = 0xf80;
    const COUNT: usize = 14;
    const SLOT: usize = COUNT * SECTOR;
    const STORAGE: usize = 0x83d0;

    struct Layout {
        player: usize,
        world: usize,
        party: usize,
    }

    fn layout(id: &str) -> Layout {
        match id {
            "firered-en-1.1" | "leafgreen-en-1.1" => Layout {
                player: 0xf24,
                world: 0x3d68,
                party: 0x34,
            },
            "ruby-en-1.2" | "sapphire-en-1.2" => Layout {
                player: 0x890,
                world: 0x3ac0,
                party: 0x234,
            },
            _ => panic!("unknown planned flash layout"),
        }
    }

    fn word(b: &[u8]) -> u32 {
        u32::from_le_bytes(b[..4].try_into().unwrap())
    }

    // Check the exact counters and rotation produced by this pair of new
    // saves. No attempt to select a winner on arbitrary or wrapped counters.
    fn sections<'a>(slot: &'a [u8], counter: u32, layout: &Layout) -> [&'a [u8]; COUNT] {
        let mut found: [&[u8]; COUNT] = [&[]; COUNT];
        for (index, block) in slot.as_chunks::<SECTOR>().0.iter().enumerate() {
            if word(&block[0xff8..]) != 0x08012025 {
                continue;
            }
            let id = usize::from(u16::from_le_bytes([block[0xff4], block[0xff5]]));
            assert!(
                id < COUNT && found[id].is_empty(),
                "duplicate or invalid section"
            );
            assert_eq!(word(&block[0xffc..]), counter);
            assert_eq!((id + counter as usize) % COUNT, index);
            let size = match id {
                0 => layout.player,
                4 => layout.world - 3 * DATA,
                13 => STORAGE - 8 * DATA,
                _ => DATA,
            };
            let (words, rest) = block[..size].as_chunks::<4>();
            assert!(rest.is_empty());
            let total = words.iter().fold(0u32, |s, b| s.wrapping_add(word(b)));
            let stored = u16::from_le_bytes([block[0xff6], block[0xff7]]);
            assert!(
                stored == (total as u16).wrapping_add((total >> 16) as u16),
                "invalid checksum for section {id}"
            );
            found[id] = &block[..size];
        }
        found
    }

    // Check one known slot from a short new-game trace. The caller
    // distinguishes complete records from an interrupted write.
    pub fn slot<'a>(id: &str, flash: &'a [u8], counter: u32) -> [&'a [u8]; COUNT] {
        assert_eq!(flash.len(), 0x20000);
        assert!((1..=3).contains(&counter));
        let offset = (counter as usize % 2) * SLOT;
        sections(&flash[offset..offset + SLOT], counter, &layout(id))
    }

    pub fn cold(id: &str, first: &[u8], interrupted: &[u8], second: &[u8]) {
        let layout = layout(id);
        assert!(first[..SLOT].iter().all(|&b| b == 0xff));
        let previous = &first[SLOT..2 * SLOT];
        assert!(previous == &interrupted[SLOT..2 * SLOT]);
        assert!(previous == &second[SLOT..2 * SLOT]);
        let original = sections(previous, 1, &layout);
        let partial = sections(&interrupted[..SLOT], 2, &layout);
        let latest = sections(&second[..SLOT], 2, &layout);
        let written = partial.iter().filter(|section| !section.is_empty()).count();
        assert!(
            (1..COUNT).contains(&written),
            "expected an incomplete second slot"
        );
        for (early, complete) in partial.iter().zip(&latest) {
            assert!(
                early.is_empty() || early == complete,
                "committed section changed"
            );
        }
        for saved in [&original, &latest] {
            assert!(saved.iter().all(|s| !s.is_empty()), "incomplete save");
            assert!(saved[0][0x10..=0x12].iter().all(|&b| b < 60));
            assert_eq!(saved[1][layout.party], 0, "expected empty party");
            let boxes = saved[5..].concat();
            assert_eq!(boxes.len(), STORAGE);
            assert_eq!(boxes[0], 0);
            assert!(
                boxes[4..4 + 14 * 30 * 80].iter().all(|&b| b == 0),
                "expected empty PC"
            );
        }
        assert!(
            original[0][..9] == latest[0][..9] && original[0][10..14] == latest[0][10..14],
            "trainer changed"
        );
        // This bounded route stays below one hour.
        assert!(original[0][14..16] == [0, 0] && latest[0][14..16] == [0, 0]);
        assert!(
            latest[0][16..19] > original[0][16..19],
            "play timer stalled"
        );
        assert!(original[1][2..6] == latest[1][2..6], "map or row changed");
        let x = |section: &[u8]| u16::from_le_bytes([section[0], section[1]]);
        assert_eq!(x(original[1]).checked_sub(1), Some(x(latest[1])));
        eprintln!("{id}: {written} of 14 new flash sections committed at interruption");
    }
}
