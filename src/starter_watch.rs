//! A search can explore many branches. These are replaceable snapshots of
//! the whole job, never a party observation or evidence of a saved result.
use pokebrute::{
    game::Game,
    proof::Values,
    search::{MAX_ATTEMPTS, Progress, Roll, score},
    session::allowance::Quote,
};
use serde::{Deserialize, Serialize};
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

pub(crate) const PREFIX: &str = "@starter ";
pub(crate) const INVALIDATED: &str = "@starter-invalid";
pub(crate) const MAX_AGE: Duration = Duration::from_secs(6);
const MAX_BYTES: usize = 2048;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Source {
    StarterSearch,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    ApproachStarter,
    RestoreCheckpoint,
    Searching,
    Stopping,
    SearchEnded,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Stop {
    TargetMet,
    StoppedByRequest,
    EveryWorkerFailed,
    AttemptBudgetExhausted,
    Failed,
}

impl Stop {
    fn from_report(reason: Option<&str>) -> Self {
        match reason {
            Some("target met") => Self::TargetMet,
            Some("stopped by request") => Self::StoppedByRequest,
            Some("every worker failed") => Self::EveryWorkerFailed,
            Some("attempt budget exhausted") => Self::AttemptBudgetExhausted,
            _ => Self::Failed,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Charge {
    batch: u32,
    started: u32,
    remaining_after: u32,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preview {
    delay: u32,
    dv_total: Option<u32>,
    iv_total: Option<u32>,
    shiny: Option<bool>,
    time_capsule_shiny: Option<bool>,
}

impl Preview {
    // The full LeafGreen roll includes both trainer IDs and personality.
    fn from_roll<V: Roll>(game: Game, (delay, roll): (u32, V)) -> Self {
        let (dv_total, iv_total) = match roll.into() {
            Values::Dvs(d) => (Some(score(&d).0), None),
            Values::Starter(s) => (None, Some(s.ivs.total())),
        };
        Self {
            delay,
            dv_total,
            iv_total,
            shiny: (!game.gen1()).then(|| roll.is_shiny()),
            time_capsule_shiny: game.gen1().then(|| roll.is_shiny()),
        }
    }

    fn valid(&self, game: Game) -> bool {
        self.delay < MAX_ATTEMPTS
            && self.shiny.is_some() != game.gen1()
            && self.time_capsule_shiny.is_some() == game.gen1()
            && if game == Game::LeafGreen {
                self.dv_total.is_none() && self.iv_total.is_some_and(|n| n <= 186)
            } else {
                self.iv_total.is_none() && self.dv_total.is_some_and(|n| n <= 60)
            }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    schema_version: u8,
    sequence: u64,
    source: Source,
    game_id: String,
    authorizes_input: bool,
    phase: Phase,
    stop_reason: Option<Stop>,
    elapsed_ms: u64,
    // On resume one historical delay may be replayed outside this budget.
    attempt_budget: Option<u32>,
    history_recheck_planned: bool,
    charge: Option<Charge>,
    workers: u32,
    finished: u32,
    readable: u32,
    unreadable: u32,
    latest_readable: Option<Preview>,
    best_observed: Option<Preview>,
}

impl Sample {
    fn line(&self) -> Option<String> {
        let game = Game::from_id(&self.game_id)?;
        let preparing = matches!(
            self.phase,
            Phase::ApproachStarter | Phase::RestoreCheckpoint
        );
        if self.schema_version != 1
            || self.sequence == 0
            || preparing != (self.sequence == 1)
            || (preparing
                && (self.elapsed_ms != 0 || self.finished != 0 || self.history_recheck_planned))
            || ((preparing || self.phase == Phase::SearchEnded) && self.workers != 0)
            || (matches!(self.phase, Phase::Searching | Phase::Stopping)
                && self.attempt_budget.is_none())
            || (matches!(self.stop_reason, Some(Stop::TargetMet)) && self.readable == 0)
            || game == Game::Emerald
            || self.authorizes_input
            || self.workers > 64
            || self.stop_reason.is_some() != (self.phase == Phase::SearchEnded)
            || self.attempt_budget.is_some_and(|n| n > MAX_ATTEMPTS)
            || self.finished
                > self
                    .attempt_budget
                    .unwrap_or(0)
                    .saturating_add(u32::from(self.history_recheck_planned))
            || self.readable.checked_add(self.unreadable) != Some(self.finished)
            || (self.readable == 1 && self.latest_readable != self.best_observed)
            || self.charge.as_ref().is_some_and(|charge| {
                self.phase == Phase::ApproachStarter
                    || (preparing
                        && (charge.started != 0 || self.attempt_budget != Some(charge.batch)))
                    || self.history_recheck_planned
                    || charge.started < self.finished
                    || charge.started > charge.batch
                    || charge.batch == 0
                    || charge
                        .batch
                        .checked_add(charge.remaining_after)
                        .is_none_or(|n| n > MAX_ATTEMPTS)
                    || self.attempt_budget.is_none_or(|n| n > charge.batch)
            })
            || [&self.latest_readable, &self.best_observed]
                .into_iter()
                .any(|view| {
                    view.is_some() != (self.readable > 0)
                        || view.as_ref().is_some_and(|v| !v.valid(game))
                })
        {
            return None;
        }
        let line = format!("{PREFIX}{}", serde_json::to_string(self).ok()?);
        (line.len() <= MAX_BYTES).then_some(line)
    }

    fn emit(&self) {
        if let Some(line) = self.line() {
            crate::monitor::note(format_args!("{line}"));
        }
    }
}

/// One reader per MCP request. Samples are independent, so dropped sequence
/// numbers are fine, but an older sample cannot change the displayed result.
pub(crate) struct Relay {
    attempts: u32,
    workers: u32,
    allowance: Option<u32>,
    recheck: bool,
    max_ms: u64,
    first: Option<(Instant, u64)>,
    last: Option<Sample>,
    invalid: bool,
}

impl Relay {
    pub(crate) fn new(args: &[String], seconds: u64) -> pokebrute::Result<Self> {
        // These are the validated, normalized CLI arguments, never the raw
        // client JSON. Only the fixed public limits are retained.
        let has = |flag: &str| args.iter().any(|a| a == flag);
        let number = |flag: &str| {
            args.windows(2)
                .find(|pair| pair[0] == flag)
                .map(|pair| pair[1].parse::<u32>())
                .transpose()
        };
        let attempts = number("--attempts")?.ok_or("Missing starter attempt bound")?;
        let workers = number("--workers")?.unwrap_or(1);
        let allowance = number("--allowance")?;
        if args
            .first()
            .is_none_or(|command| command != "starter-search")
            || has("--preview")
            || has("--world-stream")
            || !(1..=20_000).contains(&attempts)
            || !(1..=64).contains(&workers)
            || allowance.is_some_and(|n| !(1..=MAX_ATTEMPTS).contains(&n))
        {
            return Err("Invalid starter stream bounds".into());
        }
        Ok(Self {
            attempts,
            workers,
            allowance,
            recheck: allowance.is_none() && !has("--fresh") && !has("--another"),
            max_ms: seconds.saturating_mul(1000),
            first: None,
            last: None,
            invalid: false,
        })
    }

    fn within_request(&self, next: &Sample) -> bool {
        next.attempt_budget.is_some_and(|n| n <= self.attempts)
            && next.workers <= self.workers
            && next.elapsed_ms <= self.max_ms
            // Preparation, start, one sample per second, stop and end.
            && next.sequence <= self.max_ms / 1000 + 4
            && (!next.history_recheck_planned || self.recheck)
            && match (self.allowance, &next.charge) {
                (None, None) => next.phase != Phase::RestoreCheckpoint,
                (Some(limit), Some(c)) => {
                    c.batch <= self.attempts
                        && c.batch
                            .checked_add(c.remaining_after)
                            .is_some_and(|n| n <= limit)
                }
                _ => false,
            }
    }

    fn follows(previous: &Sample, next: &Sample) -> bool {
        let preparing = matches!(
            previous.phase,
            Phase::ApproachStarter | Phase::RestoreCheckpoint
        );
        next.sequence > previous.sequence
            && previous.game_id == next.game_id
            && previous.elapsed_ms <= next.elapsed_ms
            && previous.readable <= next.readable
            && previous.unreadable <= next.unreadable
            && (previous.readable != next.readable
                || (previous.latest_readable == next.latest_readable
                    && previous.best_observed == next.best_observed))
            && previous.phase != Phase::SearchEnded
            && !(previous.phase == Phase::Stopping && next.phase == Phase::Searching)
            && if preparing {
                next.attempt_budget <= previous.attempt_budget
            } else {
                previous.attempt_budget == next.attempt_budget
                    && previous.history_recheck_planned == next.history_recheck_planned
            }
            && match (&previous.charge, &next.charge) {
                (None, None) => true,
                (Some(a), Some(b)) => {
                    a.batch == b.batch
                        && a.remaining_after == b.remaining_after
                        && a.started <= b.started
                }
                _ => false,
            }
    }

    fn validated(&self, line: &[u8]) -> Option<(Sample, String)> {
        if line.len() > MAX_BYTES {
            return None;
        }
        let sample: Sample = serde_json::from_slice(line.strip_prefix(PREFIX.as_bytes())?).ok()?;
        if !self.within_request(&sample)
            || self
                .last
                .as_ref()
                .is_some_and(|last| !Self::follows(last, &sample))
        {
            return None;
        }
        let public = sample.line()?;
        Some((sample, public))
    }

    pub(crate) fn accept(&mut self, line: &[u8]) -> Option<String> {
        self.accept_at(line, Instant::now())
    }

    fn accept_at(&mut self, line: &[u8], now: Instant) -> Option<String> {
        if self
            .last
            .as_ref()
            .is_some_and(|s| s.phase == Phase::SearchEnded)
        {
            return None;
        }
        // A blocked pipe can deliver a burst of old observations. Measure
        // lag from the first accepted frame in this call, not wall time.
        let fresh = |(sample, _): &(Sample, String)| {
            self.first.is_none_or(|(received, elapsed)| {
                let produced = Duration::from_millis(sample.elapsed_ms.saturating_sub(elapsed));
                now.saturating_duration_since(received)
                    .saturating_sub(produced)
                    < MAX_AGE
            })
        };
        if let Some((sample, public)) = self.validated(line).filter(fresh) {
            self.first.get_or_insert((now, sample.elapsed_ms));
            self.last = Some(sample);
            self.invalid = false;
            Some(public)
        } else if !std::mem::replace(&mut self.invalid, true) {
            Some(INVALIDATED.to_owned())
        } else {
            None
        }
    }
}

pub(crate) struct Watch {
    started: Instant,
    game: Game,
    base: Sample,
}

impl Watch {
    pub(crate) fn prepare(
        game: Game,
        restore: bool,
        budget: Option<u32>,
        charge: Option<&Quote>,
    ) -> Self {
        let watch = Self::new(game, restore, budget, charge);
        watch.base.emit();
        watch
    }

    fn new(game: Game, restore: bool, budget: Option<u32>, charge: Option<&Quote>) -> Self {
        let base = Sample {
            schema_version: 1,
            sequence: 1,
            source: Source::StarterSearch,
            game_id: game.id().into(),
            authorizes_input: false,
            phase: if restore {
                Phase::RestoreCheckpoint
            } else {
                Phase::ApproachStarter
            },
            stop_reason: None,
            elapsed_ms: 0,
            attempt_budget: budget,
            history_recheck_planned: false,
            charge: charge.map(|q| Charge {
                batch: q.batch,
                started: 0,
                remaining_after: q.remaining_after,
            }),
            workers: 0,
            finished: 0,
            readable: 0,
            unreadable: 0,
            latest_readable: None,
            best_observed: None,
        };
        Self {
            started: Instant::now(),
            game,
            base,
        }
    }

    pub(crate) fn begin<V: Roll>(&mut self, progress: &Progress<V>, attempts: u32, recheck: bool) {
        self.base.phase = Phase::Searching;
        self.base.attempt_budget = Some(attempts);
        self.base.history_recheck_planned = recheck;
        self.update(progress);
    }

    fn sample<V: Roll>(&self, progress: &Progress<V>) -> Option<Sample> {
        // Workers publish counters separately. Skip a torn sample rather than
        // stopping the search or inventing a value for a partial attempt.
        let mut sample = self.base.clone();
        sample.sequence = sample.sequence.checked_add(1)?;
        sample.elapsed_ms = self
            .started
            .elapsed()
            .as_millis()
            .try_into()
            .unwrap_or(u64::MAX);
        sample.finished = progress.finished.load(Ordering::Relaxed);
        if let Some(seen) = progress.observed() {
            sample.latest_readable = Some(Preview::from_roll(self.game, seen.latest));
            sample.best_observed = Some(Preview::from_roll(self.game, seen.best));
        }
        sample.readable = progress.readable.load(Ordering::Relaxed);
        sample.unreadable = progress.unreadable.load(Ordering::Relaxed);
        if let Some(charge) = &mut sample.charge {
            charge.started = progress.started_slots()?;
        }
        if sample.phase != Phase::SearchEnded {
            sample.workers = progress.workers.load(Ordering::Relaxed);
            if progress.cancel.load(Ordering::Acquire) {
                sample.phase = Phase::Stopping;
            }
        }
        (progress.finished.load(Ordering::Relaxed) == sample.finished).then_some(sample)
    }

    pub(crate) fn update<V: Roll>(&mut self, progress: &Progress<V>) {
        if let Some(sample) = self.sample(progress) {
            self.base.sequence = sample.sequence;
            sample.emit();
        }
    }

    pub(crate) fn ended<V: Roll>(&mut self, progress: &Progress<V>, reason: Option<&str>) {
        self.base.phase = Phase::SearchEnded;
        self.base.stop_reason = Some(Stop::from_report(reason));
        self.update(progress);
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // Even a failed restore may have charged a batch.
        if matches!(
            self.base.phase,
            Phase::RestoreCheckpoint | Phase::ApproachStarter
        ) {
            self.base.phase = Phase::SearchEnded;
            self.base.sequence += 1;
            self.base.stop_reason = Some(Stop::Failed);
            self.base.elapsed_ms = self
                .started
                .elapsed()
                .as_millis()
                .try_into()
                .unwrap_or(u64::MAX);
            self.base.emit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pokebrute::game::{
        Dvs,
        gen3::{Ivs, Starter},
    };
    use serde_json::{Value, json};

    fn searching(game: Game) -> Watch {
        let mut watch = Watch::new(game, false, Some(2), None);
        watch.base.phase = Phase::Searching;
        watch
    }

    fn relay(extra: &[&str]) -> Relay {
        let args = ["starter-search", "--attempts", "2", "--search-stream"]
            .iter()
            .chain(extra)
            .map(|s| s.to_string())
            .collect::<Vec<_>>();
        Relay::new(&args, 30).unwrap()
    }

    fn sanitized(line: &str) -> Option<String> {
        relay(&[])
            .validated(line.as_bytes())
            .map(|(_, public)| public)
    }

    #[test]
    fn stalled_pipe_drops_old_samples_but_accepts_a_new_snapshot() {
        let mut relay = relay(&[]);
        let mut sample = searching(Game::Yellow).base.clone();
        let now = Instant::now();
        sample.sequence = 2;
        sample.elapsed_ms = 1000;
        assert!(
            relay
                .accept_at(sample.line().unwrap().as_bytes(), now)
                .is_some()
        );
        sample.sequence = 3;
        sample.elapsed_ms += 1000;
        let blocked = now + MAX_AGE + Duration::from_secs(1);
        assert_eq!(
            relay
                .accept_at(sample.line().unwrap().as_bytes(), blocked)
                .as_deref(),
            Some(INVALIDATED)
        );
        sample.sequence = 9;
        sample.elapsed_ms += 6000;
        let fresh = sample.line().unwrap();
        assert_eq!(relay.accept_at(fresh.as_bytes(), blocked), Some(fresh));
    }

    #[test]
    fn snapshots_can_skip_a_frame_but_never_rewind_or_reopen_a_finished_call() {
        let mut relay = relay(&["--fresh"]);
        let mut sample = searching(Game::Crystal).base.clone();
        sample.phase = Phase::ApproachStarter;
        let first = sample.line().unwrap();
        assert_eq!(relay.accept(first.as_bytes()), Some(first.clone()));
        assert_eq!(relay.accept(first.as_bytes()).as_deref(), Some(INVALIDATED));
        assert!(relay.accept(first.as_bytes()).is_none());
        sample.sequence = 3;
        sample.phase = Phase::Searching;
        sample.elapsed_ms = 12;
        sample.unreadable = 1;
        sample.finished = 1;
        let latest = sample.line().unwrap();
        assert_eq!(relay.accept(latest.as_bytes()), Some(latest));
        let mut next = sample.clone();
        next.sequence += 1;
        let raw = serde_json::to_value(&next).unwrap();
        for (field, value) in [
            ("game_id", json!(Game::Yellow.id())),
            ("workers", json!(2)),
            ("history_recheck_planned", json!(true)),
            ("attempt_budget", json!(3)),
            ("attempt_budget", json!(1)),
            ("elapsed_ms", json!(10)),
            ("elapsed_ms", json!(30001)),
        ] {
            let mut bad = raw.clone();
            bad[field] = value;
            assert!(
                relay
                    .validated(format!("{PREFIX}{bad}").as_bytes())
                    .is_none(),
                "{field}"
            );
        }
        next.finished = 0;
        next.unreadable = 0;
        assert_eq!(
            relay.accept(next.line().unwrap().as_bytes()).as_deref(),
            Some(INVALIDATED)
        );
        sample.sequence += 1;
        sample.phase = Phase::Stopping;
        assert!(relay.accept(sample.line().unwrap().as_bytes()).is_some());
        sample.sequence += 1;
        sample.phase = Phase::Searching;
        assert_eq!(
            relay.accept(sample.line().unwrap().as_bytes()).as_deref(),
            Some(INVALIDATED)
        );
        sample.phase = Phase::SearchEnded;
        sample.stop_reason = Some(Stop::StoppedByRequest);
        let end = sample.line().unwrap();
        assert_eq!(relay.accept(end.as_bytes()), Some(end));
        sample.sequence += 1;
        assert!(relay.accept(sample.line().unwrap().as_bytes()).is_none());
    }

    #[test]
    fn a_recheck_is_separate_from_the_new_budget_and_latest_can_differ_from_best() {
        let progress = Progress::<Dvs>::default();
        let mut watch = searching(Game::Yellow);
        let shiny = Dvs::from_packed([0xfa, 0xaa]);
        progress.offer(None, 7, shiny);
        progress.offer(None, 2, Dvs::from_packed([0, 0]));
        progress.readable.store(2, Ordering::Relaxed);
        progress.unreadable.store(1, Ordering::Relaxed);
        assert!(
            watch.sample(&progress).unwrap().line().is_none(),
            "in-flight count"
        );
        progress.finished.store(3, Ordering::Relaxed);
        assert!(
            watch.sample(&progress).unwrap().line().is_none(),
            "over budget"
        );
        watch.base.history_recheck_planned = true;
        progress.cancel.store(true, Ordering::Release);
        let sample = watch.sample(&progress).unwrap();
        assert!(sample.phase == Phase::Stopping);
        assert!(sample.line().is_some());
        assert_eq!(sample.latest_readable.unwrap().delay, 2);
        let best = sample.best_observed.unwrap();
        assert_eq!((best.delay, best.dv_total), (7, Some(45)));
        assert_eq!((best.shiny, best.time_capsule_shiny), (None, Some(true)));
        let native = Preview::from_roll(Game::Crystal, (7, shiny));
        assert_eq!(
            (native.shiny, native.time_capsule_shiny),
            (Some(true), None)
        );
        assert!(!progress.dots_enabled());
    }

    #[test]
    fn relay_allows_only_public_totals_and_never_exposes_the_trainer() {
        let progress = Progress::<Starter>::default();
        let starter = Starter {
            species_index: 1,
            trainer_id: 43210,
            secret_id: 32109,
            personality: 123456789,
            ivs: Ivs::from_packed(u32::MAX),
        };
        progress.offer(None, 3, starter);
        progress.readable.store(1, Ordering::Relaxed);
        progress.finished.store(1, Ordering::Relaxed);
        let sample = searching(Game::LeafGreen).sample(&progress).unwrap();
        let line = sample.line().unwrap();
        assert_eq!(sanitized(&line).as_deref(), Some(line.as_str()));
        for private in ["trainer", "43210", "32109", "personality", "123456789"] {
            assert!(!line.contains(private));
        }
        let raw: Value = serde_json::from_str(line.strip_prefix(PREFIX).unwrap()).unwrap();
        assert_eq!(raw["latest_readable"]["iv_total"], 186);
        assert_eq!(raw["latest_readable"]["shiny"], starter.shiny());
        for (path, value) in [
            ("/latest_readable/iv_total", json!(187)),
            ("/best_observed/time_capsule_shiny", json!(true)),
            ("/authorizes_input", json!(true)),
            ("/phase", json!("private")),
            ("/game_id", json!("private")),
            ("/workers", json!(65)),
        ] {
            let mut bad = raw.clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert!(sanitized(&format!("{PREFIX}{bad}")).is_none(), "{path}");
        }
        let mut bad = raw;
        bad["latest_readable"]["trainer"] = json!("private");
        assert!(sanitized(&format!("{PREFIX}{bad}")).is_none());
        assert!(sanitized(&"x".repeat(2049)).is_none());
        assert!(sanitized("private diagnostic").is_none());
    }

    #[test]
    fn charged_slots_outlive_a_failed_search_without_echoing_the_error() {
        let progress = Progress::<Dvs>::reserved(2);
        let mut watch = searching(Game::Crystal);
        watch.base.phase = Phase::SearchEnded;
        watch.base.stop_reason = Some(Stop::from_report(Some("private failure")));
        watch.base.charge = Some(Charge {
            batch: 2,
            started: 0,
            remaining_after: 1,
        });
        let mut sample = watch.sample(&progress).unwrap();
        let line = sample.line().unwrap();
        assert!(line.contains(r#""stop_reason":"failed""#));
        assert!(!line.contains("private"));
        assert!(
            sanitized(&line).is_none(),
            "ordinary calls cannot claim charges"
        );
        assert!(
            relay(&["--allowance", "2"])
                .validated(line.as_bytes())
                .is_none()
        );
        assert!(
            relay(&["--allowance", "3"])
                .validated(line.as_bytes())
                .is_some()
        );
        sample.charge.as_mut().unwrap().started = 3;
        assert!(sample.line().is_none());
    }
}
