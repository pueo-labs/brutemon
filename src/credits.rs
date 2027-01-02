//! English Crystal 1.1, first Hall only. The published save, rendered
//! credits, end card, exit prompt and running title require separate proof.
//! This never restores the worker, chooses Continue or requests a save.
use crate::{
    Result,
    control::Owner,
    episode::EpisodeRecorder,
    game::{
        self, Game,
        observe::{SNAPSHOT_BYTES, Snapshot},
    },
    proof::Inputs,
    protocol::{Command, FRAME_BYTES, MEMORY_BYTES, Reply, Segment},
    routine::{A, WorkerDriver},
    runner,
};

// pret/pokecrystal's pokecrystal11.sym, engine/events/halloffame.asm,
// engine/events/prof_oaks_pc.asm, engine/movie/credits.asm,
// data/credits_script.asm and engine/menus/intro_menu.asm. The final
// wait leaves the cursor one byte before the end of the 351-byte script.
// The position, timer and scene variables have other uses outside credits.
const CURSOR: u16 = 0xcd20;
const WAIT: u16 = 0xcd22;
const SCENE: u16 = 0xcf63;
const TILEMAP: u16 = 0xc4a0;
const VBLANK: u16 = 0xff9e;
const KEYS: u16 = 0xffa4;
const IN_MENU: u16 = 0xffaa;
const LINE_REGISTER: u16 = 0xffc6;
const WINDOW_Y: u16 = 0xffd2;
// Byte offsets after the operand of each nonblank redraw, derived by
// counting operands in pret/pokecrystal data/credits_script.asm. No text,
// graphics or commands are needed. ParseCredits also has a timer-only
// hold at 8 and four short blank redraws. Neither proves a new page.
const PAGES: [u16; 39] = [
    5, 18, 24, 36, 46, 52, 66, 76, 84, 101, 111, 121, 131, 141, 153, 159, 167, 173, 186, 194, 204,
    210, 220, 226, 235, 243, 251, 259, 265, 273, 281, 287, 299, 311, 319, 329, 337, 343, 347,
];
const CARD: u16 = 350;
const EXIT: u16 = 351;
const STRIDE: u16 = 30;

fn word(s: &Snapshot, address: u16) -> u16 {
    u16::from_le_bytes([s.byte(address), s.byte(address + 1)])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Credits {
    Rolling(u16),
    Between(u16),
    Card,
    Ready,
}

impl Credits {
    fn position(self) -> u16 {
        match self {
            Self::Rolling(n) | Self::Between(n) => n,
            Self::Card => CARD,
            Self::Ready => EXIT,
        }
    }
}

fn credits(s: &Snapshot) -> Option<Credits> {
    let scene = s.byte(SCENE);
    // First Hall only. Reject skip mode, impossible substeps, held keys
    // and any other use of the shared scene and cursor addresses.
    if s.byte(VBLANK) != 5
        || s.byte(IN_MENU) != 1
        || s.byte(LINE_REGISTER) != 0x43
        || s.byte(KEYS) != 0
        || scene & 0x70 != 0
        || scene & 0xf > 12
    {
        return None;
    }
    match (word(s, CURSOR), scene & 0x80 != 0) {
        (EXIT, true) if s.byte(WAIT) == 0 => Some(Credits::Ready),
        (CARD, false)
            if s.byte(WAIT) <= 20
                && (0..16u16).all(|i| {
                    let address = TILEMAP + 20 * (9 + i / 8) + 6 + i % 8;
                    u16::from(s.byte(address)) == 0x40 + i
                }) =>
        {
            Some(Credits::Card)
        }
        (n @ (10 | 87 | 176 | 229), false) if s.byte(WAIT) <= 1 => Some(Credits::Between(n)),
        (8, false) if s.byte(WAIT) <= 10 => Some(Credits::Between(8)),
        (n, false) if PAGES.contains(&n) => {
            let limit = match n {
                5 => 8,
                235 | 347 => 9,
                _ => 12,
            };
            (s.byte(WAIT) <= limit).then_some(Credits::Rolling(n))
        }
        // A sample may land during parsing, including its one-frame delay.
        (n, false) if (1..CARD).contains(&n) && s.byte(WAIT) == 0 => Some(Credits::Between(n)),
        _ => None,
    }
}

// The Hall animation leaves the player's ID panel above Oak's rating.
// This one script waits for input on multiple pages. Never advance a
// generic textbox or infer readiness from elapsed time.
fn rating_panel(s: &Snapshot, trainer: u16) -> bool {
    let tile = |x: u16, y: u16| s.byte(TILEMAP + y * 20 + x);
    let digits = (4..9).try_fold(0u32, |id, x| {
        Some(id * 10 + u32::from(tile(x, 6).checked_sub(0xf6)?))
    });
    s.byte(VBLANK) == 0
        && s.byte(IN_MENU) == 0
        && s.byte(LINE_REGISTER) == 0
        && s.byte(SCENE) == 0
        && s.byte(KEYS) == 0
        && s.byte(0xd108) == 0
        && digits == Some(u32::from(trainer))
        && [
            (0, 2, 0x79),
            (10, 2, 0x7b),
            (0, 11, 0x7d),
            (10, 11, 0x7e),
            (1, 6, 0x73),
            (2, 6, 0x74),
            (6, 9, 0x63),
            (0, 12, 0x79),
            (19, 12, 0x7b),
            (0, 17, 0x7d),
            (19, 17, 0x7e),
        ]
        .into_iter()
        .all(|(x, y, t)| tile(x, y) == t)
        && (1..19).any(|x| tile(x, 14) != 0x7f)
}

fn rating_page(reply: &Reply, save: &[u8]) -> Option<String> {
    let hall = WorkerDriver::observation(reply).ok()?;
    runner::verify_hall_save(&hall, save).ok()?;
    let trainer = hall.player?.trainer_id;
    let [a, b] = pair(reply).ok()?;
    let text = |s: &Snapshot| game::sha256(s.slice(TILEMAP + 13 * 20, 4 * 20));
    let page = text(&b);
    (rating_panel(&a, trainer)
        && rating_panel(&b, trainer)
        && text(&a) == page
        && center(&reply.pixels, false).is_some())
    .then_some(page)
}

fn title(s: &Snapshot) -> Option<u16> {
    let timer = word(s, 0xcf65);
    (s.byte(VBLANK) != 5
        && s.byte(LINE_REGISTER) == 0
        && s.byte(WINDOW_Y) == 0x88
        && s.byte(SCENE) == 2
        && s.byte(0xcf64) == 0
        && s.byte(KEYS) == 0
        && (1..=4416).contains(&timer))
    .then_some(timer)
}

// Fingerprint only the static center, away from the animated borders. Reject
// blank output. Digests are compared in memory only, never printed or saved.
fn center(pixels: &[u8], card: bool) -> Option<String> {
    if pixels.len() != FRAME_BYTES {
        return None;
    }
    let (rows, cols) = if card {
        (72..88, 48..112)
    } else {
        (48..128, 0..160)
    };
    let mut area = Vec::new();
    for y in rows {
        let row = y * 160;
        area.extend_from_slice(&pixels[(row + cols.start) * 4..(row + cols.end) * 4]);
    }
    area.as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel != &area[..4])
        .then(|| game::sha256(&area))
}

fn pair(reply: &Reply) -> Result<[Snapshot; 2]> {
    if reply.memory.len() != MEMORY_BYTES {
        return Err("Missing paired Crystal samples during credits".into());
    }
    let (a, b) = reply.memory.split_at(SNAPSHOT_BYTES);
    Ok([Snapshot::new(a.to_vec())?, Snapshot::new(b.to_vec())?])
}

// At least two rating pages (two samples each), one sample per rolling
// page, two for the card, two for exit, two for title and three A taps.
// A necessary lower bound for early refusal, not a duration estimate.
const TAP: [Segment; 2] = [
    Segment {
        keys: A as u16,
        frames: 2,
    },
    Segment { keys: 0, frames: 2 },
];
pub const MIN_FRAMES: u64 = 2 + (4 + PAGES.len() as u64 + 6) * STRIDE as u64 + 3 * 4;

fn charge(remaining: &mut u64, segments: &[Segment]) -> Result<u64> {
    let cost = u64::from(Command::schedule_frames(segments)?);
    *remaining = remaining
        .checked_sub(cost)
        .ok_or("Campaign frame budget exhausted during credits")?;
    Ok(cost)
}

struct Playback<'a, 'b> {
    driver: &'a mut WorkerDriver<'b>,
    frame: u64,
    revision: u64,
    remaining: u64,
    ending: Ending,
}

impl Playback<'_, '_> {
    fn run(&mut self, segments: &[Segment]) -> Result<Reply> {
        // Charge the whole schedule, including the release, before a press.
        let cost = charge(&mut self.remaining, segments)?;
        let next = self
            .frame
            .checked_add(cost)
            .ok_or("Credits frame overflow")?;
        let reply = self.driver.sampled_request(segments, true)?;
        let h = &reply.header;
        if h.game_id != Game::Crystal.id()
            || h.epoch != self.driver.epoch
            || h.owner != Owner::Agent
            || h.revision != self.revision
            || h.recovery.is_some()
            || h.frame != next
            || reply.pixels.len() != FRAME_BYTES
            || reply.memory.len() != MEMORY_BYTES
        {
            return Err("Stale credits sample, changed Hall revision or missing video".into());
        }
        for segment in segments {
            self.ending
                .inputs
                .push(u8::try_from(segment.keys)?, u32::from(segment.frames));
        }
        self.frame = next;
        Ok(reply)
    }

    fn idle(&mut self, frames: u16) -> Result<Reply> {
        self.run(&[Segment { keys: 0, frames }])
    }
}

/// Offsets from the C25 checkpoint. Public results contain timing and
/// counts only. Private replay comparisons also require matching images.
#[derive(PartialEq, Eq, serde::Serialize)]
pub struct Report {
    pub frames: u64,
    pub rating_at: Vec<u64>,
    pub rendered_pages: usize,
    pub first_page_at: u64,
    pub end_card_at: u64,
    pub exit_at: u64,
    pub title_verified: bool,
    #[serde(skip)]
    evidence: Evidence,
    #[serde(skip)]
    ending: Ending,
}

#[derive(Default, PartialEq, Eq)]
struct Ending {
    inputs: Inputs,
    samples: Vec<(String, u64, Vec<u8>)>,
}

impl Ending {
    // A redraw can replace the candidate before the two agreeing pairs.
    // Retain only the first sample of the currently visible card.
    fn track_card(&mut self, evidence: &Evidence, sample: &[u8]) {
        if let Some((name, at, _)) = self.samples.last()
            && name == "end-card"
        {
            if evidence.card.is_some() && *at == evidence.end_card_at {
                return;
            }
            self.samples.pop();
        }
        if evidence.card.is_some() && self.inputs.frames() == evidence.end_card_at {
            self.samples
                .push(("end-card".into(), evidence.end_card_at, sample.to_vec()));
        }
    }

    fn note(&mut self, name: String, reply: &Reply) {
        self.samples.push((
            name,
            self.inputs.frames(),
            reply.memory[SNAPSHOT_BYTES..].to_vec(),
        ));
    }
}

impl Report {
    /// Add the verified suffix of the live run to a private local proof.
    /// The Hall publication must remain unchanged through the title.
    pub fn append_recording(
        &self,
        rec: &mut EpisodeRecorder,
        inputs: &mut Inputs,
        hall_save: &[u8],
    ) -> Result<()> {
        let base = inputs.frames();
        if !self.title_verified
            || self.rendered_pages != PAGES.len()
            || self.ending.inputs.frames() != self.frames
            || !self
                .ending
                .samples
                .last()
                .is_some_and(|(label, frame, _)| label == "title" && *frame == self.frames)
            || self.ending.samples.len() != PAGES.len() + 3
            || self.ending.samples[PAGES.len()].0 != "end-card"
            || self.ending.samples[PAGES.len()].1 != self.end_card_at
            || self.ending.samples[PAGES.len() + 1].0 != "credits-exit"
            || self.ending.samples[PAGES.len() + 1].1 != self.exit_at
        {
            return Err("Incomplete credits recording".into());
        }
        for (name, offset, memory) in &self.ending.samples {
            let frame = base.checked_add(*offset).ok_or("Recorded frame overflow")?;
            rec.record_milestone(name, frame, memory, hall_save, None)?;
        }
        inputs.extend(&self.ending.inputs);
        Ok(())
    }
}

#[derive(Default, PartialEq, Eq)]
struct Evidence {
    last_pair: Option<(u64, u16)>,
    pages: Vec<(u16, String)>,
    first_page_at: u64,
    end_card_at: u64,
    card: Option<String>,
    card_seen: u32,
    ready: bool,
    title_image: Option<String>,
}

impl Evidence {
    fn observe(&mut self, reply: &Reply, elapsed: u64) -> Result<bool> {
        let [a, b] = pair(reply)?;
        self.sample(&a, &b, &reply.pixels, elapsed)
    }

    fn sample(&mut self, a: &Snapshot, b: &Snapshot, pixels: &[u8], elapsed: u64) -> Result<bool> {
        let previous_ready = std::mem::take(&mut self.ready);
        let (Some(previous), Some(current)) = (credits(a), credits(b)) else {
            return Err("Lost first-Hall credits state".into());
        };
        if previous.position() > current.position()
            || self.last_pair.is_some_and(|(when, position)| {
                position > previous.position()
                    || when.checked_add(u64::from(STRIDE)) != Some(elapsed)
            })
        {
            return Err("Stale or reversed credits sample".into());
        }
        self.last_pair = Some((elapsed, current.position()));
        // A forward transition can straddle a sample. Never count it as
        // evidence, especially when crossing from the card to the exit.
        if previous != current {
            return Ok(false);
        }
        match current {
            Credits::Between(_) => {}
            Credits::Rolling(position) => {
                if self.pages.last().is_some_and(|(last, _)| position == *last) {
                    return Ok(false);
                }
                if PAGES.get(self.pages.len()) != Some(&position) {
                    return Err("Missed or out-of-order credits page".into());
                }
                if a.byte(WAIT) > 0
                    && b.byte(WAIT) > 0
                    && let Some(image) = center(pixels, false)
                    && self.pages.iter().all(|(_, data)| *data != image)
                {
                    if self.pages.is_empty() {
                        self.first_page_at = elapsed;
                    }
                    self.pages.push((position, image));
                }
            }
            Credits::Card => {
                if self.pages.len() != PAGES.len() {
                    return Err("Missing or out-of-order credits before the end card".into());
                }
                if let Some(image) = center(pixels, true) {
                    if self.card.as_ref() == Some(&image) {
                        self.card_seen += 1;
                    } else {
                        self.card = Some(image);
                        self.card_seen = 1;
                        self.end_card_at = elapsed;
                    }
                } else {
                    self.card = None;
                    self.card_seen = 0;
                    self.end_card_at = 0;
                }
            }
            Credits::Ready => {
                // Parsing the exit clears the software tile buffer. The
                // visible end card must remain until A is pressed.
                if self.card_seen < 2 || self.card.is_none() || center(pixels, true) != self.card {
                    return Err("Missing stable rendered end card at the exit".into());
                }
                self.ready = true;
                return Ok(previous_ready);
            }
        }
        Ok(false)
    }
}

/// Continue the current video-capable worker from its verified C25 frame.
/// The caller supplies its matching Hall save and remaining play budget.
/// A successful return means a running title was observed, not a replay.
pub fn play(
    driver: &mut WorkerDriver<'_>,
    frame: u64,
    revision: u64,
    save: &[u8],
    budget: u64,
) -> Result<Report> {
    if driver.game != Game::Crystal {
        return Err("Credits require the current Crystal Hall revision".into());
    }
    if budget < MIN_FRAMES {
        return Err("Insufficient campaign frame budget for credits".into());
    }
    Game::Crystal.inspect_save(save)?;
    let before = driver.frames;
    driver
        .client
        .end_gameplay_observation(driver.game, driver.epoch, frame, revision)?;
    let mut pilot = Playback {
        driver,
        frame,
        revision,
        remaining: budget,
        ending: Ending::default(),
    };
    let report = watch(&mut pilot, save)?;
    if report.frames != budget - pilot.remaining
        || before.checked_add(report.frames) != Some(pilot.driver.frames)
    {
        return Err("Credits frame accounting mismatch".into());
    }
    Ok(report)
}

fn watch(pilot: &mut Playback<'_, '_>, save: &[u8]) -> Result<Report> {
    let start = pilot.frame;
    let first = pilot.idle(2)?;
    runner::verify_hall_save(&WorkerDriver::observation(&first)?, save)?;
    let mut evidence = Evidence::default();
    let mut candidate = None;
    let mut confirmed = Vec::new();
    let mut rating_at = Vec::new();
    let mut credits_started = false;
    let mut exit_at = None;
    for _ in 0..500 {
        let reply = pilot.idle(STRIDE)?;
        if !credits_started {
            let [a, b] = pair(&reply)?;
            if a.byte(VBLANK) != 5
                || b.byte(VBLANK) != 5
                || word(&a, CURSOR) == 0
                || word(&b, CURSOR) == 0
            {
                let page = rating_page(&reply, save);
                // Two fresh pairs 30 frames apart must agree. A repeated
                // page, animated text or uncertain Hall receives no input.
                if let Some(page) = &page
                    && candidate.as_ref() == Some(page)
                    && !confirmed.contains(page)
                {
                    if confirmed.len() >= 6 {
                        return Err("Too many Hall rating pages".into());
                    }
                    confirmed.push(page.clone());
                    rating_at.push(pilot.frame - start);
                    pilot.run(&TAP)?;
                    candidate = None;
                } else {
                    candidate = page;
                }
                continue;
            }
            if confirmed.len() < 2 {
                return Err("Missing Hall rating dialogue".into());
            }
            credits_started = true;
        }
        let pages = evidence.pages.len();
        let exited = evidence.observe(&reply, pilot.frame - start)?;
        if evidence.pages.len() != pages {
            pilot
                .ending
                .note(format!("credits-{:02}", evidence.pages.len()), &reply);
        }
        pilot
            .ending
            .track_card(&evidence, &reply.memory[SNAPSHOT_BYTES..]);
        if exited {
            pilot.ending.note("credits-exit".into(), &reply);
            exit_at = Some(pilot.frame - start);
            break;
        }
    }
    let exit_at = exit_at.ok_or("Credits did not reach a verified exit")?;
    // One exit press only, after two fresh agreeing exit pairs. No B, no
    // Start, no Continue selection. Verify a running title countdown.
    pilot.run(&TAP)?;
    let mut prior = None;
    for _ in 0..200 {
        let reply = pilot.idle(STRIDE)?;
        let [a, b] = pair(&reply)?;
        if let (Some(before), Some(now)) = (title(&a), title(&b))
            && now < before
            && let Some(image) = center(&reply.pixels, false)
        {
            if prior.is_some_and(|last| last > before)
                && center(&reply.pixels, true) != evidence.card
            {
                evidence.title_image = Some(image);
                pilot.ending.note("title".into(), &reply);
                return Ok(Report {
                    frames: pilot.frame - start,
                    rating_at,
                    rendered_pages: evidence.pages.len(),
                    first_page_at: evidence.first_page_at,
                    end_card_at: evidence.end_card_at,
                    exit_at,
                    title_verified: true,
                    evidence,
                    ending: std::mem::take(&mut pilot.ending),
                });
            }
            prior = Some(now);
        } else {
            prior = None;
        }
    }
    Err("Missing running title after the credits exit".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::observe::{HRAM_START, WRAM_BYTES, WRAM_START};

    fn offset(address: u16) -> usize {
        if address < HRAM_START {
            usize::from(address - WRAM_START)
        } else {
            WRAM_BYTES + usize::from(address - HRAM_START)
        }
    }

    fn screen(position: u16, wait: u8) -> Snapshot {
        let mut bytes = vec![0; SNAPSHOT_BYTES];
        bytes[offset(VBLANK)] = 5;
        bytes[offset(IN_MENU)] = 1;
        bytes[offset(LINE_REGISTER)] = 0x43;
        bytes[offset(SCENE)] = if position == EXIT { 0x85 } else { 5 };
        bytes[offset(CURSOR)..offset(CURSOR) + 2].copy_from_slice(&position.to_le_bytes());
        bytes[offset(WAIT)] = wait;
        if position == CARD {
            for i in 0..16u16 {
                bytes[offset(TILEMAP + 20 * (9 + i / 8) + 6 + i % 8)] = 0x40 + i as u8;
            }
        }
        Snapshot::new(bytes).unwrap()
    }

    fn probe(e: &mut Evidence, from: u16, to: u16, image: u8) -> Result<bool> {
        let sample = |p| screen(p, u8::from(p != EXIT));
        let mut pixels = vec![0; FRAME_BYTES];
        pixels[(72 * 160 + 48) * 4] = image;
        let when = e.last_pair.map_or(0, |(time, _)| time) + u64::from(STRIDE);
        e.sample(&sample(from), &sample(to), &pixels, when)
    }

    #[test]
    fn only_ordered_redraws_with_new_images_prove_pages() {
        let mut e = Evidence::default();
        assert!(!probe(&mut e, 5, 5, 1).unwrap());
        for cursor in [8, 10] {
            assert!(!probe(&mut e, cursor, cursor, 2).unwrap());
        }
        assert_eq!(e.pages.len(), 1);
        assert!(!probe(&mut e, 18, 18, 2).unwrap());
        assert!(!probe(&mut e, 24, 24, 1).unwrap());
        assert_eq!(e.pages.len(), 2);
        assert!(probe(&mut e, 36, 36, 3).is_err());
        for gap in [10, 87, 176, 229] {
            assert_eq!(credits(&screen(gap, 1)), Some(Credits::Between(gap)));
            assert_eq!(credits(&screen(gap, 2)), None);
        }
        assert_eq!(credits(&screen(8, 10)), Some(Credits::Between(8)));
        assert_eq!(credits(&screen(6, 0)), Some(Credits::Between(6)));
        assert_eq!(credits(&screen(19, 1)), None);
        assert!(probe(&mut Evidence::default(), 18, 18, 1).is_err());
        assert!(probe(&mut Evidence::default(), CARD, CARD, 1).is_err());
    }

    #[test]
    fn replace_changed_or_blank_end_card_before_confirming_the_exit() {
        for sequence in [&[50, 51, 51][..], &[50, 0, 51, 51]] {
            let mut e = Evidence::default();
            let mut tail = Ending::default();
            for (i, cursor) in PAGES.into_iter().enumerate() {
                assert!(!probe(&mut e, cursor, cursor, i as u8 + 1).unwrap());
                tail.inputs.push(0, STRIDE.into());
            }
            for (index, &image) in sequence.iter().enumerate() {
                assert!(!probe(&mut e, CARD, CARD, image).unwrap());
                tail.inputs.push(0, STRIDE.into());
                tail.track_card(&e, &[index as u8]);
                assert_eq!(tail.samples.len(), usize::from(image != 0));
            }
            let first_stable = sequence.len() - 2;
            let offset = (PAGES.len() + first_stable + 1) as u64 * u64::from(STRIDE);
            assert_eq!(e.end_card_at, offset);
            assert_eq!(
                tail.samples,
                [("end-card".into(), offset, vec![first_stable as u8])]
            );
            assert!(!probe(&mut e, EXIT, EXIT, 51).unwrap());
            assert!(probe(&mut e, EXIT, EXIT, 51).unwrap());
        }
    }

    #[test]
    fn a_mixed_pair_cannot_supply_or_reuse_an_exit_confirmation() {
        let mut e = Evidence::default();
        for (i, cursor) in PAGES.into_iter().enumerate() {
            assert!(!probe(&mut e, cursor, cursor, i as u8 + 1).unwrap());
        }
        assert_eq!(e.pages.len(), 39);
        for _ in 0..2 {
            assert!(!probe(&mut e, CARD, CARD, 50).unwrap());
        }
        assert!(!probe(&mut e, CARD, EXIT, 50).unwrap());
        assert!(!probe(&mut e, EXIT, EXIT, 50).unwrap());
        let ready = screen(EXIT, 0);
        let duplicate = e.last_pair.unwrap().0;
        assert!(e.sample(&ready, &ready, &[], duplicate).is_err());
        assert!(probe(&mut e, EXIT, CARD, 50).is_err());
        assert!(probe(&mut e, CARD, EXIT, 50).is_err());
        assert!(!probe(&mut e, EXIT, EXIT, 50).unwrap());
        assert!(probe(&mut e, EXIT, EXIT, 50).unwrap());
        assert!(probe(&mut e, EXIT, EXIT, 51).is_err());
    }

    #[test]
    fn budget_cannot_split_a_press_or_overrun_neutral_play() {
        let mut frames = 3;
        assert!(charge(&mut frames, &TAP).is_err());
        assert_eq!(frames, 3);
        let mut frames = 4 + u64::from(STRIDE);
        assert_eq!(
            charge(
                &mut frames,
                &[Segment {
                    keys: 0,
                    frames: STRIDE
                }]
            )
            .unwrap(),
            u64::from(STRIDE)
        );
        assert_eq!(charge(&mut frames, &TAP).unwrap(), 4);
        assert_eq!(frames, 0);
        assert!(charge(&mut frames, &[Segment { keys: 0, frames: 2 }]).is_err());
    }

    #[test]
    fn a_shared_cursor_or_exit_bit_alone_never_proves_the_credits() {
        let mut test = vec![0; SNAPSHOT_BYTES];
        let [lo, hi] = EXIT.to_le_bytes();
        for (addr, value) in [
            (VBLANK, 5),
            (IN_MENU, 1),
            (LINE_REGISTER, 0x43),
            (SCENE, 0x85),
            (CURSOR, lo),
            (CURSOR + 1, hi),
        ] {
            test[offset(addr)] = value;
        }
        assert_eq!(
            credits(&Snapshot::new(test.clone()).unwrap()),
            Some(Credits::Ready)
        );
        for (addr, value) in [
            (VBLANK, 0),
            (IN_MENU, 0),
            (LINE_REGISTER, 0),
            (SCENE, 0x05),
            (SCENE, 0xc5),
            (SCENE, 0x8f),
            (CURSOR, lo - 1),
            (KEYS, 1),
            (WAIT, 1),
        ] {
            let mut wrong = test.clone();
            wrong[offset(addr)] = value;
            assert_eq!(credits(&Snapshot::new(wrong).unwrap()), None);
        }
        test[offset(SCENE)] = 0;
        test[offset(CURSOR)] = lo - 1;
        // Matching the final wait offset without the card's tile placement is insufficient.
        assert_eq!(credits(&Snapshot::new(test).unwrap()), None);
        assert!(center(&vec![0; FRAME_BYTES], true).is_none());
    }

    #[test]
    fn a_hall_textbox_needs_the_same_trainer_and_a_visible_rating() {
        let mut bytes = vec![0; SNAPSHOT_BYTES];
        let cell = |x: usize, y: usize| usize::from(TILEMAP - WRAM_START) + 20 * y + x;
        for (x, y, tile) in [
            (0, 2, 0x79),
            (10, 2, 0x7b),
            (0, 11, 0x7d),
            (10, 11, 0x7e),
            (1, 6, 0x73),
            (2, 6, 0x74),
            (6, 9, 0x63),
            (0, 12, 0x79),
            (19, 12, 0x7b),
            (0, 17, 0x7d),
            (19, 17, 0x7e),
        ] {
            bytes[cell(x, y)] = tile;
        }
        bytes[cell(4, 6)..cell(9, 6)].fill(0xf6);
        bytes[cell(8, 6)] = 0xf7;
        bytes[cell(1, 14)..cell(19, 14)].fill(0x7f);
        assert!(!rating_panel(&Snapshot::new(bytes.clone()).unwrap(), 1));
        bytes[cell(1, 14)] = 0x80;
        let panel = Snapshot::new(bytes.clone()).unwrap();
        assert!(rating_panel(&panel, 1));
        assert!(!rating_panel(&panel, 2));
        for index in [
            cell(0, 2),
            cell(8, 6),
            cell(19, 17),
            WRAM_BYTES + usize::from(KEYS - HRAM_START),
        ] {
            let mut wrong = bytes.clone();
            wrong[index] = 1;
            assert!(!rating_panel(&Snapshot::new(wrong).unwrap(), 1));
        }
    }
}
