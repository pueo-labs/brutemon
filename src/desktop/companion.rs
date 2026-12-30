//! A companion is data only. Resolve colors and coordinates once, before drawing.
use super::{
    preferences::valid_name,
    sprite::{Canvas, SIZE},
};
use pokebrute::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const BASES: [&str; 6] = ["brute", "cragowl", "ramjet", "anvil", "dozer", "mob"];
const ORIGINAL_BASES: [&str; 6] = ["brute", "owl", "robot", "knight", "scout", "pilot"];
pub const CUSTOM: i32 = BASES.len() as i32;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Companion {
    version: u8,
    pub name: String,
    base: String,
    x: u8,
    y: u8,
    palette: Vec<String>,
    rows: Vec<String>,
}

pub struct Costume {
    pub base: i32,
    dots: Vec<(i32, i32, u32)>,
}

impl Costume {
    pub fn draw(&self, c: &mut Canvas) {
        for &(x, y, color) in &self.dots {
            c.dot(x, y, color);
        }
    }
}

impl Companion {
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = pokebrute::game::read_bounded(path, 3200, "companion")?;
        let data: Self = serde_json::from_slice(&bytes)?;
        data.compile()?;
        Ok(data)
    }

    pub fn compile(&self) -> Result<Costume> {
        if self.version != 1 || !valid_name(&self.name) {
            return Err("Expected companion version 1 and a valid co-player name.".into());
        }
        let base = BASES
            .iter()
            .zip(ORIGINAL_BASES)
            .position(|(&name, original)| name == self.base || original == self.base)
            .ok_or("Unknown companion base.")?;
        if !(1..=16).contains(&self.palette.len()) {
            return Err("Choose 1 to 16 colors.".into());
        }
        let mut colors = Vec::new();
        for color in &self.palette {
            let hex = color
                .strip_prefix('#')
                .filter(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                .ok_or("Use #RRGGBB colors.")?;
            colors.push(u32::from_str_radix(hex, 16)?);
        }
        let width = self.rows.first().map_or(0, String::len);
        if width == 0 || self.x as usize + width > SIZE || self.y as usize + self.rows.len() > SIZE
        {
            return Err("The companion overlay must fit a 48 by 48 grid.".into());
        }
        let mut dots = Vec::new();
        for (y, row) in self.rows.iter().enumerate() {
            if row.len() != width {
                return Err("Each pixel row must have the same width.".into());
            }
            for (x, b) in row.bytes().enumerate() {
                if b == b'.' {
                    continue;
                }
                let slot = b"0123456789ABCDEF"
                    .iter()
                    .position(|&symbol| symbol == b)
                    .and_then(|i| colors.get(i))
                    .ok_or("Unknown companion pixel or color index.")?;
                dots.push((
                    i32::from(self.x) + x as i32,
                    i32::from(self.y) + y as i32,
                    *slot,
                ));
            }
        }
        if dots.is_empty() {
            return Err("Add at least one visible pixel.".into());
        }
        Ok(Costume {
            base: base as i32,
            dots,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_art_is_bounded_and_data_only() {
        let source = include_str!("../../agent/skills/pokebrute/assets/companion.json");
        let data: Companion = serde_json::from_str(source).unwrap();
        for (slot, (name, old)) in BASES.iter().zip(ORIGINAL_BASES).enumerate() {
            for base in [*name, old] {
                let profile = Companion {
                    base: base.into(),
                    ..data.clone()
                };
                assert_eq!(profile.compile().unwrap().base, slot as i32);
            }
        }
        let art = data.compile().unwrap();
        assert!(!art.dots.is_empty());
        let mut obj = serde_json::to_value(&data).unwrap();
        obj["command"] = "run".into();
        assert!(serde_json::from_value::<Companion>(obj).is_err());
        for rows in [vec!["."], vec!["0", "00"], vec!["!"], vec!["0F"]] {
            let invalid = Companion {
                palette: vec!["#ccbbaa".into()],
                rows: rows.into_iter().map(String::from).collect(),
                ..data.clone()
            };
            assert!(invalid.compile().is_err());
        }
        let mut broken = data.clone();
        broken.x = 48;
        assert!(broken.compile().is_err());
        broken = data.clone();
        broken.palette[0] = "#+12345".into();
        assert!(broken.compile().is_err());
        broken = data;
        broken.version = 2;
        assert!(broken.compile().is_err());
    }
}

#[cfg(test)]
mod gallery_tests {
    use super::*;
    use crate::desktop::{acting, sprite};

    #[test]
    fn all_reactions_render_and_return_to_rest_including_the_sample_accessory() {
        let profile: Companion = serde_json::from_str(include_str!(
            "../../agent/skills/pokebrute/assets/companion.json"
        ))
        .unwrap();
        let costume = profile.compile().unwrap();
        for avatar in 0..=CUSTOM {
            let rest = sprite::render(avatar, 0, 0, Some(&costume));
            for (index, name) in acting::NAMES.iter().enumerate() {
                let mut animated = false;
                for frame in 0..24 {
                    let picture = sprite::render(avatar, index, frame, Some(&costume));
                    let visible = picture
                        .pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|p| p[3] == 255)
                        .count();
                    assert!(visible > 300, "{avatar} {name} {frame}");
                    if frame == 0 || frame == 23 {
                        assert!(picture.pixels == rest.pixels, "{avatar} {name} {frame}");
                    }
                    animated |= picture.pixels != rest.pixels;
                }
                assert!(animated, "{avatar} {name}");
            }
        }
    }
}
