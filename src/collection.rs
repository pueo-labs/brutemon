//! Offline requests only. No session, observed inventory or input authority.
use crate::{
    Result,
    game::{Game, methods::species_name},
    names::{NameRequest, Source},
    preparation::team::crystal_target,
    search::Target,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Preset {
    game: String,
    #[serde(deserialize_with = "crate::names::objects")]
    targets: Vec<Request>,
    names: Option<Source>,
    used_names: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    dex: u8,
    target: String,
}

#[derive(Serialize)]
pub struct Preview {
    game: &'static str,
    seed: Option<u64>,
    no_repeats: bool,
    history_supplied: bool,
    save_verified: bool,
    competing_starter_families: bool,
    targets: Vec<Choice>,
}

#[derive(Serialize)]
struct Choice {
    dex: u8,
    species: &'static str,
    minimum: Target,
    nickname: Option<String>,
    why: Option<String>,
    path: &'static str,
}

// These warnings describe particular paths, never every way to own a species.
fn path(dex: u8) -> &'static str {
    match dex {
        152..=160 => "one_starter_choice",
        65 | 68 | 76 | 94 => "trade_evolution",
        186 | 199 => "trade_with_kings_rock",
        208 | 212 => "trade_with_metal_coat",
        230 => "trade_with_dragon_scale",
        233 => "trade_with_up_grade",
        1..=9 | 37 | 38 | 56 | 57 | 138..=141 | 144..=146 | 150 | 179..=181 | 203 | 223 | 224 => {
            "external_source_required"
        }
        151 | 251 => "event_or_external_source_required",
        _ => "unknown",
    }
}

pub fn preview(bytes: &[u8]) -> Result<Preview> {
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    let preset: Preset = crate::names::object(&mut reader)?;
    reader.end()?;
    if preset.game != Game::Crystal.id() {
        return Err("Collection preview requires crystal-en-1.1".into());
    }
    let dex: Vec<_> = preset.targets.iter().map(|t| t.dex).collect();
    let distinct: BTreeSet<_> = dex.iter().copied().collect();
    if dex.is_empty() || distinct.len() != dex.len() || dex.iter().any(|n| !(1..=251).contains(n)) {
        return Err("Request distinct Crystal Dex numbers from 1 to 251".into());
    }
    let families: BTreeSet<_> = dex
        .iter()
        .copied()
        .filter(|n| (152..=160).contains(n))
        .map(|n| (n - 152) / 3)
        .collect();
    let names = NameRequest {
        game: preset.game,
        dex: dex.into_iter().map(u16::from).collect(),
        names: preset.names,
        used_names: preset.used_names,
    }
    .report()?;
    let mut targets = Vec::new();
    for (request, name) in preset.targets.into_iter().zip(names.choices) {
        targets.push(Choice {
            dex: request.dex,
            species: species_name(request.dex),
            minimum: crystal_target(&request.target)?,
            nickname: name.nickname,
            why: name.why,
            path: path(request.dex),
        });
    }
    Ok(Preview {
        game: Game::Crystal.id(),
        seed: names.seed,
        no_repeats: names.no_repeats,
        history_supplied: names.history_supplied,
        save_verified: false,
        competing_starter_families: families.len() > 1,
        targets,
    })
}
