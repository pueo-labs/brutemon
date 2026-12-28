//! Standard and pharmacy counters in English Crystal 1.1. Walk the object
//! event scripts, never search arbitrary ROM bytes for a Mart opcode.
//! Addresses are from the Crystal 1.1 symbols. Record widths and command IDs
//! follow pret/pokecrystal 96e5274 (map and script macros, item attributes).

use crate::{
    Result,
    game::{crystal_facts::CRYSTAL_FLAGS, methods},
    story::StoryFacts,
    world::{CRYSTAL_MAP_GROUP_POINTERS, MapKey},
};

/// One counter can have several mutually exclusive inventories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shop {
    pub map: MapKey,
    /// Clerk tile, not the tile where the shopper should stand.
    pub clerk: (u8, u8),
    /// Item ID and unit price, in display order.
    pub items: Vec<(u8, u16)>,
    requires: Vec<(&'static str, bool)>,
}

impl Shop {
    /// A missing flag cannot select either branch, including the false one.
    pub fn available(&self, facts: Option<&StoryFacts>) -> bool {
        self.requires
            .iter()
            .all(|&(name, value)| facts.and_then(|facts| facts.flag(name)) == Some(value))
    }

    #[cfg(test)]
    pub(crate) fn unconditional(map: MapKey, items: Vec<(u8, u16)>) -> Self {
        Self {
            map,
            clerk: (1, 3),
            items,
            requires: vec![],
        }
    }
}

const BANK: usize = 0x4000;
const MART_BANK: u8 = 5;
const MARTS: u16 = 0x60a9;
const MART_COUNT: u16 = 34;
const ITEM_ATTRIBUTES: u16 = 0x67c1;

// Return at most the rest of one bank. A truncated list must not spill
// into the next bank even if the ROM itself has plenty of bytes left.
fn at(rom: &[u8], bank: u8, address: u16) -> Result<&[u8]> {
    if bank == 0 || !(0x4000..0x8000).contains(&address) {
        return Err("Invalid banked Crystal shop pointer".into());
    }
    let start = usize::from(bank) * BANK;
    rom.get(start + usize::from(address) - BANK..start + BANK)
        .ok_or_else(|| "Truncated Crystal shop bank".into())
}

fn word(data: &[u8], offset: usize) -> Result<u16> {
    let bytes = data
        .get(offset..offset + 2)
        .ok_or("Truncated Crystal shop record")?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn stock(rom: &[u8], index: u16) -> Result<Vec<(u8, u16)>> {
    if index >= MART_COUNT {
        return Err("Invalid Crystal Mart index".into());
    }
    let table = at(rom, MART_BANK, MARTS)?;
    let list = at(rom, MART_BANK, word(table, usize::from(index) * 2)?)?;
    let n = usize::from(list[0]);
    if n == 0 || list.get(n + 1) != Some(&0xff) {
        return Err("Invalid Crystal Mart list length".into());
    }
    let attrs = at(rom, 1, ITEM_ATTRIBUTES)?;
    let mut entries = Vec::with_capacity(n);
    for &item in &list[1..=n] {
        if item == 0 || item == 0xff || entries.iter().any(|&(id, _)| id == item) {
            return Err("Invalid Crystal Mart item".into());
        }
        let price = word(attrs, usize::from(item - 1) * 7)?;
        if price == 0 {
            return Err("Invalid Crystal Mart price".into());
        }
        entries.push((item, price));
    }
    Ok(entries)
}

fn objects(rom: &[u8], map: MapKey) -> Result<(u8, &[u8])> {
    let (bank, ptr) = CRYSTAL_MAP_GROUP_POINTERS;
    let groups = at(rom, bank, ptr)?;
    let headers = at(rom, bank, word(groups, usize::from(map.group - 1) * 2)?)?;
    let header = headers
        .get(usize::from(map.map_id - 1) * 9..)
        .ok_or("Missing Crystal map header")?;
    let attrs = at(
        rom,
        *header.first().ok_or("Missing Crystal attribute bank")?,
        word(header, 3)?,
    )?;
    let events = word(attrs, 9)?;
    let scripts = attrs[6];
    let mut data = at(rom, scripts, events)?
        .get(2..)
        .ok_or("Truncated Crystal events")?;
    for width in [5, 8, 5] {
        // warp, coordinate, background
        let (&count, rest) = data.split_first().ok_or("Missing Crystal event count")?;
        data = rest
            .get(usize::from(count) * width..)
            .ok_or("Truncated Crystal event list")?;
    }
    let (&count, rest) = data.split_first().ok_or("Missing Crystal object count")?;
    Ok((
        scripts,
        rest.get(..usize::from(count) * 13)
            .ok_or("Truncated Crystal objects")?,
    ))
}

fn counters(
    rom: &[u8],
    bank: u8,
    script: &[u8],
    map: MapKey,
    clerk: (u8, u8),
    out: &mut Vec<Shop>,
) -> Result<()> {
    // Optional faceplayer, then opentext. Only follow simple event tests
    // and local jumps. No unsupported action, callback or gift is simulated.
    let script = script.strip_prefix(&[0x6b]).unwrap_or(script);
    let Some(script) = script.strip_prefix(&[0x47]) else {
        return Ok(());
    };
    let mut pending = vec![(script, Vec::new())];
    // Goldenrod's nested decisions need at most nine steps. A total
    // step bound also limits branching and breaks malformed cycles.
    for _ in 0..16 {
        let Some((code, mut requires)) = pending.pop() else {
            return Ok(());
        };
        match code {
            [0x94, 0 | 3, lo, hi, 0x49, 0x91, ..] => {
                let items = stock(rom, u16::from_le_bytes([*lo, *hi]))?;
                out.push(Shop {
                    map,
                    clerk,
                    items,
                    requires,
                });
            }
            [0x03, lo, hi, ..] => {
                pending.push((at(rom, bank, u16::from_le_bytes([*lo, *hi]))?, requires))
            }
            [0x31, lo, hi, op @ (0x08 | 0x09), a, b, rest @ ..] => {
                let id = u16::from_le_bytes([*lo, *hi]);
                let Some(flag) = CRYSTAL_FLAGS
                    .iter()
                    .find(|f| f.id == id && f.group != crate::story::FlagGroup::VisitedSpawn)
                else {
                    continue;
                };
                let target = at(rom, bank, u16::from_le_bytes([*a, *b]))?;
                let on_true = *op == 0x09;
                let mut taken = requires.clone();
                taken.push((flag.name, on_true));
                pending.push((target, taken));
                requires.push((flag.name, !on_true));
                pending.push((rest, requires));
            }
            _ => {}
        }
    }
    if pending.is_empty() {
        Ok(())
    } else {
        Err("Crystal Mart script exceeds traversal budget".into())
    }
}

/// Caller verifies exact English Crystal 1.1 identity first. Exclude timed
/// or event-hidden sellers, whose presence requires further observation.
pub(crate) fn read(rom: &[u8]) -> Result<Vec<Shop>> {
    let mut out = Vec::new();
    for &(group, id, _) in methods::crystal_maps() {
        let map = MapKey::new(group, id);
        let (bank, records) = objects(rom, map)?;
        for record in records.as_chunks::<13>().0 {
            if record[7] & 0xf != 0 || record[5..7] != [0xff; 2] || record[11..13] != [0xff; 2] {
                continue;
            }
            let addr = word(record, 9)?;
            // Common fixed-bank scripts have no direct Mart inventory.
            if addr < 0x4000 {
                continue;
            }
            let script = at(rom, bank, addr)?;
            let (Some(x), Some(y)) = (record[2].checked_sub(4), record[1].checked_sub(4)) else {
                continue;
            };
            counters(rom, bank, script, map, (x, y), &mut out)?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_follows_the_script_and_unit_price() {
        let map = MapKey::new(1, 1);
        let mut rom = vec![0; BANK * 6];
        let table = BANK * 4 + usize::from(MARTS);
        rom[table..table + 2].copy_from_slice(&0x4100u16.to_le_bytes());
        let list = BANK * 5 + 0x100;
        rom[list..list + 3].copy_from_slice(&[1, 7, 0xff]);
        let price = usize::from(ITEM_ATTRIBUTES) + 6 * 7;
        rom[price..price + 2].copy_from_slice(&876u16.to_le_bytes());
        let mut shops = vec![];
        let script = [0x47, 0x94, 0, 0, 0, 0x49, 0x91];
        counters(&rom, 5, &script, map, (1, 3), &mut shops).unwrap();
        assert_eq!(shops, [Shop::unconditional(map, vec![(7, 876)])]);
        rom[price..price + 2].copy_from_slice(&123u16.to_le_bytes());
        assert_eq!(stock(&rom, 0).unwrap(), [(7, 123)]);
        rom[list + 2] = 0;
        assert!(stock(&rom, 0).is_err());
        assert!(stock(&rom, MART_COUNT).is_err());
        assert!(read(&rom).is_err());
    }

    #[test]
    fn no_scanning_past_unknown_commands_or_looping_on_cycles() {
        let mut rom = vec![0; BANK * 3];
        let map = MapKey::new(1, 1);
        let mut shops = vec![];
        counters(
            &rom,
            1,
            &[0x47, 0x91, 0x94, 0, 0, 0, 0x49, 0x91],
            map,
            (1, 2),
            &mut shops,
        )
        .unwrap();
        assert!(shops.is_empty());
        rom[BANK..BANK + 3].copy_from_slice(&[3, 0, 0x40]);
        assert!(counters(&rom, 1, &[0x47, 3, 0, 0x40], map, (1, 2), &mut shops).is_err());
        assert!(word(at(&rom, 1, 0x7fff).unwrap(), 0).is_err());
    }

    #[test]
    #[ignore = "Requires a private English Crystal 1.1 fixture"]
    fn real_crystal_mart_inventories() {
        use crate::game::{
            CRYSTAL_SHA256,
            crystal_care::{ITEM_POKE_BALL, ITEM_SUPER_POTION},
            sha256,
        };
        let rom = std::fs::read(
            std::env::var_os("POKEBRUTE_CRYSTAL_ROM").expect("set POKEBRUTE_CRYSTAL_ROM"),
        )
        .unwrap();
        assert_eq!(sha256(&rom), CRYSTAL_SHA256);
        let shops = read(&rom).unwrap();
        let by_name = |name: &str| {
            shops
                .iter()
                .filter(|s| methods::map_name(s.map.group, s.map.map_id) == Some(name))
                .collect::<Vec<_>>()
        };
        assert_eq!(shops.len(), 31);
        let goldenrod = by_name("GOLDENROD_DEPT_STORE_2F");
        assert_eq!(goldenrod.len(), 2);
        assert_ne!(goldenrod[0].clerk, goldenrod[1].clerk);
        let ecruteak = by_name("ECRUTEAK_MART");
        assert_eq!(ecruteak.len(), 1);
        assert!(ecruteak[0].available(None));
        assert!(ecruteak[0].items.contains(&(ITEM_SUPER_POTION, 700)));
        let cherry = by_name("CHERRYGROVE_MART");
        assert_eq!(cherry.len(), 2);
        let mut facts = StoryFacts::default();
        assert!(!cherry.iter().any(|s| s.available(Some(&facts))));
        for given in [false, true] {
            facts.flags.insert("gave_mystery_egg".into(), given);
            let mut eligible = cherry.iter().filter(|s| s.available(Some(&facts)));
            assert_eq!(
                eligible
                    .next()
                    .unwrap()
                    .items
                    .contains(&(ITEM_POKE_BALL, 200)),
                given
            );
            assert!(eligible.next().is_none());
        }
        let fifth = by_name("GOLDENROD_DEPT_STORE_5F");
        assert_eq!(fifth.len(), 4);
        for a in [false, true] {
            for b in [false, true] {
                facts.flags.insert("got_tm02_headbutt".into(), a);
                facts.flags.insert("got_tm08_rock_smash".into(), b);
                assert_eq!(
                    fifth.iter().filter(|s| s.available(Some(&facts))).count(),
                    1
                );
            }
        }
    }
}
