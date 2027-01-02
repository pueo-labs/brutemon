//! A search observes other branches. These displays never become the party,
//! a preserved candidate, or a source of controller input.
use super::{HuntView, thousands, view::HuntRoll};
use pokebrute::{
    game::{Dvs, Game, gen2_shiny},
    search::{self, Observed},
};
use std::{sync::atomic::Ordering, time::Instant};

#[derive(Clone, Copy, Default)]
pub(super) struct Reading {
    pub finished: u32,
    pub readable: u32,
    pub unreadable: u32,
    pub workers: u32,
    pub distinct: usize,
    pub seen: Option<Observed<Dvs>>,
}

impl Reading {
    // Workers offer a roll before they publish the completion count. Keep
    // the last whole reading only within this batch if one update straddles
    // the draw. Never wait for a worker to finish under the UI lock.
    pub fn capture(hunt: &HuntView, last: &mut Option<(Instant, Self)>) -> Self {
        let progress = &hunt.progress;
        let finished = progress.finished.load(Ordering::Relaxed);
        let sample = Self {
            finished,
            seen: progress.observed(),
            distinct: progress.distinct_outcomes(),
            readable: progress.readable.load(Ordering::Relaxed),
            unreadable: progress.unreadable.load(Ordering::Relaxed),
            workers: progress.workers.load(Ordering::Relaxed),
        };
        let readable = hunt.prior_readable.saturating_add(sample.readable);
        if progress.finished.load(Ordering::Relaxed) == finished
            && sample.readable.checked_add(sample.unreadable) == Some(finished)
            && sample.seen.is_some() == (readable != 0)
            && sample.distinct <= readable as usize
        {
            *last = Some((hunt.started, sample));
            sample
        } else {
            last.filter(|(started, _)| *started == hunt.started)
                .map(|(_, sample)| sample)
                .unwrap_or_default()
        }
    }

    pub fn rolls(self, game: Game) -> (HuntRoll, HuntRoll) {
        let Some(seen) = self.seen else {
            return Default::default();
        };
        let preview = |(delay, dvs): (u32, Dvs)| HuntRoll {
            known: true,
            delay: thousands(u64::from(delay)).into(),
            total: search::score(&dvs).0 as i32,
            attack: dvs.attack.into(),
            defense: dvs.defense.into(),
            speed: dvs.speed.into(),
            special: dvs.special.into(),
            hp: dvs.hp.into(),
            shiny: game == Game::Crystal && gen2_shiny(&dvs),
            capsule: game.gen1() && gen2_shiny(&dvs),
        };
        // A new batch is seeded with the past outcomes in ledger order.
        // Only a fresh read can populate the latest column.
        let latest = if self.readable != 0 {
            preview(seen.latest)
        } else {
            HuntRoll::default()
        };
        (latest, preview(seen.best))
    }
}

pub(super) fn search_title(title: &str) -> String {
    let name = match title.strip_prefix("Searching for ") {
        Some("Cyndaquil") => "ヒノアラシ",
        Some("Totodile") => "ワニノコ",
        Some("Chikorita") => "チコリータ",
        Some("Pikachu") => "ピカチュウ",
        Some("Bulbasaur") => "フシギダネ",
        Some("Charmander") => "ヒトカゲ",
        Some("Squirtle") => "ゼニガメ",
        _ => return title.to_owned(),
    };
    format!("{name}を探索中")
}
