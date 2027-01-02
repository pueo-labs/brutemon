//! Reserving a batch and receiving a result in the parent are separate decisions.
use super::{Activity, UiDriver};
use crate::desktop::{HuntRequest, State, gamepad, thousands};
use pokebrute::{
    Result,
    control::Owner,
    ledger::{Key, Ledger},
    protocol::{Command, StarterAllowance, StarterTarget},
    session::allowance::Quote,
};
use std::{thread, time::Duration};

/// Local presentation ID. Neither a worker ticket nor a session path belongs
/// in window properties. A late click cannot answer a subsequent preview.
#[derive(Debug)]
pub struct Review {
    id: i32,
    intent: u64,
    pub selected: bool,
    pub japanese: Option<(String, String)>,
    visible: bool,
    focused: bool,
    pad_ready: bool,
    single_pad: bool,
    answer: Option<bool>,
}

impl Review {
    pub fn new(intent: u64) -> Result<Self> {
        use std::sync::atomic::{AtomicI32, Ordering};
        static SERIAL: AtomicI32 = AtomicI32::new(1);
        let id = SERIAL
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| "Starter review sequence exhausted")?;
        Ok(Self {
            id,
            intent,
            selected: false,
            japanese: None,
            visible: false,
            focused: false,
            pad_ready: false,
            single_pad: false,
            answer: None,
        })
    }

    #[cfg(test)]
    pub fn answer(&self) -> Option<bool> {
        self.answer
    }

    pub fn id(&self) -> i32 {
        self.id
    }

    pub fn present(&mut self, visible: bool, focused: bool) {
        self.visible = visible;
        if visible && focused {
            self.focused = true;
        } else {
            self.focus_lost();
        }
    }

    // Invalidate synchronously on FocusOut. A full background/foreground
    // cycle can fit between two presentation ticks.
    pub fn focus_lost(&mut self) {
        self.focused = false;
        self.pad_ready = false;
        self.selected = false;
    }

    fn navigate(&mut self, key: u16) {
        if !self.focused || self.answer.is_some() {
            return;
        }
        match key {
            gamepad::LEFT | gamepad::UP => self.selected = false,
            gamepad::RIGHT | gamepad::DOWN => self.selected = true,
            gamepad::A => self.answer = Some(self.selected),
            gamepad::B => self.answer = Some(false),
            _ => {}
        }
    }

    pub fn pad(&mut self, keys: u16, connected: usize) {
        let single = connected == 1;
        if single != self.single_pad {
            self.single_pad = single;
            self.pad_ready = false;
            self.selected = false;
        }
        if !self.focused || !single {
            self.pad_ready = false;
        } else if keys == 0 {
            self.pad_ready = true;
        } else if std::mem::take(&mut self.pad_ready) {
            self.navigate(keys);
        }
    }
}

pub fn input(state: &mut State, id: i32, key: i32) {
    if state.owner != Owner::Agent || !state.hunting || state.closed || state.failed {
        return;
    }
    if let Some(review) = state.budget.as_mut()
        && review.id == id
        && review.intent == state.intent_generation
        && review.visible
        && review.answer.is_none()
    {
        match key {
            -1 => review.answer = Some(false),
            -2 => review.answer = Some(true),
            key => {
                if let Ok(code) = u16::try_from(key) {
                    review.navigate(code);
                }
            }
        }
    }
}

fn ask(driver: &mut UiDriver<'_>, request: &StarterAllowance) -> Result<Quote> {
    let reply = driver.agent_request(Command::StarterAllowance {
        epoch: driver.epoch,
        request: Box::new(request.clone()),
    })?;
    reply
        .header
        .allowance
        .filter(|quote| request.matches(quote))
        .map(|quote| *quote)
        .ok_or_else(|| "Missing or mismatched starter allowance receipt".into())
}

fn count(n: u32) -> String {
    thousands(u64::from(n))
}

fn preview_ja(quote: &Quote, species: &str, crystal: bool) -> (String, String) {
    let target = match quote.target.as_str() {
        "shiny" => "色違い",
        "perfect" if crystal => "最高個体値の色違い",
        "perfect" => "最高個体値",
        _ => "回数内で一番の個体値",
    };
    let name = match species {
        "Totodile" => "ワニノコ",
        "Cyndaquil" => "ヒノアラシ",
        "Chikorita" => "チコリータ",
        "Bulbasaur" => "フシギダネ",
        "Charmander" => "ヒトカゲ",
        "Squirtle" => "ゼニガメ",
        "Pikachu" => "ピカチュウ",
        other => other,
    };
    let detail = format!(
        "残り {} 回（全 {} 回）\n今回は {} 回を確保し、最大 {} 個のコピーを使います。\n確保後の残りは {} 回です。\n\n途中で止めても、確保した回数はすべて計上されます。結果を残すかどうかは別に選べます。\n\nチェックポイント {}",
        count(quote.remaining_before),
        count(quote.limit),
        count(quote.batch),
        quote.worker_limit,
        count(quote.remaining_after),
        quote.checkpoint
    );
    (format!("{name} / {target}"), detail)
}

fn review(driver: &mut UiDriver<'_>, quote: &Quote, species: &str) -> Result<bool> {
    driver.still_agent()?;
    let target = match quote.target.as_str() {
        "shiny" => "any shiny",
        "perfect" if driver.game == pokebrute::game::Game::Crystal => "perfect shiny",
        "perfect" => "perfect stats",
        _ => "best stats",
    };
    let title = format!("{species} / {target}");
    let text = format!(
        "{} left of {}\nReserve {} {} across up to {} {}.\n{} left after this batch.\n\nThe full batch counts even if you stop early. Keeping a result is a separate choice.\n\nCheckpoint {}",
        count(quote.remaining_before),
        count(quote.limit),
        count(quote.batch),
        if quote.batch == 1 {
            "attempt"
        } else {
            "attempts"
        },
        quote.worker_limit,
        if quote.worker_limit == 1 {
            "copy"
        } else {
            "copies"
        },
        count(quote.remaining_after),
        quote.checkpoint
    );
    let japanese = preview_ja(
        quote,
        species,
        driver.game == pokebrute::game::Game::Crystal,
    );
    let show = {
        let mut state = driver.state.lock().unwrap();
        let mut review = Review::new(state.intent_generation)?;
        review.japanese = Some(japanese);
        state.budget = Some(review);
        state.panel = Some("budget");
        state.activity = Activity::idle(&title, &text);
        state.show.take()
    };
    loop {
        driver.poll_takeover();
        {
            let mut state = driver.state.lock().unwrap();
            let current = state.budget.as_ref().ok_or("Missing starter review")?;
            if state.closed
                || state.failed
                || state.owner != Owner::Agent
                || current.intent != state.intent_generation
            {
                state.budget = None;
                return Err(super::TAKEN_OVER.into());
            }
            if let Some(answer) = current.answer {
                state.show = show;
                state.budget = None;
                state.panel = Some("task");
                return Ok(answer);
            }
        }
        thread::sleep(Duration::from_millis(25));
    }
}

pub(super) fn reserve(
    driver: &mut UiDriver<'_>,
    (key, ledger): &(Key, Ledger),
    checkpoint: &str,
    hunt: &HuntRequest,
    limit: u32,
    attempts: u32,
    species: &str,
) -> Result<Option<Quote>> {
    let target = match hunt.target {
        None => StarterTarget::Best,
        Some(value) if value.shiny && value.attack == 0 => StarterTarget::Shiny,
        Some(_) => StarterTarget::Perfect,
    };
    let mut request = StarterAllowance {
        checkpoint: checkpoint.into(),
        key: key.clone(),
        limit,
        attempts,
        workers: hunt.workers,
        target,
        expect: None,
    };
    let mut expected = ask(driver, &request)?;
    ledger.check_review(expected.history_sha256.as_deref())?;
    if expected.batch == 0 {
        return Err("This starter checkpoint has no shared attempts left.".into());
    }
    let answer = review(driver, &expected, species);
    // Cancel and confirm are also game buttons. Require a physical release
    // even if the review was interrupted or the next command fails.
    if let Some(pads) = &mut driver.pads {
        pads.wait_for_release();
    }
    if !answer? {
        return Ok(None);
    }
    ledger.check_review(expected.history_sha256.as_deref())?;
    request.expect = Some(expected.token.take().ok_or("Incomplete starter preview")?);
    expected.preview = false;
    driver.still_agent()?;
    // An interrupted confirmation can have landed. Never silently retry it.
    driver.state.lock().unwrap().charge =
        Some("Reservation unconfirmed. Check the shared budget in Stats before retrying.".into());
    let charged = ask(driver, &request)?;
    if charged != expected {
        return Err("Starter reservation changed. Check Stats before retrying.".into());
    }
    driver.state.lock().unwrap().charge = Some(format!(
        "{} charged for this batch. {} left.",
        count(charged.batch),
        count(charged.remaining_after)
    ));
    Ok(Some(charged))
}

pub(super) fn receipt(
    quote: &Quote,
    started: Option<u32>,
    reported: Option<usize>,
) -> Result<String> {
    let started = started.ok_or("Missing count of paid starter attempts")?;
    let unused = quote
        .batch
        .checked_sub(started)
        .ok_or("Too many starter attempts")?;
    let counts = if let Some(reported) = reported {
        let unreported = started
            .checked_sub(u32::try_from(reported)?)
            .ok_or("Too many reported starter attempts")?;
        format!("{} unreported", count(unreported))
    } else {
        "final report unavailable".into()
    };
    Ok(format!(
        "Batch charged {} / {} started / {counts} / {} unused. {} left of {}.",
        count(quote.batch),
        count(started),
        count(unused),
        count(quote.remaining_after),
        count(quote.limit)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reservation_requires_a_fresh_visible_question_and_a_separate_answer() {
        let mut state = State::new();
        state.owner = Owner::Agent;
        state.hunting = true;
        let mut earlier = Review::new(state.intent_generation).unwrap();
        earlier.present(true, true);
        let stale = earlier.id();
        let current = Review::new(state.intent_generation).unwrap();
        let id = current.id();
        state.budget = Some(current);
        input(&mut state, id, -2);
        assert_eq!(state.budget.as_ref().unwrap().answer, None);
        state.budget.as_mut().unwrap().present(true, true);
        input(&mut state, stale, -2);
        assert_eq!(state.budget.as_ref().unwrap().answer, None);
        input(&mut state, id, i32::from(gamepad::A));
        input(&mut state, id, -2);
        assert_eq!(state.budget.as_ref().unwrap().answer, Some(false));
        let mut next = Review::new(state.intent_generation).unwrap();
        next.present(true, true);
        let id = next.id();
        state.budget = Some(next);
        state.bump_intent();
        input(&mut state, id, -2);
        assert_eq!(state.budget.as_ref().unwrap().answer, None);
    }

    #[test]
    fn focus_loss_disarms_a_batch_and_forgets_the_last_neutral_sample() {
        use gamepad::{A, RIGHT};
        let mut review = Review::new(1).unwrap();
        review.present(true, true);
        review.pad(0, 1);
        review.pad(RIGHT, 1);
        review.pad(0, 1);
        assert!(review.selected);
        review.focus_lost();
        assert!(!review.selected);
        review.pad(A, 1);
        review.present(true, false);
        for key in [0, RIGHT, 0, A, 0] {
            review.pad(key, 1);
        }
        review.present(true, true);
        review.pad(RIGHT, 1);
        assert!(!review.selected);
        assert_eq!(review.answer, None);
        for key in [0, RIGHT, 0, A] {
            review.pad(key, 1);
        }
        assert_eq!(review.answer, Some(true));
    }

    #[test]
    fn no_controller_poll_can_clear_the_keyboard_choice() {
        let mut review = Review::new(1).unwrap();
        review.present(true, true);
        review.navigate(gamepad::RIGHT);
        review.pad(0, 0);
        review.navigate(gamepad::A);
        assert_eq!(review.answer, Some(true));
    }

    #[test]
    fn shared_attempts_need_one_pad_and_a_release_before_each_press() {
        use gamepad::{A, RIGHT};
        let mut review = Review::new(1).unwrap();
        review.present(true, true);
        review.pad(A, 1);
        review.pad(0, 1);
        review.pad(RIGHT, 1);
        review.pad(A, 1);
        assert!(review.selected);
        assert_eq!(review.answer, None);
        review.pad(0, 2);
        review.pad(A, 1);
        assert!(!review.selected);
        assert_eq!(review.answer, None);
        review.pad(0, 1);
        review.pad(RIGHT, 1);
        review.pad(0, 1);
        review.pad(A, 1);
        assert_eq!(review.answer, Some(true));
    }

    #[test]
    fn shared_receipt_costs_count_partial_batches_and_preserve_uncertainty() {
        let quote = Quote {
            session_id: "example".into(),
            checkpoint: "starter".into(),
            ledger: "test".into(),
            history_sha256: None,
            limit: 5,
            charged_before: 1,
            remaining_before: 4,
            batch: 3,
            requested_workers: 4,
            worker_limit: 3,
            admission: pokebrute::search::Admission::Measured,
            remaining_after: 1,
            preview: false,
            target: "best".into(),
            token: None,
        };
        let (title, details) = preview_ja(&quote, "Totodile", true);
        assert!(title.contains("ワニノコ"));
        for label in [
            "残り 4 回",
            "全 5 回",
            "3 回を確保",
            "最大 3 個",
            "残りは 1 回",
            "チェックポイント starter",
        ] {
            assert!(details.contains(label));
        }
        let summary = receipt(&quote, Some(2), Some(1)).unwrap();
        for text in [
            "charged 3",
            "2 started",
            "1 unreported",
            "1 unused",
            "1 left of 5",
        ] {
            assert!(summary.contains(text), "{summary}");
        }
        assert!(
            receipt(&quote, Some(1), None)
                .unwrap()
                .contains("unavailable")
        );
        assert!(receipt(&quote, None, None).is_err());
        assert!(receipt(&quote, Some(4), Some(2)).is_err());
        assert!(receipt(&quote, Some(2), Some(3)).is_err());
    }
}
