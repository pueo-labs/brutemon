//! Read-only qualification for two exact English builds, through the
//! first Route 29 encounter. Not a playable Game or save importer.
//! Only a trusted supervisor can bind cold SRAM, RTC, ROM and fresh
//! snapshots. Never derive authority or recommend input from this view.
//!
//! Layout references: pret/pokegold ram/{sram,wram,hram}.asm and
//! engine/menus/save.asm, checked against pokegold.sym and pokesilver.sym
//! on the project's symbols branch. The fields here agree on both builds.

use super::{observe::Snapshot, sha256};
use crate::Result;

pub const GOLD_SHA256: &str = "fb0016d27b1e5374e1ec9fcad60e6628d8646103b5313ca683417f52b97e7e4e";
pub const SILVER_SHA256: &str = "72b190859a59623cbef6c49d601f8de52c1d2331b4f08a8d2acc17274fc19a8c";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    Gold,
    Silver,
}

impl Edition {
    pub fn identify(rom: &[u8]) -> Result<Self> {
        match sha256(rom).as_str() {
            GOLD_SHA256 => Ok(Self::Gold),
            SILVER_SHA256 => Ok(Self::Silver),
            _ => Err("Unknown Gold or Silver build".into()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Bedroom,
    Home,
    NewBark,
    Lab,
    Route29,
}

impl Area {
    fn dimensions(self) -> [u8; 2] {
        match self {
            Self::Bedroom => [3, 4],
            Self::Home => [4, 5],
            Self::NewBark => [9, 10],
            Self::Lab => [6, 5],
            Self::Route29 => [9, 30],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Starter {
    pub species: u8,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub experience: u32,
    pub tackle_pp: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub area: Area,
    pub x: u8,
    pub y: u8,
    pub starter: Option<Starter>,
    pub potions: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Time {
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Field(Time),
    SaveSelected,
    // Only the two visible selections witnessed on this path. Never
    // expose an enemy's exact HP, moves, internal ID or hidden stats.
    WildFight { species: u8, level: u8 },
    WildTackle { species: u8, level: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    pub progress: Progress,
    pub scene: Scene,
}

// Gold and Silver have matching layouts here. All offsets are relative
// to wPlayerID or sPlayerData. This intentionally rejects other starters,
// party shapes, inventories, badges and maps until separately qualified.
fn progress(data: &[u8]) -> Option<Progress> {
    let at = |symbol: usize| symbol - 0xd1a1;
    let [24, map, y, x] = data[at(0xda00)..at(0xda04)] else {
        return None;
    };
    let area = match map {
        3 => Area::Route29,
        4 => Area::NewBark,
        5 => Area::Lab,
        6 => Area::Home,
        7 => Area::Bedroom,
        _ => return None,
    };
    let [height, width] = area.dimensions();
    if y >= height * 2
        || x >= width * 2
        || data[at(0xd57c)..at(0xd57e)] != [0, 0] // Johto and Kanto badges
        || data[at(0xd5fc)..at(0xd5fe)] != [0, 255] // Ball pocket
        || data[at(0xd8bc)] != 0
    // Active box
    {
        return None;
    }
    let potions = match data[at(0xd5b7)..at(0xd5bb)] {
        [0, 255, ..] => 0,
        [1, 18, 1, 255] => 1,
        _ => return None,
    };
    let party = &data[at(0xda22)..];
    let starter = match party[..3] {
        [0, 255, ..] if potions == 0 && area != Area::Route29 => None,
        [1, 155, 255] => {
            let p = &party[8..];
            // A level 5 Cyndaquil with Tackle and Leer, no status or PP Ups.
            let hp = word(p, 34);
            let max_hp = word(p, 36);
            let experience = u32::from_be_bytes([0, p[8], p[9], p[10]]);
            if p[0] != 155
                || p[2..6] != [33, 43, 0, 0]
                || p[31] != 5
                || p[32] != 0
                || p[23] > 35
                || p[24..27] != [30, 0, 0]
                || !(135..179).contains(&experience)
                || hp == 0
                || hp > max_hp
                || !(18..=21).contains(&max_hp)
            {
                return None;
            }
            Some(Starter {
                species: p[0],
                level: p[31],
                hp,
                max_hp,
                experience,
                tackle_pp: p[23],
            })
        }
        _ => return None,
    };
    Some(Progress {
        area,
        x,
        y,
        starter,
        potions,
    })
}

fn word(data: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([data[at], data[at + 1]])
}

// No Debug, serialization or accessor for private trainer bytes.
pub struct Reader<'a> {
    save: &'a [u8],
    progress: Progress,
}

fn hms(h: u8, m: u8, s: u8) -> Option<u32> {
    (h < 24 && m < 60 && s < 60).then(|| u32::from(h) * 3600 + u32::from(m) * 60 + u32::from(s))
}

impl<'a> Reader<'a> {
    /// Structural checks on a supervisor-verified pair's SRAM. A valid
    /// result alone cannot identify an edition, RTC origin or owner.
    pub fn new(rom: &[u8], save: &'a [u8]) -> Result<Self> {
        Edition::identify(rom)?;
        Self::checked(save)
    }

    fn checked(save: &'a [u8]) -> Result<Self> {
        if save.len() != 0x8000
            || save[0x2008] != 99
            || save[0x2d6b] != 127
            || save[0x7e38] != 99
            || save[0x7e6f] != 127
        {
            return Err("Unrecognized Johto records".into());
        }
        let primary = &save[0x2009..0x2d69];
        let backup = [
            &save[0x15c7..0x17ed],
            &save[0x3d96..0x3f40],
            &save[0x0c6b..0x10e8],
            &save[0x7e39..0x7e6d],
            &save[0x10e8..0x15c7],
        ]
        .concat();
        let sum = primary
            .iter()
            .fold(0u16, |s, &b| s.wrapping_add(u16::from(b)))
            .to_le_bytes();
        if primary != backup || save[0x2d69..0x2d6b] != sum || save[0x7e6d..0x7e6f] != sum {
            return Err("Incomplete Johto save or mismatched backup".into());
        }
        if save[0xc60] != 0
            || save[0x2055..=0x2057].iter().any(|&n| n >= 60)
            || [0x2044, 0x2048]
                .iter()
                .any(|&p| save[p] >= 140 || hms(save[p + 1], save[p + 2], save[p + 3]).is_none())
        {
            return Err("Unconfirmed Johto clock".into());
        }
        let empty = |at: usize| save[at..at + 2] == [0, 255];
        if !empty(0x2d6c)
            || ![0x4000, 0x6000]
                .iter()
                .all(|bank| (0..7).all(|i| empty(bank + i * 0x450)))
        {
            return Err("Unqualified Johto box contents".into());
        }
        let progress = progress(primary).ok_or("Unsupported Johto progress")?;
        Ok(Self { save, progress })
    }

    pub fn saved(&self) -> Progress {
        self.progress
    }

    /// Paired, consecutive samples supplied by the owning core. No stale
    /// fallback on scripted transitions, unknown menus or disagreeing fields.
    pub fn observe(&self, pair: &[Snapshot; 2]) -> Option<View> {
        let a = self.single(&pair[0])?;
        let b = self.single(&pair[1])?;
        if a != b {
            return None;
        }
        if let Scene::Field(_) = a.scene {
            let elapsed = |m: &Snapshot| hms(m.byte(0xff91), m.byte(0xff92), m.byte(0xff93));
            if elapsed(&pair[1])?.checked_sub(elapsed(&pair[0])?)? > 1
                || pair[0].byte(0xff90) != pair[1].byte(0xff90)
            {
                return None;
            }
        }
        Some(b)
    }

    fn single(&self, m: &Snapshot) -> Option<View> {
        if m.slice(0xd1a1, 13) != &self.save[0x2009..0x2016]
            || m.slice(0xd1dc, 8) != &self.save[0x2044..0x204c]
            || m.byte(0xd042) != 0
            || m.slice(0xd159, 2) != [2, 0]
            || m.byte(0xd119) != 0
        {
            return None;
        }
        // Include one complete party record. Larger lists are rejected.
        let progress = progress(m.slice(0xd1a1, 0xda22 - 0xd1a1 + 8 + 48))?;
        if let Some(saved) = self.progress.starter
            && progress.starter?.experience < saved.experience
        {
            return None;
        }
        if m.slice(0xd087, 2) != progress.area.dimensions() {
            return None;
        }
        let tiles = m.slice(0xc3a0, 360);
        let mut arrows = tiles
            .iter()
            .enumerate()
            .filter_map(|(i, &b)| (b == 0xed).then_some(i));
        let cursor = arrows.next();
        if arrows.next().is_some() {
            return None;
        }
        let selected = |at: usize, text: &[u8]| {
            cursor == Some(at)
                && tiles[at + 1..at + 1 + text.len()]
                    .iter()
                    .copied()
                    .eq(text.iter().map(|b| b + 0x3f))
        };
        let scene = match (m.byte(0xd116), m.byte(0xce85), m.slice(0xd15e, 2)) {
            (0, 0, [0, 0]) if cursor.is_none() => Scene::Field(self.clock(m)?),
            (0, 0, [1, 255]) => {
                let row = if progress.starter.is_some() { 5 } else { 3 };
                if m.slice(0xcee0, 2) != [row, 1] || !selected(11 + usize::from(row) * 40, b"SAVE")
                {
                    return None;
                }
                Scene::SaveSelected
            }
            (1, 96, [1, 255])
                if progress.area == Area::Route29
                    && m.byte(0xcfc6) == 0
                    && m.slice(0xcee0, 2) == [1, 1] =>
            {
                let starter = progress.starter?;
                let active = m.slice(0xcb0c, 20);
                if active[0] != starter.species
                    || active[2..6] != [33, 43, 0, 0]
                    || active[8..12] != [starter.tackle_pp, 30, 0, 0]
                    || active[13] != starter.level
                    || active[14] != 0
                    || word(active, 16) != starter.hp
                    || word(active, 18) != starter.max_hp
                {
                    return None;
                }
                let species = m.byte(0xd0ef);
                let level = m.byte(0xd0fc);
                if species != 161 || !matches!(level, 2 | 3) {
                    return None;
                }
                if selected(289, b"FIGHT") {
                    Scene::WildFight { species, level }
                } else if selected(265, b"TACKLE") {
                    Scene::WildTackle { species, level }
                } else {
                    return None;
                }
            }
            _ => return None,
        };
        Some(View { progress, scene })
    }

    fn clock(&self, m: &Snapshot) -> Option<Time> {
        let day = m.byte(0xd1f2);
        let hour = m.byte(0xff96);
        let minute = m.byte(0xff98);
        let offset = hms(self.save[0x2045], self.save[0x2046], self.save[0x2047])?;
        let local = hms(hour, minute, m.byte(0xff9a))?;
        let seconds = hms(m.byte(0xff91), m.byte(0xff92), m.byte(0xff93))? + offset;
        let expected = u32::from(self.save[0x2044]) + u32::from(m.byte(0xff90)) + seconds / 86400;
        let saved = hms(self.save[0x2049], self.save[0x204a], self.save[0x204b])?;
        if (day, local) < (self.save[0x2048], saved)
            || m.byte(0xff8f) != 0
            || expected >= 140
            || expected != u32::from(day)
            || local != seconds % 86400
        {
            return None;
        }
        Some(Time { day, hour, minute })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::observe::SNAPSHOT_BYTES;

    // Synthetic field layouts only, never supplied to a game or emulator.
    fn sample() -> Vec<u8> {
        let mut bytes = vec![0; 0x8000];
        for first in [0x2008, 0x7e38] {
            bytes[first] = 99;
        }
        for last in [0x2d6b, 0x7e6f] {
            bytes[last] = 127;
        }
        for first in [0x288a, 0x241f, 0x2464, 0x2d6c] {
            bytes[first + 1] = 255;
        }
        for bank in [0x4000, 0x6000] {
            for i in 0..7 {
                bytes[bank + i * 0x450 + 1] = 255;
            }
        }
        bytes[0x2868..0x286c].copy_from_slice(&[24, 7, 3, 3]);
        bytes[0x204b] = 1;
        let mut source = 0x2009;
        for run in [
            0x15c7..0x17ed,
            0x3d96..0x3f40,
            0x0c6b..0x10e8,
            0x7e39..0x7e6d,
            0x10e8..0x15c7,
        ] {
            bytes.copy_within(source..source + run.len(), run.start);
            source += run.len();
        }
        let sum = bytes[0x2009..0x2d69]
            .iter()
            .map(|&n| u16::from(n))
            .sum::<u16>();
        for at in [0x2d69, 0x7e6d] {
            bytes[at..at + 2].copy_from_slice(&sum.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn weak_identity_and_damaged_records_never_qualify() {
        let save = sample();
        assert!(Reader::new(b"POKEMON_GLDAAU", &save).is_err());
        assert!(Reader::checked(&save).is_ok());
        assert!(Reader::checked(&save[..0x7fff]).is_err());
        for at in [
            0x2008, 0x7e6f, 0x2868, 0x15c7, 0x2d69, 0x7e6d, 0xc60, 0x2d6c, 0x4001, 0x79e0,
        ] {
            let mut bad = save.clone();
            bad[at] ^= 1;
            assert!(Reader::checked(&bad).is_err());
        }
    }

    #[test]
    fn mismatched_or_unsafe_pairs_have_no_display() {
        let save = sample();
        let reader = Reader::checked(&save).unwrap();
        let mut ram = vec![0; SNAPSHOT_BYTES];
        ram[0x11a1..0x1a5a].copy_from_slice(&save[0x2009..0x28c2]);
        ram[0x1087..0x1089].copy_from_slice(&[3, 4]);
        ram[0x1159] = 2;
        // hRTCSeconds and local seconds, relative to HRAM start 0xff80.
        ram[0x2013] = 1;
        ram[0x201a] = 1;
        let m = Snapshot::new(ram.clone()).unwrap();
        assert_eq!(
            reader.observe(&[m.clone(), m.clone()]).unwrap().progress,
            reader.saved()
        );
        for at in [
            0x1042, 0x1159, 0x115e, 0x1116, 0x1119, 0x11a1, 0x1a03, 0x1a22, 0x2013, 0x200f, 0x3a0,
        ] {
            let mut bad = ram.clone();
            bad[at] = if at == 0x3a0 { 0xed } else { bad[at] ^ 1 };
            let other = Snapshot::new(bad).unwrap();
            assert!(reader.observe(&[m.clone(), other]).is_none());
        }
        ram[0x2013] = 0;
        ram[0x201a] = 0;
        let before = Snapshot::new(ram).unwrap();
        assert!(reader.observe(&[before.clone(), before]).is_none());
    }
}
