//! Offline reference provider. No access to a worker, model server or controller.
use super::{DecisionTable, Split, consistent_horizon, evaluate_random, evaluate_scripted};
use crate::{Result, skill::Skill};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct History {
    wins: u64,
    trials: u64,
}

#[derive(Default)]
struct Ranker(BTreeMap<&'static str, History>);

impl Ranker {
    // The prediction boundary deliberately excludes outcomes, state text,
    // recorded script choices, run identifiers and even the split label.
    fn predict(&self, skill: &Skill) -> Option<u32> {
        let history = self.0.get(skill.name())?;
        let numerator = history.wins * 10_000 + history.trials / 2;
        Some((numerator / history.trials) as u32)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Decision {
    Pick(usize),
    UnseenSkill,
    TiedLeaders,
}

fn decide(scores: &[Option<u32>]) -> Decision {
    if scores.iter().any(Option::is_none) {
        return Decision::UnseenSkill;
    }
    let best = scores.iter().copied().max().flatten();
    let mut leaders = scores
        .iter()
        .enumerate()
        .filter(|(_, score)| **score == best);
    match (leaders.next(), leaders.next()) {
        (Some((index, _)), None) => Decision::Pick(index),
        _ => Decision::TiedLeaders,
    }
}

#[derive(Serialize)]
pub struct Forecast {
    pub clean_win_bps: Vec<Option<u32>>,
    decision: Decision,
    pub resolved_index: usize,
}

#[derive(Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub provider: &'static str,
    pub authorizes_input: bool,
    pub random_seed: u64,
    pub open: usize,
    pub sealed: usize,
    pub picks: usize,
    pub deferrals: usize,
    pub coverage_pct: f64,
    pub scored_trials: u64,
    pub brier_score: Option<f64>,
    pub mean_regret_points: f64,
    pub script_regret_points: f64,
    pub random_regret_points: f64,
    pub forecasts: Vec<Forecast>,
}

/// Exploratory scoring only. The CLI bounds input with read_table.
/// Fit open rows once. Only the evaluator reads sealed labels for scoring.
pub fn evaluate(table: &DecisionTable, random_seed: u64) -> Result<Report> {
    table.require_common_horizon()?;
    let mut runs = BTreeMap::new();
    let mut moments = BTreeSet::new();
    let mut ranker = Ranker::default();
    let mut open = 0;
    for row in &table.decisions {
        let run = row.run_id.trim();
        let identity = (row.split, row.starter.trim().to_ascii_lowercase());
        if runs
            .insert(run, identity.clone())
            .is_some_and(|previous| previous != identity)
        {
            return Err("A run changed starter or crossed the open and sealed split".into());
        }
        if !moments.insert((run, row.frame)) {
            return Err("Duplicate decision frame in a run".into());
        }
        for option in &row.options {
            if !consistent_horizon(option) || option.trials as usize != table.fixed_waits.len() {
                return Err(
                    "Expected consistent common-horizon scores and one trial per wait".into(),
                );
            }
            if row.split == Split::Open {
                let history = ranker.0.entry(option.skill.name()).or_default();
                history.trials += u64::from(option.trials);
                history.wins += u64::from(option.wins);
            }
        }
        open += usize::from(row.split == Split::Open);
    }
    let sealed = table.decisions.len() - open;
    if open == 0 || sealed == 0 {
        return Err("The offline ranker requires both open and sealed rows".into());
    }
    let mut picks = 0;
    let mut regret = 0;
    let mut scored_trials = 0u64;
    let mut squared_error = 0u128;
    let mut forecasts = Vec::with_capacity(sealed);
    for row in table.split_records(Split::Sealed) {
        let scores: Vec<_> = row
            .options
            .iter()
            .map(|o| ranker.predict(&o.skill))
            .collect();
        let decision = decide(&scores);
        let resolved_index = match decision {
            Decision::Pick(index) => {
                picks += 1;
                index
            }
            _ => row.script_option,
        };
        regret += row.best_score_bps() - row.options[resolved_index].score_bps;
        for (option, score) in row.options.iter().zip(&scores) {
            if let Some(p) = score {
                let p = u128::from(*p);
                squared_error += u128::from(option.wins) * (10_000 - p).pow(2)
                    + u128::from(option.trials - option.wins) * p.pow(2);
                scored_trials += u64::from(option.trials);
            }
        }
        forecasts.push(Forecast {
            clean_win_bps: scores,
            decision,
            resolved_index,
        });
    }
    Ok(Report {
        schema_version: 1,
        provider: "open_skill_win_rate",
        authorizes_input: false,
        random_seed,
        open,
        sealed,
        picks,
        deferrals: sealed - picks,
        coverage_pct: 100.0 * picks as f64 / sealed as f64,
        scored_trials,
        brier_score: if scored_trials == 0 {
            None
        } else {
            Some(squared_error as f64 / (100_000_000.0 * scored_trials as f64))
        },
        mean_regret_points: regret as f64 / (100.0 * sealed as f64),
        script_regret_points: evaluate_scripted(table, Split::Sealed)?.mean_regret_points,
        random_regret_points: evaluate_random(table, Split::Sealed, random_seed)?
            .mean_regret_points,
        forecasts,
    })
}
