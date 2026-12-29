//! English Crystal 1.1 base encounter tables and machine compatibility.
//!
//! Layouts use the pinned pokecrystal11.sym addresses documented in game.rs.
//! The caller verifies the complete ROM first. These are ordinary table
//! candidates, subject to terrain, access, Repel, swarm and story checks.

use crate::{
    Result,
    game::methods,
    observation::TimeOfDay,
    world::{CRYSTAL_MAP_GROUP_POINTERS, MapKey},
};

#[derive(serde::Serialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Method {
    Grass,
    Surf,
    OldRod,
    GoodRod,
    SuperRod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encounter {
    pub map: MapKey,
    pub method: Method,
    pub species: u8,
    /// Base level. Surf can add up to four.
    pub level: u8,
    /// Whole percentage points conditional on a normal encounter or a bite.
    /// This is for ranking, not a per-step or per-cast probability.
    pub weight: u8,
}

#[derive(Debug, Clone)]
pub struct Habitats {
    periods: [Vec<Encounter>; 3],
    moves: [u8; 57],
    masks: Vec<u64>,
}

impl Habitats {
    pub(crate) fn machine_move(&self, slot: u8) -> Option<u8> {
        self.moves
            .get(usize::from(slot.checked_sub(1)?))
            .copied()
            .filter(|id| *id != 0)
    }

    /// One-based bag slot in the TM/HM pocket.
    pub(crate) fn hm_slot(&self, id: u8) -> Option<u8> {
        self.moves[50..]
            .iter()
            .position(|&m| id != 0 && id == m)
            .map(|index| 51 + index as u8)
    }

    #[cfg(test)]
    pub(crate) fn synthetic(rows: Vec<Encounter>, learners: &[u8]) -> Self {
        let mut masks = vec![0; 251];
        let mut moves = [0; 57];
        moves[52] = crate::game::crystal_care::MOVE_SURF;
        for &species in learners {
            masks[usize::from(species) - 1] = 1 << 52;
        }
        Self {
            periods: std::array::from_fn(|_| rows.clone()),
            moves,
            masks,
        }
    }

    /// None for invalid species or moves outside TM01..HM07 (including tutors).
    pub fn can_learn(&self, species: u8, move_id: u8) -> Option<bool> {
        let bit = self.moves.iter().position(|&id| id != 0 && id == move_id)?;
        let mask = self.masks.get(usize::from(species.checked_sub(1)?))?;
        Some(mask & (1 << bit) != 0)
    }

    pub fn encounters(&self, time: TimeOfDay) -> impl Iterator<Item = Encounter> + '_ {
        let index = match time {
            TimeOfDay::Morning => 0,
            TimeOfDay::Day => 1,
            TimeOfDay::Night => 2,
        };
        self.periods[index].iter().copied()
    }
}

fn add(rows: &mut Vec<Encounter>, slot: Encounter) -> Result<()> {
    if !(1..=251).contains(&slot.species) || !(1..=100).contains(&slot.level) || slot.weight == 0 {
        return Err("Invalid Crystal encounter slot".into());
    }
    if let Some(existing) = rows
        .iter_mut()
        .rev()
        .take_while(|r| r.map == slot.map && r.method == slot.method)
        .find(|r| r.level == slot.level && r.species == slot.species)
    {
        existing.weight = existing
            .weight
            .checked_add(slot.weight)
            .ok_or("Invalid slot weights")?;
    } else {
        rows.push(slot);
    }
    Ok(())
}

// Read a bank-local pointer and reject addresses outside the switchable window.
fn pointer(bytes: &[u8]) -> Result<usize> {
    let address = u16::from_le_bytes([bytes[0], bytes[1]]);
    if !(0x4000..0x8000).contains(&address) {
        return Err("Crystal table pointer outside ROM bank".into());
    }
    Ok(usize::from(address - 0x4000))
}

// Grass includes caves. Three time periods with seven slots each, or one
// all-day water table of three slots. A record begins with map and rates.
fn walking(
    periods: &mut [Vec<Encounter>; 3],
    table: &[u8],
    method: Method,
    odds: &[u8],
) -> Result<()> {
    let count = if method == Method::Grass { 3 } else { 1 };
    let slots = odds.len() / 2;
    let size = 2 + count * (1 + slots * 2);
    let Some((&0xff, data)) = table.split_last() else {
        return Err("Missing Crystal encounter terminator".into());
    };
    if !data.len().is_multiple_of(size) {
        return Err("Truncated Crystal encounter table".into());
    }
    for record in data.chunks_exact(size) {
        let map = MapKey {
            group: record[0],
            map_id: record[1],
        };
        methods::map_name(map.group, map.map_id).ok_or("Invalid encounter map")?;
        for (period, rows) in periods.iter_mut().enumerate() {
            let index = period % count;
            if record[2 + index] == 0 {
                continue;
            }
            let base = 2 + count + index * slots * 2;
            let mut previous = 0;
            for pair in odds.as_chunks::<2>().0 {
                let offset = usize::from(pair[1]);
                if offset >= slots * 2 || !offset.is_multiple_of(2) || pair[0] <= previous {
                    return Err("Invalid Crystal encounter thresholds".into());
                }
                add(
                    rows,
                    Encounter {
                        map,
                        method,
                        level: record[base + offset],
                        species: record[base + offset + 1],
                        weight: pair[0] - previous,
                    },
                )?;
                previous = pair[0];
            }
            if previous != 100 {
                return Err("Incomplete Crystal encounter distribution".into());
            }
        }
    }
    Ok(())
}

fn fishing(periods: &mut [Vec<Encounter>; 3], maps: &[u8], bank: &[u8]) -> Result<()> {
    let (_, groups) = CRYSTAL_MAP_GROUP_POINTERS;
    let groups = usize::from(groups - 0x4000);
    for &(group, map_id, _) in methods::crystal_maps() {
        let map = MapKey { group, map_id };
        let index = groups + 2 * usize::from(group - 1);
        let header = pointer(&maps[index..index + 2])? + 9 * usize::from(map_id - 1);
        let fish = *maps.get(header + 8).ok_or("Truncated Crystal map header")?;
        if fish == 0 {
            continue;
        }
        if fish > 13 {
            return Err("Invalid Crystal fish group".into());
        }
        // FishGroups (24:6488) stores bite threshold, then three near pointers.
        let entry = 0x2488 + 7 * usize::from(fish - 1);
        if bank[entry] == 0 {
            continue;
        }
        for (i, method) in [Method::OldRod, Method::GoodRod, Method::SuperRod]
            .into_iter()
            .enumerate()
        {
            let start = pointer(&bank[entry + 1 + 2 * i..entry + 3 + 2 * i])?;
            let count = if method == Method::OldRod { 3 } else { 4 };
            let slots = bank
                .get(start..start + count * 3)
                .ok_or("Truncated Crystal fishing table")?;
            let mut previous = 0;
            for row in slots.as_chunks::<3>().0 {
                // Inclusive thresholds cover 0..=255. Round cumulative weights
                // so the displayed shares still partition one hundred points.
                let cumulative = (((u16::from(row[0]) + 1) * 100 + 128) / 256) as u8;
                let weight = cumulative
                    .checked_sub(previous)
                    .ok_or("Invalid fishing threshold")?;
                for (period, rows) in periods.iter_mut().enumerate() {
                    let (species, level) = if row[1] == 0 {
                        if row[2] >= 22 {
                            return Err("Invalid Crystal timed fish index".into());
                        }
                        // TimeFishGroups (24:666f). Morning shares the day column.
                        let slot = 0x266f + 4 * usize::from(row[2]) + 2 * usize::from(period == 2);
                        (bank[slot], bank[slot + 1])
                    } else {
                        (row[1], row[2])
                    };
                    add(
                        rows,
                        Encounter {
                            map,
                            method,
                            species,
                            level,
                            weight,
                        },
                    )?;
                }
                previous = cumulative;
            }
            if slots.last_chunk::<3>().map(|s| s[0]) != Some(255) {
                return Err("Incomplete Crystal fishing distribution".into());
            }
        }
    }
    Ok(())
}

pub(crate) fn read(rom: &[u8]) -> Result<Habitats> {
    let bank = |id: u8| {
        let start = usize::from(id) * 0x4000;
        rom.get(start..start + 0x4000)
            .ok_or("Truncated Crystal habitat data")
    };
    // TMHMMoves (04:567a). Stop before the three tutor moves.
    let moves: [u8; 57] = bank(4)?[0x167a..0x167a + 57].try_into()?;
    for (i, id) in moves.iter().enumerate() {
        if !(1..=251).contains(id) || moves[..i].contains(id) {
            return Err("Invalid Crystal machine move".into());
        }
    }
    // BaseData (14:5424). Eight little-endian compatibility bytes per record.
    let mut masks = Vec::with_capacity(251);
    for (i, row) in bank(0x14)?[0x1424..0x1424 + 251 * 32]
        .as_chunks::<32>()
        .0
        .iter()
        .enumerate()
    {
        if usize::from(row[0]) != i + 1 {
            return Err("Invalid Crystal species record".into());
        }
        masks.push(u64::from_le_bytes(row[24..32].try_into()?));
    }
    let mut periods = std::array::from_fn(|_| Vec::new());
    let wild = bank(0x0a)?;
    // Johto and Kanto. The separate swarm tables are conditional replacements.
    for region in [&wild[0x25e9..0x311d], &wild[0x3274..0x37f7]] {
        walking(&mut periods, region, Method::Grass, &wild[0x21cb..0x21d9])?;
    }
    for region in [&wild[0x311d..0x3274], &wild[0x37f7..0x38d0]] {
        walking(&mut periods, region, Method::Surf, &wild[0x21d9..0x21df])?;
    }
    fishing(
        &mut periods,
        bank(CRYSTAL_MAP_GROUP_POINTERS.0)?,
        bank(0x24)?,
    )?;
    Ok(Habitats {
        periods,
        moves,
        masks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{
        Game,
        crystal_care::{MOVE_CUT, MOVE_STRENGTH, MOVE_SURF, MOVE_WATERFALL, MOVE_WHIRLPOOL},
        methods::{FishSwarm, Rod},
    };

    #[test]
    fn walking_uses_period_rates_and_merges_only_same_level() {
        let mut periods = std::array::from_fn(|_| Vec::new());
        let odds = [60, 0, 100, 2];
        let table = [1, 1, 5, 0, 5, 6, 40, 6, 40, 1, 22, 2, 20, 7, 40, 8, 40, 255];
        walking(&mut periods, &table, Method::Grass, &odds).unwrap();
        assert_eq!(periods[0].len(), 1);
        assert_eq!(periods[0][0].weight, 100);
        assert!(periods[1].is_empty());
        assert_eq!((periods[2][0].level, periods[2][0].weight), (7, 60));
        assert_eq!((periods[2][1].level, periods[2][1].weight), (8, 40));
        assert!(walking(&mut periods, &table[1..], Method::Grass, &odds).is_err());
        assert!(walking(&mut periods, &table, Method::Grass, &[60, 0, 100, 4]).is_err());
        assert!(read(&[]).is_err());
        assert!(pointer(&[0, 0x80]).is_err());
    }

    #[test]
    fn compatibility_requires_valid_species_and_a_machine_bit() {
        let tables = Habitats {
            periods: Default::default(),
            moves: std::array::from_fn(|i| (i + 1) as u8),
            masks: vec![1 | (1 << 56), 0],
        };
        assert_eq!(tables.can_learn(0, 1), None);
        assert_eq!(tables.can_learn(1, 1), Some(true));
        assert_eq!(tables.can_learn(1, 56), Some(false));
        assert_eq!(tables.can_learn(1, 57), Some(true));
        assert_eq!(tables.can_learn(1, 58), None);
        assert_eq!(tables.can_learn(2, 1), Some(false));
        assert_eq!(tables.can_learn(3, 1), None);
    }

    #[test]
    fn fish_resolves_timed_slots_and_rejects_bad_bank_pointers() {
        let mut periods = std::array::from_fn(|_| Vec::new());
        let mut maps = vec![0; 0x4000];
        for i in 0..crate::world::CRYSTAL_GROUP_COUNT {
            maps[i * 2..i * 2 + 2].copy_from_slice(&0x4100u16.to_le_bytes());
        }
        maps[0x108] = 1;
        let mut bank = vec![0; 0x4000];
        bank[0x2488..0x248f].copy_from_slice(&[128, 0, 0x41, 0, 0x42, 0, 0x42]);
        bank[0x100..0x109].copy_from_slice(&[63, 1, 10, 127, 1, 10, 255, 0, 0]);
        bank[0x200..0x20c].copy_from_slice(&[63, 2, 8, 127, 2, 8, 191, 2, 8, 255, 2, 8]);
        bank[0x266f..0x2673].copy_from_slice(&[3, 10, 4, 20]);
        fishing(&mut periods, &maps, &bank).unwrap();
        assert_eq!(periods[0], periods[1]);
        assert_eq!((periods[1][1].species, periods[1][1].weight), (3, 50));
        assert_eq!((periods[2][1].species, periods[2][1].level), (4, 20));
        assert_eq!(periods[2][2].weight, 100);
        bank[0x248a] = 0x80;
        assert!(fishing(&mut periods, &maps, &bank).is_err());
    }

    #[test]
    #[ignore = "Requires the private Crystal 1.1 ROM"]
    fn private_habitats_match_machine_and_fishing_evidence() {
        let path = std::env::var_os("POKEBRUTE_CRYSTAL_ROM").expect("set POKEBRUTE_CRYSTAL_ROM");
        let rom = std::fs::read(path).unwrap();
        assert_eq!(Game::identify(&rom).unwrap(), Game::Crystal);
        let tables = read(&rom).unwrap();
        for id in [MOVE_SURF, MOVE_STRENGTH, MOVE_WATERFALL, MOVE_WHIRLPOOL] {
            assert_eq!(tables.can_learn(130, id), Some(true));
        }
        assert_eq!(tables.can_learn(155, MOVE_CUT), Some(true));
        assert_eq!(tables.can_learn(155, MOVE_SURF), Some(false));
        assert_eq!(tables.can_learn(158, MOVE_SURF), Some(true));
        assert_eq!(tables.can_learn(98, MOVE_SURF), Some(true));

        for time in [TimeOfDay::Morning, TimeOfDay::Day, TimeOfDay::Night] {
            let mut slots = std::collections::BTreeMap::new();
            for row in tables.encounters(time) {
                slots
                    .entry((row.map, row.method))
                    .or_insert_with(Vec::new)
                    .push(row);
            }
            assert!(slots.keys().any(|(_, m)| *m == Method::Grass));
            assert!(slots.keys().any(|(_, m)| *m == Method::Surf));
            for rows in slots.values() {
                assert_eq!(rows.iter().map(|r| u16::from(r.weight)).sum::<u16>(), 100);
            }
            for &(group, map_id, name) in methods::crystal_maps() {
                for (method, rod) in [
                    (Method::OldRod, Rod::Old),
                    (Method::GoodRod, Rod::Good),
                    (Method::SuperRod, Rod::Super),
                ] {
                    let key = (MapKey { group, map_id }, method);
                    let Some(fish) = methods::fish_group(name, FishSwarm::None) else {
                        assert!(!slots.contains_key(&key));
                        continue;
                    };
                    let expected =
                        methods::fish_rolls(fish, rod, time == TimeOfDay::Night).unwrap();
                    let actual = &slots[&key];
                    assert_eq!(actual.len(), expected.rolls.len());
                    for roll in expected.rolls {
                        let row = actual
                            .iter()
                            .find(|r| (r.species, r.level) == (roll.species, roll.level))
                            .unwrap();
                        assert!((u16::from(row.weight) * 256).abs_diff(roll.share * 100) <= 256);
                    }
                }
            }
        }
    }
}
