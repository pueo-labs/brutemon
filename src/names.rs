//! Preview portable nickname choices without consuming a pool or opening a save.
use crate::preparation::team::sanitize_nickname;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

// Derived structs normally accept positional arrays. A malformed story list
// must never be reinterpreted as a pool, even by an untagged enum.
pub(crate) fn object<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Named<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Named<T> {
        type Value = T;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
            T::deserialize(serde::de::value::MapAccessDeserializer::new(map))
        }
    }
    d.deserialize_map(Named(std::marker::PhantomData))
}

pub(crate) fn objects<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    #[derive(Deserialize)]
    #[serde(transparent, bound(deserialize = "T: Deserialize<'de>"))]
    struct Row<T>(#[serde(deserialize_with = "object")] T);
    Vec::<Row<T>>::deserialize(d).map(|rows| rows.into_iter().map(|row| row.0).collect())
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct NicknamePreset {
    pool: Vec<String>,
    pub seed: Option<u64>,
    pub no_repeats: bool,
    #[serde(deserialize_with = "objects")]
    overrides: Vec<Override>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Override {
    dex: u16,
    // Require the key. Explicit null keeps the game's species name.
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    nickname: Option<String>,
}

fn validate(name: &str) -> Result<(), String> {
    if !name.is_empty() && sanitize_nickname(name).is_ok_and(|clean| clean == name) {
        Ok(())
    } else {
        Err("Use 1 to 10 letters, internal spaces, -, ! or ? for a portable nickname".into())
    }
}

fn max_dex(game: crate::game::Game) -> u16 {
    use crate::game::Game;
    match game {
        Game::Red | Game::Blue | Game::Yellow => 151,
        Game::Crystal => 251,
        Game::LeafGreen | Game::Emerald => 386,
    }
}
impl NicknamePreset {
    /// Return one choice per request. None means decline the nickname prompt.
    /// Pass None for unknown history, including when only the party is known.
    pub fn preview(
        &self,
        species: &[u16],
        used: Option<&[String]>,
    ) -> Result<Vec<Option<String>>, String> {
        self.for_game(crate::game::Game::Crystal, species, used)
    }

    fn for_game(
        &self,
        game: crate::game::Game,
        species: &[u16],
        used: Option<&[String]>,
    ) -> Result<Vec<Option<String>>, String> {
        let max = max_dex(game);
        let mut overrides = BTreeMap::new();
        for entry in &self.overrides {
            if !(1..=max).contains(&entry.dex) {
                return Err(format!(
                    "Override requires a national Dex number from 1 to {max}"
                ));
            }
            if let Some(name) = &entry.nickname {
                validate(name)?;
            }
            if overrides
                .insert(entry.dex, entry.nickname.as_deref())
                .is_some()
            {
                return Err(format!("Duplicate nickname override for Dex {}", entry.dex));
            }
        }
        let mut pool = Vec::with_capacity(self.pool.len());
        for name in &self.pool {
            validate(name)?;
            pool.push(name.as_str());
        }
        if let Some(seed) = self.seed {
            // Stable across platforms and edits that remove names already used.
            pool.sort_by_cached_key(|name| {
                Sha256::new()
                    .chain_update(seed.to_be_bytes())
                    .chain_update(name.as_bytes())
                    .finalize()
            });
        }

        let mut taken = BTreeSet::new();
        if self.no_repeats {
            let history =
                used.ok_or("No-repeat preview requires known nickname history for this save")?;
            taken.extend(history.iter().map(String::as_str));
        }
        // Reserve manual choices first so an earlier pool draw cannot steal one.
        for dex in species {
            if !(1..=max).contains(dex) {
                return Err(format!("Request a Dex number from 1 to {max}"));
            }
            if self.no_repeats
                && let Some(&Some(name)) = overrides.get(dex)
                && !taken.insert(name)
            {
                return Err(format!("Nickname override for Dex {dex} would repeat"));
            }
        }
        let mut available = pool
            .into_iter()
            .filter(|&name| !self.no_repeats || taken.insert(name));
        species
            .iter()
            .map(|dex| {
                if let Some(choice) = overrides.get(dex) {
                    return Ok(choice.map(str::to_owned));
                }
                available
                    .next()
                    .map(|name| Some(name.to_owned()))
                    .ok_or_else(|| format!("Nickname pool exhausted at Dex {dex}"))
            })
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Story {
    games: Vec<String>,
    dex: u16,
    nickname: String,
    why: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Source {
    Stories(#[serde(deserialize_with = "objects")] Vec<Story>),
    Custom(#[serde(deserialize_with = "object")] NicknamePreset),
}

fn builtins() -> crate::Result<Vec<Story>> {
    let mut stories = Vec::new();
    for bytes in [
        include_str!("../agent/skills/pokebrute/assets/kanto.json"),
        include_str!("../agent/skills/pokebrute/assets/johto.json"),
        include_str!("../agent/skills/pokebrute/assets/advance.json"),
    ] {
        stories.extend(serde_json::from_str::<Vec<Story>>(bytes)?);
    }
    Ok(stories)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameRequest {
    pub game: String,
    pub dex: Vec<u16>,
    pub names: Option<Source>,
    pub used_names: Option<Vec<String>>,
}

#[derive(serde::Serialize)]
pub struct NameReport {
    game: &'static str,
    preview_only: bool,
    pub seed: Option<u64>,
    pub no_repeats: bool,
    pub history_supplied: bool,
    pub choices: Vec<NameChoice>,
}

#[derive(serde::Serialize)]
pub struct NameChoice {
    dex: u16,
    pub nickname: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl NameRequest {
    pub fn report(self) -> crate::Result<NameReport> {
        use crate::game::Game;
        let game = Game::from_id(&self.game).ok_or("Use an exact supported game ID")?;
        if !(1..=386).contains(&self.dex.len()) {
            return Err("Request between 1 and 386 names".into());
        }
        let source = match self.names {
            Some(source) => source,
            None => Source::Stories(builtins()?),
        };
        let mut reasons = BTreeMap::new();
        let names = match source {
            Source::Custom(p) => p,
            Source::Stories(stories) => {
                let mut pairs = BTreeSet::new();
                let mut mapped = BTreeMap::new();
                for entry in stories {
                    validate(&entry.nickname)?;
                    if entry.games.is_empty()
                        || entry.why.trim().is_empty()
                        || entry.why.len() > 256
                        || entry.why.chars().any(char::is_control)
                    {
                        return Err(
                            "Story names need a game and a single-line reason up to 256 bytes"
                                .into(),
                        );
                    }
                    for id in entry.games {
                        let build = Game::from_id(&id).ok_or("Unknown story game ID")?;
                        if !(1..=max_dex(build)).contains(&entry.dex)
                            || !pairs.insert((build.id(), entry.dex))
                        {
                            return Err(format!(
                                "Invalid or repeated story Dex {} for {id}",
                                entry.dex
                            )
                            .into());
                        }
                        if game == build {
                            mapped.insert(entry.dex, entry.nickname.clone());
                            reasons.insert(entry.dex, entry.why.clone());
                        }
                    }
                }
                // A missing pair never borrows a different character's joke.
                let overrides = self
                    .dex
                    .iter()
                    .copied()
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .map(|dex| Override {
                        dex,
                        nickname: mapped.remove(&dex),
                    })
                    .collect();
                NicknamePreset {
                    overrides,
                    ..Default::default()
                }
            }
        };
        let choices = names.for_game(game, &self.dex, self.used_names.as_deref())?;
        let choices = self
            .dex
            .into_iter()
            .zip(choices)
            .map(|(dex, nickname)| NameChoice {
                dex,
                nickname,
                why: reasons.get(&dex).cloned(),
            })
            .collect();
        Ok(NameReport {
            game: game.id(),
            preview_only: true,
            seed: names.seed,
            no_repeats: names.no_repeats,
            history_supplied: self.used_names.is_some(),
            choices,
        })
    }
}

#[cfg(test)]

mod tests {
    use super::*;

    fn preset(json: &str) -> NicknamePreset {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn positional_data_is_never_a_catalog_or_an_override() {
        for input in [
            r#"[["WRONG"]]"#,
            r#"[["red-en",1,"ROOT","test"]]"#,
            r#"{"overrides":[[1,"A"]]}"#,
        ] {
            assert!(serde_json::from_str::<Source>(input).is_err(), "{input}");
        }
        let request:NameRequest=serde_json::from_str(r#"{"game":"red-en","dex":[1],"names":{"pool":["OK"],"overrides":[{"dex":252,"nickname":"OUT"}]}}"#).unwrap();
        assert!(request.report().is_err());
    }

    #[test]
    fn manual_and_explicit_default_do_not_draw_from_the_pool() {
        let names = preset(
            r#"{"pool":["WEE LAD","Bee-!?"],
            "overrides":[{"dex":158,"nickname":"BEAN"},{"dex":60,"nickname":null}]}"#,
        );
        assert_eq!(
            names.preview(&[60, 10, 158, 20], None).unwrap(),
            [
                None,
                Some("WEE LAD".into()),
                Some("BEAN".into()),
                Some("Bee-!?".into())
            ]
        );
        assert!(names.preview(&[1, 2, 3], None).is_err());
        assert!(preset("{}").preview(&[1], None).is_err());
    }

    #[test]
    fn seeded_order_replays_and_skips_known_names_without_reshuffling() {
        let names = preset(r#"{"pool":["ONE","TWO","THREE","FOUR"],"seed":42,"no_repeats":true}"#);
        for _ in 0..2 {
            let choices = names.preview(&[1, 2, 3, 4], Some(&[])).unwrap();
            assert_eq!(
                choices,
                ["TWO", "ONE", "THREE", "FOUR"].map(|s| Some(s.into()))
            );
        }
        assert_eq!(
            names.preview(&[1, 2], Some(&["TWO".into()])).unwrap(),
            [Some("ONE".into()), Some("THREE".into())]
        );
    }

    #[test]
    fn no_repeats_reserves_later_overrides_and_requires_known_history() {
        let names = preset(
            r#"{"pool":["BEAN","SKY","SKY"],"no_repeats":true,
            "overrides":[{"dex":60,"nickname":"BEAN"}]}"#,
        );
        assert!(names.preview(&[1], None).is_err());
        assert_eq!(
            names.preview(&[1, 60], Some(&[])).unwrap(),
            [Some("SKY".into()), Some("BEAN".into())]
        );
        assert!(names.preview(&[1, 2, 60], Some(&[])).is_err());
        assert!(names.preview(&[60], Some(&["BEAN".into()])).is_err());
        assert!(names.preview(&[60, 60], Some(&[])).is_err());
    }

    #[test]
    fn reject_malformed_or_ambiguous_presets_even_for_unused_entries() {
        for json in [
            r#"{"pools":[]}"#,
            r#"{"overrides":[{"dex":1}]}"#,
            r#"{"overrides":[{"dex":1,"nickname":null,"skip":false}]}"#,
        ] {
            assert!(serde_json::from_str::<NicknamePreset>(json).is_err());
        }
        for json in [
            r#"{"pool":["OK",""]}"#,
            r#"{"pool":["OK"," A"]}"#,
            r#"{"pool":["OK","ABCDEFGHIJK"]}"#,
            r#"{"pool":["OK","A1"]}"#,
            r#"{"pool":["OK"],"overrides":[{"dex":2,"nickname":" "}]}"#,
            r#"{"pool":["OK"],"overrides":[{"dex":0,"nickname":null}]}"#,
            r#"{"pool":["OK"],"overrides":[{"dex":2,"nickname":null},{"dex":2,"nickname":"A"}]}"#,
        ] {
            assert!(preset(json).preview(&[1], None).is_err());
        }
        assert!(
            preset(r#"{"pool":["ABCDEFGHIJ"]}"#)
                .preview(&[252], None)
                .is_err()
        );
    }
}
