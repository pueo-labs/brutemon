//! Deterministic gameplay routines driven by observations. Each routine has a
//! frame budget and returns an error instead of looping when it stalls.

use crate::{
    Result,
    client::Client,
    control::Owner,
    game::observe::{SNAPSHOT_BYTES, Snapshot},
    observation::{Observation, Scene},
    protocol::{Command, Reply, Segment},
};

pub const A: u8 = 1;
pub const B: u8 = 2;
pub const SELECT: u8 = 4;
pub const START: u8 = 8;
pub const RIGHT: u8 = 16;
pub const LEFT: u8 = 32;
pub const UP: u8 = 64;
pub const DOWN: u8 = 128;

/// Frames of one waiting request. A worker that does not answer in time is
/// ended, and a wait must not get there on a machine that is full of other work.
pub(crate) const IDLE_FRAMES: u64 = 120;

/// Executes schedules and returns the observation after them.
pub trait Driver {
    fn run(&mut self, segments: &[Segment]) -> Result<Observation>;
    /// Total frames executed through this driver.
    fn frames(&self) -> u64;
    /// Memory at the last frame played, or empty when it was not read.
    fn sampled(&self) -> &[u8] {
        &[]
    }

    /// The share of its HP below which the lead runs from a wild Pokemon.
    fn flee_below_percent(&self) -> u8 {
        crate::errand::FLEE_BELOW_PERCENT
    }

    /// Scope a policy change to the current observation, never a prior map.
    fn wild_flee_threshold(&self, _obs: &Observation) -> u8 {
        self.flee_below_percent()
    }
}

/// Drives an owned worker as the agent under the current control epoch.
pub struct WorkerDriver<'a> {
    pub client: &'a mut Client,
    pub epoch: u64,
    pub frames: u64,
    /// The game the worker reported when control was taken.
    pub game: crate::game::Game,
    /// The session's verified ROM, read once for decoders that need it.
    rom: Option<Vec<u8>>,
    /// The two memory samples of the last observed run, or empty once the
    /// worker has moved on without one.
    samples: Vec<u8>,
    /// The session's newest revision, when the player asked to go back past
    /// it. See `Command::Restore`.
    pub instead_of: Option<u64>,
    conserve_road: bool,
}

impl<'a> WorkerDriver<'a> {
    /// Take agent control of an owned worker.
    pub fn start(client: &'a mut Client) -> Result<Self> {
        let reply = client.request(Command::Control {
            owner: Owner::Agent,
        })?;
        if let Some(error) = reply.header.error {
            return Err(error.into());
        }
        let game = crate::game::Game::from_id(&reply.header.game_id)
            .ok_or("Worker reported an unsupported game")?;
        // The session ROM is immutable and verified when the worker opens it.
        let rom = crate::game::read_bounded(
            &client.session().join("game.gb"),
            crate::game::MAX_ROM_SIZE,
            "ROM",
        )
        .ok();
        Ok(Self {
            epoch: reply.header.epoch,
            client,
            frames: 0,
            game,
            rom,
            samples: Vec::new(),
            instead_of: None,
            conserve_road: false,
        })
    }

    /// Memory at the last frame played, or empty when it was not read there.
    pub fn memory(&self) -> &[u8] {
        &self.samples[self.samples.len() / 2..]
    }

    /// Opt in for this owned campaign only.
    pub fn conserve_victory_road(&mut self) -> Result<()> {
        if self.game != crate::game::Game::Crystal {
            return Err("Victory Road policy requires Crystal".into());
        }
        self.conserve_road = true;
        Ok(())
    }

    pub(crate) fn check_training_pair(&self, start: &Observation, reserve: usize) -> Result<()> {
        if self.game != crate::game::Game::Crystal || self.samples.len() != 2 * SNAPSHOT_BYTES {
            return Err("Missing paired Crystal training samples".into());
        }
        for data in self.samples.as_chunks::<SNAPSHOT_BYTES>().0 {
            let sample = Snapshot::new(data.to_vec())?;
            crate::game::observe_crystal::check_participants(&sample, start, reserve)?;
        }
        Ok(())
    }

    pub(crate) fn training_tables(
        &self,
        start: &Observation,
        reserve: usize,
    ) -> Result<crate::crystal_habitats::Habitats> {
        self.check_training_pair(start, reserve)?;
        let rom = self.rom.as_deref().ok_or("Missing training ROM")?;
        if crate::game::Game::identify(rom)? != self.game {
            return Err("Training ROM mismatch".into());
        }
        crate::crystal_habitats::read(rom)
    }

    pub fn checkpoint(&mut self, label: &str) -> Result<String> {
        let reply = self.client.request(Command::Checkpoint {
            label: label.into(),
            epoch: self.epoch,
            owner: Owner::Agent,
        })?;
        match (
            reply.header.checkpoint,
            reply.header.error,
            reply.header.save_error,
        ) {
            (Some(id), None, None) => Ok(id),
            (_, error, save_error) => Err(error
                .or(save_error)
                .unwrap_or_else(|| "Checkpoint was not created".into())
                .into()),
        }
    }

    /// Restore a checkpoint and adopt the epoch the worker advanced to.
    pub fn restore(&mut self, checkpoint: &str) -> Result<()> {
        self.samples.clear();
        let reply = self.client.request(Command::Restore {
            checkpoint: checkpoint.into(),
            epoch: self.epoch,
            owner: Owner::Agent,
            instead_of: self.instead_of,
        })?;
        if let Some(error) = reply.header.error {
            return Err(error.into());
        }
        self.epoch = reply.header.epoch;
        Ok(())
    }

    /// Keep the current state in worker memory; see `Command::Mark`.
    pub fn mark(&mut self) -> Result<()> {
        let reply = self.client.request(Command::Mark {
            epoch: self.epoch,
            owner: Owner::Agent,
        })?;
        match reply.header.error {
            Some(error) => Err(error.into()),
            None => Ok(()),
        }
    }

    /// Return to the mark and adopt the epoch the worker advanced to.
    pub fn rewind(&mut self) -> Result<()> {
        self.samples.clear();
        let reply = self.client.request(Command::Rewind {
            epoch: self.epoch,
            owner: Owner::Agent,
        })?;
        if let Some(error) = reply.header.error {
            return Err(error.into());
        }
        self.epoch = reply.header.epoch;
        Ok(())
    }

    fn request(&mut self, segments: &[Segment]) -> Result<Reply> {
        self.sampled_request(segments, false)
    }

    pub(crate) fn sampled_request(&mut self, segments: &[Segment], video: bool) -> Result<Reply> {
        self.samples.clear();
        let reply = self.client.request(Command::Run {
            segments: segments.to_vec(),
            epoch: self.epoch,
            owner: Owner::Agent,
            video,
            observe: true,
        })?;
        if let Some(error) = reply
            .header
            .error
            .as_ref()
            .or(reply.header.save_error.as_ref())
        {
            let error = error.clone();
            return Err(error.into());
        }
        self.frames += segments.iter().map(|s| u64::from(s.frames)).sum::<u64>();
        Ok(reply)
    }

    /// Run a schedule and keep the memory at its end for `memory`, for a game
    /// that has no `Observation`.
    pub fn play(&mut self, segments: &[Segment]) -> Result<()> {
        self.samples = self.request(segments)?.memory;
        Ok(())
    }

    /// Run `frames` frames without input or observation.
    pub fn idle(&mut self, mut frames: u64) -> Result<()> {
        while frames > 0 {
            self.samples.clear();
            let step = frames.min(IDLE_FRAMES);
            let reply = self.client.request(Command::Run {
                segments: vec![Segment {
                    keys: 0,
                    frames: u16::try_from(step)?,
                }],
                epoch: self.epoch,
                owner: Owner::Agent,
                video: false,
                observe: false,
            })?;
            if let Some(error) = reply.header.error.or(reply.header.save_error) {
                return Err(error.into());
            }
            self.frames += step;
            frames -= step;
        }
        Ok(())
    }

    /// Publish the game's save if it is valid and has new progress, and
    /// return the session's newest revision.
    pub fn flush(&mut self) -> Result<u64> {
        let reply = self.client.request(Command::Flush)?;
        if let Some(error) = reply.header.error.or(reply.header.save_error) {
            return Err(error.into());
        }
        Ok(reply.header.revision)
    }

    /// Save in the game and confirm that a new revision was published, so
    /// "saved" is never claimed from the screen alone.
    pub fn save_and_confirm(&mut self) -> Result<Observation> {
        let before = self.flush()?;
        let observation = crate::search::save_in_game(self)?;
        let after = self.flush()?;
        if after <= before {
            return Err(not_published(before).into());
        }
        Ok(observation)
    }

    /// Persist current SRAM and publish a checked export.
    pub fn export(&mut self) -> Result<String> {
        let reply = self.client.request(Command::Export)?;
        reply.header.export.ok_or_else(|| {
            reply
                .header
                .error
                .or(reply.header.save_error)
                .unwrap_or_else(|| "No export returned".into())
                .into()
        })
    }

    /// Decode a reply without ROM-backed fields (such as the Crystal map view).
    pub fn observation(reply: &Reply) -> Result<Observation> {
        Self::decode(reply, None)
    }

    /// Decode a reply with the session ROM where decoders need it.
    pub fn decode(reply: &Reply, rom: Option<&[u8]>) -> Result<Observation> {
        let game = crate::game::Game::from_id(&reply.header.game_id)
            .ok_or("Worker reported an unsupported game")?;
        Self::decode_samples(game, reply.header.frame, &reply.memory, rom)
    }

    pub(crate) fn decode_samples(
        game: crate::game::Game,
        frame: u64,
        memory: &[u8],
        rom: Option<&[u8]>,
    ) -> Result<Observation> {
        if game.gen3() {
            return Err(crate::game::unread(game));
        }
        if memory.len() != 2 * SNAPSHOT_BYTES {
            return Err("Worker returned no memory samples".into());
        }
        let previous = Snapshot::new(memory[..SNAPSHOT_BYTES].to_vec())?;
        let current = Snapshot::new(memory[SNAPSHOT_BYTES..].to_vec())?;
        crate::game::observe(game, rom, &previous, &current, frame)
    }
}

impl Driver for WorkerDriver<'_> {
    fn run(&mut self, segments: &[Segment]) -> Result<Observation> {
        let reply = self.request(segments)?;
        let observation = Self::decode(&reply, self.rom.as_deref())?;
        self.samples = reply.memory;
        Ok(observation)
    }

    fn frames(&self) -> u64 {
        self.frames
    }

    fn sampled(&self) -> &[u8] {
        self.memory()
    }

    fn wild_flee_threshold(&self, obs: &Observation) -> u8 {
        if self.conserve_road && crate::victory::wild_on_road(obs) {
            100
        } else {
            self.flee_below_percent()
        }
    }
}

/// Wraps a driver and writes one line to standard error whenever the scene,
/// the place, the battle, or the text changes. For reading a run afterwards.
pub struct Traced<'a, D: Driver> {
    pub inner: &'a mut D,
    last: String,
    output: fn(std::fmt::Arguments<'_>),
}

impl<'a, D: Driver> Traced<'a, D> {
    pub fn new(inner: &'a mut D) -> Self {
        Self::with_output(inner, Self::stderr)
    }

    pub fn stderr(text: std::fmt::Arguments<'_>) {
        use std::io::Write;
        let _ = writeln!(std::io::stderr().lock(), "{text}");
    }

    pub fn with_output(inner: &'a mut D, output: fn(std::fmt::Arguments<'_>)) -> Self {
        Self {
            inner,
            last: String::new(),
            output,
        }
    }
}

impl<D: Driver> Driver for Traced<'_, D> {
    fn run(&mut self, segments: &[Segment]) -> Result<Observation> {
        let observation = self.inner.run(segments)?;
        let place = observation.location.as_ref().map(|location| {
            format!(
                "{} {},{}",
                location.map.as_deref().unwrap_or("?"),
                location.x,
                location.y
            )
        });
        let battle = observation.battle.as_ref().map(|battle| {
            format!(
                "{:?} {}/{} vs {} L{} {}/{}",
                battle.kind,
                battle.player.hp,
                battle.player.max_hp,
                battle.opponent.species.as_deref().unwrap_or("?"),
                battle.opponent.level,
                battle.opponent.hp,
                battle.opponent.max_hp
            )
        });
        let text = observation.screen_text.as_ref().map(|lines| {
            lines
                .iter()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join(" / ")
        });
        let line = format!(
            "{:?} place={place:?} battle={battle:?} text={text:?}",
            observation.scene
        );
        if line != self.last {
            (self.output)(format_args!(
                "trace {} keys={:?} {line}",
                self.inner.frames(),
                segments.first().map(|segment| segment.keys)
            ));
            self.last = line;
        }
        Ok(observation)
    }

    fn frames(&self) -> u64 {
        self.inner.frames()
    }

    fn sampled(&self) -> &[u8] {
        self.inner.sampled()
    }
}

/// The error for an in-game save after which the revision is still `before`.
pub fn not_published(before: u64) -> String {
    format!(
        "The game showed its save message, but no new save was published (still revision {before}); earlier saves are intact"
    )
}

fn press(keys: u8, hold: u16, wait: u16) -> Vec<Segment> {
    vec![
        Segment {
            keys: u16::from(keys),
            frames: hold,
        },
        Segment {
            keys: 0,
            frames: wait,
        },
    ]
}

/// Press A through text until `done` holds, or fail after `budget` frames.
pub fn advance_until(
    driver: &mut impl Driver,
    budget: u64,
    mut done: impl FnMut(&Observation) -> bool,
) -> Result<Observation> {
    let limit = driver.frames() + budget;
    let mut observation = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    while !done(&observation) {
        if driver.frames() >= limit {
            return Err(format!(
                "Routine exceeded its {budget}-frame budget in scene {:?}",
                observation.scene
            )
            .into());
        }
        observation = driver.run(&press(A, 4, 12))?;
    }
    Ok(observation)
}

/// Wait without input until `done` holds, or fail after `budget` frames.
pub fn wait_until(
    driver: &mut impl Driver,
    budget: u64,
    mut done: impl FnMut(&Observation) -> bool,
) -> Result<Observation> {
    let limit = driver.frames() + budget;
    loop {
        let observation = driver.run(&[Segment { keys: 0, frames: 8 }])?;
        if done(&observation) {
            return Ok(observation);
        }
        if driver.frames() >= limit {
            return Err(format!("Wait exceeded its {budget}-frame budget").into());
        }
    }
}

fn shows(observation: &Observation, needle: &str) -> bool {
    observation
        .screen_text
        .as_ref()
        .is_some_and(|lines| lines.iter().any(|line| line.contains(needle)))
}

/// From a freshly booted new game, pass the title, intro, and naming screens
/// until the player controls the bedroom. Preset names are chosen instead of
/// NEW NAME so no keyboard entry is needed.
pub fn start_new_game(driver: &mut impl Driver, budget: u64) -> Result<Observation> {
    let limit = driver.frames() + budget;
    let mut observation = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    let mut presses = 0u64;
    loop {
        let in_bedroom = observation.scene == Scene::Overworld
            && position(&observation).is_some_and(|(map, _, _)| map == REDS_HOUSE_2F);
        if in_bedroom {
            return Ok(observation);
        }
        // Continuing a save that has a Pokemon never reaches a new game.
        if observation.scene == Scene::Overworld
            && observation
                .party
                .as_ref()
                .is_some_and(|party| !party.is_empty())
        {
            return Err("The title continued a saved game that already has a Pokemon".into());
        }
        if driver.frames() >= limit {
            return Err(
                format!("New game did not reach the bedroom within {budget} frames").into(),
            );
        }
        observation = if shows(&observation, "NEW NAME") {
            driver.run(&[press(DOWN, 4, 12), press(A, 4, 30)].concat())?
        } else {
            presses += 1;
            // Start leaves the title screen; A advances text and selects NEW GAME.
            let keys = if observation.scene == Scene::OutsideMap && presses.is_multiple_of(4) {
                START
            } else {
                A
            };
            driver.run(&press(keys, 4, 12))?
        };
    }
}

/// Boot a saved game: leave the title with Start, choose CONTINUE (the first
/// main-menu entry), and dismiss the save summary until the map is live.
pub fn continue_saved_game(driver: &mut impl Driver, budget: u64) -> Result<Observation> {
    let limit = driver.frames() + budget;
    let mut observation = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    let mut presses = 0u64;
    loop {
        if observation.scene == Scene::Overworld {
            let settled = settle(driver, budget)?;
            if settled.scene == Scene::Overworld {
                return Ok(settled);
            }
            observation = settled;
        }
        if driver.frames() >= limit {
            return Err(format!(
                "Saved game did not reach free control (scene {:?})",
                observation.scene
            )
            .into());
        }
        // Buttons are for the title, the menu, and the save summary, which
        // are all outside the map. Once the map is loading nothing is
        // pressed: the save may face a person or a tree, and an A that
        // lands as control returns would talk to it.
        observation = if observation.scene == Scene::OutsideMap {
            presses += 1;
            let keys = if presses.is_multiple_of(4) { START } else { A };
            driver.run(&press(keys, 4, 20))?
        } else {
            driver.run(&[Segment {
                keys: 0,
                frames: 24,
            }])?
        };
    }
}

pub const REDS_HOUSE_2F: u8 = 0x26;
pub const REDS_HOUSE_1F: u8 = 0x25;
pub const PALLET_TOWN: u8 = 0x00;
pub const OAKS_LAB: u8 = 0x28;

/// Wait until the scene and position agree across three consecutive readings
/// 16 frames apart. Warps update the map id before coordinates, so a single
/// stable-looking sample after a map change can still describe a transition.
pub fn settle(driver: &mut impl Driver, budget: u64) -> Result<Observation> {
    let limit = driver.frames() + budget;
    let mut previous = driver.run(&[Segment {
        keys: 0,
        frames: 16,
    }])?;
    let mut agreeing = 0;
    loop {
        let next = driver.run(&[Segment {
            keys: 0,
            frames: 16,
        }])?;
        if next.scene == previous.scene && position(&next) == position(&previous) {
            agreeing += 1;
            if agreeing >= 2 {
                return Ok(next);
            }
        } else {
            agreeing = 0;
        }
        if driver.frames() >= limit {
            return Err("State did not settle within its budget".into());
        }
        previous = next;
    }
}

pub fn position(observation: &Observation) -> Option<(u8, u8, u8)> {
    observation
        .location
        .as_ref()
        .map(|location| (location.map_id, location.x, location.y))
}

/// How a battle ended, judged from the last observation inside it. The party
/// afterward is not evidence: some scripted battles restore it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleOutcome {
    /// The opponent's active Pokemon had no HP left.
    Won,
    /// The player's active Pokemon had no HP left.
    Lost,
    /// Neither side was observed at 0 HP (for example, running away).
    Ended,
    /// The player's active Pokemon has no HP left and the battle is still
    /// open. Only `fight_with` returns this, when asked to.
    LeadFainted,
    /// The game offered a move that does not fit, and nothing was answered.
    /// Only `fight_with` returns this, when asked to.
    NewMove,
}

/// When `fight_with` stops and gives the controller back instead of
/// playing on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Returns {
    /// Stop as soon as the lead has no HP, with the battle still open.
    pub on_faint: bool,
    /// Stop when the game says a Pokemon is trying to learn a move that
    /// does not fit, before any answer.
    pub on_new_move: bool,
}

impl Returns {
    /// Play the battle to its end and decline a move that does not fit.
    pub const NEVER: Self = Self {
        on_faint: false,
        on_new_move: false,
    };
    /// Give the controller back on a faint and on a move offer.
    pub const TO_PLAYER: Self = Self {
        on_faint: true,
        on_new_move: true,
    };
}

fn text_contains(observation: &Observation, needle: &str) -> bool {
    observation
        .screen_text
        .as_ref()
        .is_some_and(|lines| lines.iter().any(|line| line.contains(needle)))
}

fn text_contains_ci(observation: &Observation, needle: &str) -> bool {
    let lower = needle.to_ascii_lowercase();
    observation.screen_text.as_ref().is_some_and(|lines| {
        lines
            .iter()
            .any(|line| line.to_ascii_lowercase().contains(&lower))
    })
}

/// The entry immediately after the `▶` cursor glyph on the current menu row.
fn cursor_entry(cursor_line: &str) -> Option<&str> {
    cursor_line.split('▶').nth(1).map(str::trim)
}

/// Which slot of the 2x2 battle command menu (`FIGHT`/`PKMN`/`PACK`/`RUN`)
/// currently holds the cursor, if this observation shows the main battle menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MainMenuCursor {
    Fight,
    Pkmn,
    Pack,
    Run,
}

/// A complete command row is required before recording a PP sample.
pub(crate) fn crystal_command_row(o: &Observation) -> bool {
    let Some(menu) = o.menu.as_ref() else {
        return false;
    };
    let Some((left, right)) = menu.cursor_line.split_once('\u{25b6}') else {
        return false;
    };
    let mut words = left.split_whitespace().chain(right.split_whitespace());
    main_battle_menu_cursor(o).is_some()
        && matches!(
            (words.next(), words.next(), words.next()),
            (Some("FIGHT"), Some("PKMN"), None) | (Some("PACK"), Some("RUN"), None)
        )
}

fn main_battle_menu_cursor(observation: &Observation) -> Option<MainMenuCursor> {
    let line = observation.menu.as_ref()?.cursor_line.as_str();
    if text_contains(observation, "TYPE/")
        || text_contains_ci(observation, "which pkmn?")
        || text_contains(observation, "CANCEL")
    {
        return None;
    }
    let marked = cursor_entry(line)?;
    let has_pair = line.contains("FIGHT")
        || line.contains("PKMN")
        || line.contains("PACK")
        || line.contains("ITEM")
        || line.contains("RUN");
    if !has_pair {
        return None;
    }
    if marked.starts_with("FIGHT") {
        Some(MainMenuCursor::Fight)
    } else if marked.starts_with("PKMN") {
        Some(MainMenuCursor::Pkmn)
    } else if marked.starts_with("PACK") || marked.starts_with("ITEM") {
        Some(MainMenuCursor::Pack)
    } else if marked.starts_with("RUN") {
        Some(MainMenuCursor::Run)
    } else {
        None
    }
}

/// How the scripted battler chooses moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovePolicy {
    /// Original power * accuracy * STAB * type effectiveness heuristic.
    LegacyTypeOnly,
    /// Gen 1/2 stat-aware expected damage, KO preference, and PP conservation.
    ExpectedDamage,
    /// Opt-in early Crystal League comparison. Reassess after each hit.
    MixedLeague,
    /// Budget direct hits against projected Karen and Lance move demand.
    CoverageLeague,
    /// Two-turn trainer search with the expected-damage policy as fallback.
    Expectiminimax,
}

/// Checked battle policy for `fight_with_plan`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattlePlan {
    pub move_policy: MovePolicy,
    /// Maximum accuracy-lowering moves (Smokescreen, Sand-Attack, Flash,
    /// Kinesis) used per trainer opponent. Zero disables setup.
    pub max_accuracy_drops: u8,
    /// Minimum estimated turns to KO before opening with an accuracy drop.
    pub setup_min_turns: u8,
    /// Rule 1 (#163): cure sleep, paralysis, poison, burn, or freeze with
    /// bag items when the bag is read.
    #[serde(default)]
    pub use_cures: bool,
    /// Rule 2 (#163): heal with bag items when observed incoming damage
    /// threatens a knockout and healing buys at least one net turn.
    #[serde(default)]
    pub use_heals: bool,
    /// Rule 3 (#163): switch when the active lead cannot hurt the opponent
    /// and a healthy party member can.
    #[serde(default)]
    pub switch_on_wall: bool,
    /// Rule 4 (#163): accept a strictly stronger level-up move without
    /// replacing protected field/HM moves or guessing on unreadable text.
    #[serde(default)]
    pub learn_better_moves: bool,
}

impl BattlePlan {
    /// Original baseline before #149, kept for paired arena comparisons.
    pub const LEGACY: Self = Self {
        move_policy: MovePolicy::LegacyTypeOnly,
        max_accuracy_drops: 0,
        setup_min_turns: 0,
        use_cures: false,
        use_heals: false,
        switch_on_wall: false,
        learn_better_moves: false,
    };
    /// Stat-aware expected damage, KO preference, and PP conservation only.
    pub const DAMAGE_ONLY: Self = Self {
        move_policy: MovePolicy::ExpectedDamage,
        max_accuracy_drops: 0,
        setup_min_turns: 0,
        use_cures: false,
        use_heals: false,
        switch_on_wall: false,
        learn_better_moves: false,
    };
    /// Stat-aware expected damage plus up to two accuracy drops against
    /// tough trainer opponents that take at least four turns to knock out.
    pub const SMOKESCREEN: Self = Self {
        move_policy: MovePolicy::ExpectedDamage,
        max_accuracy_drops: 2,
        setup_min_turns: 4,
        use_cures: false,
        use_heals: false,
        switch_on_wall: false,
        learn_better_moves: false,
    };
    /// #149 default plus status cures from bag items.
    pub const WITH_CURES: Self = Self {
        use_cures: true,
        ..Self::SMOKESCREEN
    };
    /// #149 default plus net-turn healing from bag items.
    pub const WITH_HEALS: Self = Self {
        use_heals: true,
        ..Self::SMOKESCREEN
    };
    /// #149 default plus switching when the lead cannot hurt the foe.
    pub const WITH_SWITCH: Self = Self {
        switch_on_wall: true,
        ..Self::SMOKESCREEN
    };
    /// #149 default plus accepting strictly better level-up moves.
    pub const WITH_NEW_MOVES: Self = Self {
        learn_better_moves: true,
        ..Self::SMOKESCREEN
    };
    /// All four #163 rules enabled for paired comparison against `DEFAULT`.
    pub const TACTICAL: Self = Self {
        use_cures: true,
        use_heals: true,
        switch_on_wall: true,
        learn_better_moves: true,
        ..Self::SMOKESCREEN
    };
    /// Opt-in arena candidate. Keep the same item and party guards as TACTICAL.
    pub const SEARCH: Self = Self {
        move_policy: MovePolicy::Expectiminimax,
        ..Self::TACTICAL
    };
    /// Default policy used by `fight` and `fight_with` (unchanged until a
    /// live Morty paired benchmark confirms promotion).
    pub const DEFAULT: Self = Self::SMOKESCREEN;
}

impl Default for BattlePlan {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// High-level action selected for one turn in a trainer or wild battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleAction {
    UseMove(usize),
    UseItem { item: u8, name: &'static str },
    SwitchTo(usize),
}

const MAX_CURES_PER_OPPONENT: u8 = 3;
const MAX_PACK_POCKET_SWITCHES: u8 = 4;
const MAX_PACK_ROWS: u8 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OpponentKey {
    species_index: u8,
    level: u8,
    max_hp: u16,
    dvs: crate::game::Dvs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PlayerKey {
    species_index: u8,
    level: u8,
    dvs: crate::game::Dvs,
}

impl PlayerKey {
    fn of(mon: &crate::observation::Pokemon) -> Self {
        Self {
            species_index: mon.species_index,
            level: mon.level,
            dvs: mon.dvs,
        }
    }

    fn unique_live_slot(self, party: &[crate::observation::Pokemon]) -> Option<usize> {
        let mut matches = party.iter().enumerate().filter(|(_, mon)| {
            !mon.egg && mon.hp > 0 && mon.hp <= mon.max_hp && Self::of(mon) == self
        });
        let (slot, _) = matches.next()?;
        matches.next().is_none().then_some(slot)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingItem {
    item: u8,
    name: &'static str,
    count_before: u8,
    is_cure: bool,
    pocket_switches: u8,
    rows_seen: u8,
    selected: bool,
    left_main_menu: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingSwitch {
    party_slot: usize,
    game_id: String,
    party: Vec<crate::observation::Pokemon>,
    battle: crate::observation::Battle,
    selected: bool,
    attempted: bool,
    left_main_menu: bool,
}

/// Per-battle state keeping setup, cures, heals, switches, and move learning
/// bounded and loop-free.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BattleState {
    /// Crystal replaces TYPE/ with Disabled! only while hovering this move.
    disabled_slot: Option<usize>,
    opponent: Option<OpponentKey>,
    last_opponent_hp: u16,
    last_player: Option<PlayerKey>,
    last_player_hp: u16,
    max_observed_hit_on_us: u32,
    active_party_slot: usize,
    drops_used: u8,
    pending_drop: bool,
    cures_used: u8,
    switch_blocked: bool,
    failed_items: Vec<u8>,
    pending_item: Option<PendingItem>,
    pending_switch: Option<PendingSwitch>,
    pending_new_move_id: Option<u8>,
}

impl BattleState {
    fn observe(&mut self, observation: &Observation) {
        if let Some(battle) = &observation.battle {
            let opp_key = OpponentKey {
                species_index: battle.opponent.species_index,
                level: battle.opponent.level,
                max_hp: battle.opponent.max_hp,
                dvs: battle.opponent.dvs,
            };
            if self.opponent != Some(opp_key)
                || (self.last_opponent_hp == 0 && battle.opponent.hp > 0)
            {
                self.opponent = Some(opp_key);
                self.drops_used = 0;
                self.pending_drop = false;
                self.cures_used = 0;
                if self.pending_switch.is_none() {
                    self.switch_blocked = false;
                }
                self.max_observed_hit_on_us = 0;
            }
            self.last_opponent_hp = battle.opponent.hp;

            let player_key = PlayerKey::of(&battle.player);
            if self.last_player != Some(player_key) {
                self.disabled_slot = None;
                if let Some(party) = &observation.party
                    && let Some(idx) = player_key.unique_live_slot(party)
                {
                    self.active_party_slot = idx;
                }
                self.last_player = Some(player_key);
                self.last_player_hp = battle.player.hp;
                self.max_observed_hit_on_us = 0;
                if let Some(pending) = &self.pending_switch
                    && pending.attempted
                {
                    self.switch_blocked = player_key
                        != PlayerKey::of(&pending.party[pending.party_slot])
                        || observation
                            .party
                            .as_deref()
                            .and_then(|party| player_key.unique_live_slot(party))
                            != Some(pending.party_slot);
                    self.pending_switch = None;
                }
            } else {
                if battle.player.hp < self.last_player_hp {
                    let drop = u32::from(self.last_player_hp - battle.player.hp);
                    self.max_observed_hit_on_us = self.max_observed_hit_on_us.max(drop);
                }
                self.last_player_hp = battle.player.hp;
            }
        }
        let in_move_menu = observation.scene == Scene::Battle
            && text_contains(observation, "TYPE/")
            && observation.menu.is_some();
        if self.pending_drop
            && observation.scene != Scene::Unknown
            && (!in_move_menu || self.last_opponent_hp == 0)
        {
            self.drops_used = self.drops_used.saturating_add(1);
            self.pending_drop = false;
        }
        if let Some(game) = crate::game::Game::from_id(&observation.game_id)
            && let Some(lines) = observation.screen_text.as_deref()
            && (text_contains(observation, "trying to") || text_contains(observation, "make room"))
            && let Some(move_id) = parse_offered_move(game, lines)
        {
            self.pending_new_move_id = Some(move_id);
        }
        let on_main_menu = main_battle_menu_cursor(observation).is_some();
        if on_main_menu {
            self.disabled_slot = None;
        }
        if observation.scene == Scene::Battle && !on_main_menu {
            if let Some(pending) = self.pending_item.as_mut() {
                pending.left_main_menu = true;
            }
            if let Some(pending) = self.pending_switch.as_mut() {
                pending.left_main_menu = true;
            }
        }
        // A knockout after an item can go straight to forced replacement.
        // Reconcile the spent item before that party list can be mistaken
        // for another request to target the fainted user.
        let fainted = observation
            .battle
            .as_ref()
            .is_some_and(|b| b.player.hp == 0);
        if on_main_menu || fainted {
            if self
                .pending_item
                .is_some_and(|pending| pending.left_main_menu)
                && let Some(pending) = self.pending_item.take()
            {
                let count_now = observation
                    .pockets
                    .as_ref()
                    .and_then(|pockets| pockets.item_count(pending.item));
                match count_now {
                    Some(now) if now < pending.count_before => {
                        if pending.is_cure {
                            self.cures_used = self.cures_used.saturating_add(1);
                        }
                    }
                    _ if pending.selected && !self.failed_items.contains(&pending.item) => {
                        self.failed_items.push(pending.item);
                    }
                    _ => {}
                }
            }
            if self
                .pending_switch
                .as_ref()
                .is_some_and(|pending| pending.left_main_menu)
                && let Some(pending) = self.pending_switch.take()
                && pending.attempted
                && self.active_party_slot != pending.party_slot
            {
                self.switch_blocked = true;
            }
        }
    }

    pub fn drops_used(&self) -> u8 {
        self.drops_used
    }

    pub fn cures_used(&self) -> u8 {
        self.cures_used
    }

    pub fn switch_blocked(&self) -> bool {
        self.switch_blocked
    }
}

/// Only suppress an item for a reliable immediate finish by the move
/// we would actually select. A minimum damage roll assumes a hit.
fn reliable_finish(observation: &Observation, plan: &BattlePlan, state: &BattleState) -> bool {
    let Some(battle) = observation.battle.as_ref() else {
        return false;
    };
    let user = &battle.player;
    let foe = &battle.opponent;
    if foe.hp == 0
        || user.hp == 0
        || !matches!(
            crate::story::decode_gen2_status(user.status),
            crate::story::StatusCondition::Healthy
                | crate::story::StatusCondition::Poisoned
                | crate::story::StatusCondition::Burned
        )
    {
        return false;
    }
    let game = crate::game::Game::Crystal;
    let Some(slot) = choose_move(observation, plan, state) else {
        return false;
    };
    let id = user.moves.ids[slot];
    let Some(data) = crate::game::move_data(game, id) else {
        return false;
    };
    if data.name == "FUTURE_SIGHT"
        || data.name == "VITAL_THROW"
        || (data.power == 1 && data.effect != "EFFECT_REVERSAL")
        || (data.effect != "EFFECT_ALWAYS_HIT"
            && (data.accuracy < 100
                || battle
                    .modifiers
                    .is_some_and(|[us, them]| us.accuracy < 0 || them.evasion > 0)))
    {
        return false;
    }
    crate::game::estimate_move(game, id, user, foe)
        .is_some_and(|est| est.min_damage >= u32::from(foe.hp))
}

fn can_hurt_opponent(
    game: crate::game::Game,
    attacker: &crate::observation::Pokemon,
    defender: &crate::observation::Pokemon,
) -> u32 {
    (0..4)
        .filter(|&slot| attacker.moves.ids[slot] != 0 && attacker.moves.pp[slot] > 0)
        .filter_map(|slot| {
            crate::game::estimate_move(game, attacker.moves.ids[slot], attacker, defender)
                .map(|est| est.expected_score)
        })
        .max()
        .unwrap_or(0)
}

// A split stack can select the wrong inventory row and make the expected
// post-use quantity ambiguous. Never pool stacks when authorizing an item.
fn battle_stock(o: &Observation) -> Option<&[crate::observation::ItemCount]> {
    if o.unknown.contains_key("battle") {
        return None;
    }
    crate::league_shop::checked_items(o).ok()
}

fn choose_cure_item(
    observation: &Observation,
    plan: &BattlePlan,
    state: &BattleState,
) -> Option<(u8, &'static str, u8)> {
    if !plan.use_cures || state.cures_used >= MAX_CURES_PER_OPPONENT {
        return None;
    }
    let battle = observation.battle.as_ref()?;
    if battle.kind != crate::observation::BattleKind::Trainer {
        return None;
    }
    let game = crate::game::Game::from_id(&observation.game_id)?;
    if game != crate::game::Game::Crystal {
        return None;
    }
    let items = battle_stock(observation)?;
    let status = crate::story::decode_gen2_status(battle.player.status);
    if matches!(
        status,
        crate::story::StatusCondition::Healthy | crate::story::StatusCondition::Other(_)
    ) {
        return None;
    }
    if u32::from(battle.player.hp) * 3 <= u32::from(battle.player.max_hp)
        || u32::from(battle.player.hp) <= state.max_observed_hit_on_us
    {
        return None;
    }
    if reliable_finish(observation, plan, state) {
        return None;
    }
    for entry in crate::game::crystal_care::CRYSTAL_CURE_ITEMS {
        if !entry.effect.cures(status) || state.failed_items.contains(&entry.item) {
            continue;
        }
        let count = items
            .iter()
            .find(|stack| stack.item == entry.item)
            .map_or(0, |s| s.count);
        if count > 0 {
            return Some((entry.item, entry.name, count));
        }
    }
    None
}

fn choose_heal_item(
    observation: &Observation,
    plan: &BattlePlan,
    state: &BattleState,
) -> Option<(u8, &'static str, u8)> {
    if !plan.use_heals {
        return None;
    }
    let battle = observation.battle.as_ref()?;
    if battle.kind != crate::observation::BattleKind::Trainer {
        return None;
    }
    let game = crate::game::Game::from_id(&observation.game_id)?;
    if game != crate::game::Game::Crystal {
        return None;
    }
    let items = battle_stock(observation)?;
    let hp = u32::from(battle.player.hp);
    let max_hp = u32::from(battle.player.max_hp);
    if hp == 0 || hp >= max_hp {
        return None;
    }
    // Lance can change the weather. The neutral damage estimate alone
    // cannot justify declining medicine when the lead is in danger.
    let champion = crate::walk::map_key(observation) == Some((Some(16), 7));
    let threat = if state.max_observed_hit_on_us > 0 {
        state.max_observed_hit_on_us
    } else if hp * 3 <= max_hp || (champion && hp * 2 <= max_hp) {
        (max_hp / if champion { 2 } else { 3 }).max(1)
    } else {
        return None;
    };
    if hp > threat {
        return None;
    }
    let faster = battle.player.stats.speed > battle.opponent.stats.speed;
    if faster && !champion && reliable_finish(observation, plan, state) {
        return None;
    }
    let missing = max_hp - hp;
    struct Pick {
        rank: (u8, bool, bool, u32),
        item: u8,
        name: &'static str,
        count: u8,
    }
    let mut best: Option<Pick> = None;
    for entry in crate::game::crystal_care::CRYSTAL_HEAL_ITEMS {
        if state.failed_items.contains(&entry.item) {
            continue;
        }
        let count = items
            .iter()
            .find(|stack| stack.item == entry.item)
            .map_or(0, |s| s.count);
        if count == 0 {
            continue;
        }
        // Treat full-heal items (`amount: None`) as larger than Hyper Potion
        // so Max Potions and Full Restores stay conserved on Pokemon with
        // `max_hp < 200`.
        let nominal = entry.amount.map_or_else(|| max_hp.max(500), u32::from);
        let healed_hp = match entry.amount {
            Some(amount) => (hp + u32::from(amount)).min(max_hp),
            None => max_hp,
        };
        let buys_net_turn = if faster {
            healed_hp > threat
        } else {
            healed_hp > threat.saturating_mul(2)
        };
        if !buys_net_turn {
            continue;
        }
        let gain = healed_hp - hp;
        let waste = nominal.saturating_sub(gain);
        let tier = if gain.saturating_mul(4) >= missing.saturating_mul(3)
            && healed_hp > threat.saturating_mul(2)
            && waste.saturating_mul(2) <= nominal
        {
            0
        } else if gain.saturating_mul(2) >= missing && healed_hp > threat.saturating_mul(2) {
            1
        } else if gain.saturating_mul(2) >= missing {
            2
        } else {
            3
        };
        // Prefer the best HP fit with low waste, then fixed-amount heals before
        // full-heal items, non-status cures before Full Restore, and smallest
        // nominal heal so Hyper/Max Potions and Full Restores stay conserved.
        let combined = entry.cures_status
            && plan.use_cures
            && crate::game::crystal_care::CureEffect::Any
                .cures(crate::story::decode_gen2_status(battle.player.status));
        let rank = (
            if combined { 0 } else { tier + 1 },
            entry.amount.is_none(),
            entry.cures_status,
            nominal,
        );
        if best.as_ref().is_none_or(|prev| rank < prev.rank) {
            best = Some(Pick {
                rank,
                item: entry.item,
                name: entry.name,
                count,
            });
        }
    }
    best.map(|pick| (pick.item, pick.name, pick.count))
}

fn switch_observed(observation: &Observation) -> bool {
    observation.scene == Scene::Battle
        && !observation.unknown.keys().any(|key| {
            matches!(
                key.split(['.', '[']).next(),
                Some("scene" | "battle" | "party" | "menu" | "screen_text")
            )
        })
}

fn choose_switch_slot(
    observation: &Observation,
    plan: &BattlePlan,
    state: &BattleState,
) -> Option<usize> {
    if !plan.switch_on_wall || state.switch_blocked || !switch_observed(observation) {
        return None;
    }
    let battle = observation.battle.as_ref()?;
    if battle.kind != crate::observation::BattleKind::Trainer || battle.opponent.hp == 0 {
        return None;
    }
    let game = crate::game::Game::from_id(&observation.game_id)?;
    if can_hurt_opponent(game, &battle.player, &battle.opponent) > 0 {
        return None;
    }
    let party = observation.party.as_ref()?;
    let active_key = PlayerKey::of(&battle.player);
    let active = active_key.unique_live_slot(party)?;
    if !(2..=6).contains(&party.len())
        || battle.player.egg
        || state.last_player.is_some_and(|last| last != active_key)
        || active != state.active_party_slot
        || party[active].hp != battle.player.hp
        || party[active].max_hp != battle.player.max_hp
        || party[active].status != battle.player.status
        || party[active].moves != battle.player.moves
    {
        return None;
    }
    party
        .iter()
        .enumerate()
        .filter(|(idx, mon)| {
            *idx != active && PlayerKey::of(mon).unique_live_slot(party) == Some(*idx)
        })
        .filter_map(|(idx, mon)| {
            let score = can_hurt_opponent(game, mon, &battle.opponent);
            (score > 0).then_some((score, mon.hp, std::cmp::Reverse(idx), idx))
        })
        .max()
        .map(|(_, _, _, idx)| idx)
}

fn remaining_drops(plan: &BattlePlan, state: &BattleState) -> u8 {
    if state.pending_drop {
        0
    } else {
        plan.max_accuracy_drops.saturating_sub(state.drops_used)
    }
}

/// Search can decline a permitted item or switch. No new action can be
/// introduced by a forecast. Unsupported positions use the original policy.
pub fn choose_battle_action(
    observation: &Observation,
    plan: &BattlePlan,
    state: &BattleState,
) -> Option<BattleAction> {
    let item = |(item, name, _)| BattleAction::UseItem { item, name };
    let cure = choose_cure_item(observation, plan, state).map(item);
    let heal = choose_heal_item(observation, plan, state).map(item);
    let switch = choose_switch_slot(observation, plan, state).map(BattleAction::SwitchTo);
    if state.disabled_slot.is_none() && plan.move_policy == MovePolicy::Expectiminimax {
        let allowed: Vec<_> = [cure, heal, switch].into_iter().flatten().collect();
        if let Some(action) =
            crate::battle_search::choose(observation, remaining_drops(plan, state), &allowed)
        {
            return Some(action);
        }
    }
    cure.or(heal)
        .or(switch)
        .or_else(|| heuristic_move(observation, plan, state).map(BattleAction::UseMove))
}

/// Parse the offered move ID from Crystal/Yellow level-up move-learning text.
/// Returns `None` when the text is truncated, ambiguous, or names an unknown move.
pub fn parse_offered_move(game: crate::game::Game, rows: &[String]) -> Option<u8> {
    let joined = rows
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let lower = joined.to_ascii_lowercase();
    let tail = if let Some(idx) = lower.find("trying to learn ") {
        &joined[idx + "trying to learn ".len()..]
    } else {
        let idx = lower.find("make room for ")?;
        &joined[idx + "make room for ".len()..]
    };
    let candidate = tail
        .split(['!', '?', '.', '\n'])
        .next()
        .map(str::trim)
        .filter(|name| !name.is_empty())?;
    crate::game::find_move_id(game, candidate)
}

/// Choose which move slot (0..4) to replace with `new_move_id`, never touching
/// `protected_moves` and only replacing when `new_move_id` scores strictly higher
/// than the weakest replaceable move.
pub fn choose_forgotten_slot(
    game: crate::game::Game,
    learner: &crate::observation::Pokemon,
    new_move_id: u8,
    protected_moves: &[u8],
) -> Option<usize> {
    let new_score = crate::game::move_keep_score(game, new_move_id, learner);
    if new_score == 0 {
        return None;
    }
    let worst = (0..4)
        .filter_map(|slot| {
            let id = learner.moves.ids[slot];
            if id == 0 || protected_moves.contains(&id) {
                return None;
            }
            let score = crate::game::move_keep_score(game, id, learner);
            Some((score, std::cmp::Reverse(slot), slot))
        })
        .min()?;
    (new_score > worst.0).then_some(worst.2)
}

fn default_protected_moves(game: crate::game::Game) -> &'static [u8] {
    match game {
        crate::game::Game::Crystal => crate::game::crystal_care::PROTECTED_HM_MOVES,
        _ => &[],
    }
}

// A second Pack visit can reopen below the requested medicine. Recover
// the direction from two identified stacks, keeping the same row bound.
fn medicine_above(observation: &Observation, cursor: &str, target: u8) -> bool {
    use crate::game::crystal_care::{CRYSTAL_CURE_ITEMS, CRYSTAL_HEAL_ITEMS};
    let Some(items) = observation
        .pockets
        .as_ref()
        .and_then(|p| p.items.as_deref())
    else {
        return false;
    };
    let name = cursor.trim();
    let current = CRYSTAL_CURE_ITEMS
        .iter()
        .map(|i| (i.item, i.name))
        .chain(CRYSTAL_HEAL_ITEMS.iter().map(|i| (i.item, i.name)))
        .find(|(_, label)| *label == name)
        .map(|(id, _)| id);
    let Some(current) = current else {
        return false;
    };
    let position = |id| {
        let mut found = items
            .iter()
            .enumerate()
            .filter(|(_, s)| s.item == id && s.count > 0);
        let (index, _) = found.next()?;
        found.next().is_none().then_some(index)
    };
    matches!((position(target),position(current)), (Some(want),Some(here)) if want < here)
}

fn pack_row_matches(cursor_line: &str, name: &str) -> bool {
    let cleaned = cursor_line
        .trim_start_matches(|c: char| !c.is_ascii_alphanumeric())
        .to_ascii_uppercase();
    let needle = name.to_ascii_uppercase();
    let Some(rest) = cleaned.strip_prefix(&needle) else {
        return false;
    };
    rest.is_empty() || rest.starts_with([' ', '×', 'x', 'X'])
}

/// The best-scoring usable damaging move slot for the active battler, using
/// Gen 1/2 split stats, KO preference, accuracy, and PP conservation.
/// Stateless callers never receive setup moves (preventing loops).
pub fn best_move(observation: &Observation) -> Option<usize> {
    choose_move(
        observation,
        &BattlePlan::DAMAGE_ONLY,
        &BattleState::default(),
    )
}

/// Choose a usable move slot under `plan` and the current `state`.
pub fn choose_move(
    observation: &Observation,
    plan: &BattlePlan,
    state: &BattleState,
) -> Option<usize> {
    if state.disabled_slot.is_none()
        && plan.move_policy == MovePolicy::Expectiminimax
        && let Some(BattleAction::UseMove(slot)) =
            crate::battle_search::choose(observation, remaining_drops(plan, state), &[])
    {
        return Some(slot);
    }
    heuristic_move(observation, plan, state)
}

fn heuristic_move(
    observation: &Observation,
    plan: &BattlePlan,
    state: &BattleState,
) -> Option<usize> {
    let battle = observation.battle.as_ref()?;
    let game = crate::game::Game::from_id(&observation.game_id)?;
    let moves = &battle.player.moves;
    let usable: Vec<usize> = (0..4)
        .filter(|&slot| {
            Some(slot) != state.disabled_slot && moves.ids[slot] != 0 && moves.pp[slot] > 0
        })
        .collect();
    if usable.is_empty() {
        return None;
    }
    if plan.move_policy == MovePolicy::LegacyTypeOnly {
        let attacker = crate::game::species_types(game, battle.player.species_index)?;
        let defender = crate::game::species_types(game, battle.opponent.species_index)?;
        return usable.into_iter().max_by_key(|&slot| {
            (
                crate::game::move_score(game, moves.ids[slot], attacker, defender),
                std::cmp::Reverse(slot),
            )
        });
    }
    let opponent_hp = u32::from(battle.opponent.hp);
    let mut best_ko: Option<(u8, u8, u32, u8, u8, std::cmp::Reverse<usize>)> = None;
    let mut best_damage_key: Option<(u32, u8, u8, u8, std::cmp::Reverse<usize>)> = None;
    let mut best_avg_damage = 0u32;
    for &slot in &usable {
        let Some(est) =
            crate::game::estimate_move(game, moves.ids[slot], &battle.player, &battle.opponent)
        else {
            continue;
        };
        let remaining_pp = moves.pp[slot];
        if opponent_hp > 0 && est.min_damage >= opponent_hp {
            // Guaranteed KO on hit: maximize accuracy, then conserve low-PP
            // strong moves (prefer higher max PP, then higher remaining PP).
            let key = (
                2u8,
                est.accuracy,
                0u32,
                est.max_pp,
                remaining_pp,
                std::cmp::Reverse(slot),
            );
            if best_ko.is_none_or(|best| key > best) {
                best_ko = Some(key);
            }
        } else if opponent_hp > 0 && est.average_damage >= opponent_hp {
            // Roll-dependent KO: prefer higher accuracy, then higher expected
            // damage (higher KO odds), then PP conservation.
            let key = (
                1u8,
                est.accuracy,
                est.expected_score,
                est.max_pp,
                remaining_pp,
                std::cmp::Reverse(slot),
            );
            if best_ko.is_none_or(|best| key > best) {
                best_ko = Some(key);
            }
        }
        let dmg_key = (
            est.expected_score,
            est.accuracy,
            est.max_pp,
            remaining_pp,
            std::cmp::Reverse(slot),
        );
        if best_damage_key.is_none_or(|best| dmg_key > best) {
            best_damage_key = Some(dmg_key);
            best_avg_damage = est.average_damage;
        }
    }
    if let Some((_, _, _, _, _, std::cmp::Reverse(slot))) = best_ko {
        return Some(slot);
    }
    let Some((_, _, _, _, std::cmp::Reverse(dmg_slot))) = best_damage_key else {
        // No usable damaging move scored; fall back to the first usable slot.
        return usable.first().copied();
    };
    let can_setup = battle.kind == crate::observation::BattleKind::Trainer
        && plan.max_accuracy_drops > 0
        && !state.pending_drop
        && state.drops_used < plan.max_accuracy_drops
        && best_avg_damage > 0
        && opponent_hp.div_ceil(best_avg_damage) >= u32::from(plan.setup_min_turns)
        && u32::from(battle.player.hp) * 2 > u32::from(battle.player.max_hp)
        && opponent_hp * 2 >= u32::from(battle.opponent.max_hp);
    if can_setup
        && let Some(setup_slot) = usable
            .iter()
            .copied()
            .filter(|&slot| crate::game::is_accuracy_drop_move(game, moves.ids[slot]))
            .max_by_key(|&slot| {
                let accuracy =
                    crate::game::move_data(game, moves.ids[slot]).map_or(0, |d| d.accuracy);
                (accuracy, moves.pp[slot], std::cmp::Reverse(slot))
            })
    {
        return Some(setup_slot);
    }
    // With no KO available, keep scarce PP if another accurate attack
    // needs no extra turns even on minimum rolls. Restrict this decision
    // to early League rooms and a healthy lead. Never delay a knockout.
    if game == crate::game::Game::Crystal
        && plan.use_heals
        && matches!(crate::walk::map_key(observation), Some((Some(16), 3..=5)))
        && battle.kind == crate::observation::BattleKind::Trainer
        && u32::from(battle.player.hp) * 2 > u32::from(battle.player.max_hp)
    {
        if observation.scene != Scene::Battle
            || observation.unknown.keys().any(|k| {
                matches!(
                    k.split(['.', '[']).next(),
                    Some("battle" | "location" | "party" | "scene" | "menu" | "screen_text")
                )
            })
        {
            return Some(dmg_slot);
        }
        if plan.move_policy == MovePolicy::CoverageLeague {
            if state.disabled_slot.is_none() {
                return coverage_opener(battle, &usable, dmg_slot).or(Some(dmg_slot));
            }
            return Some(dmg_slot);
        }
        return reserve_attack(battle, &usable, dmg_slot)
            .or_else(|| {
                if plan.move_policy == MovePolicy::MixedLeague
                    && state.disabled_slot.is_none()
                    && battle.player.status == 0
                {
                    mixed_opener(battle, &usable, dmg_slot)
                } else {
                    None
                }
            })
            .or(Some(dmg_slot));
    }
    Some(dmg_slot)
}

// Budget two uses per preferred late-room matchup. Spend only surplus PP
// on an opener if repeating the best move would dip into that budget.
// Compare short lines on both average and minimum rolls, conditional on
// hitting. Reassess every turn, including after misses and enemy healing.
fn coverage_opener(
    battle: &crate::observation::Battle,
    usable: &[usize],
    best: usize,
) -> Option<usize> {
    use crate::game::{Game, estimate_move, move_data};
    let moves = &battle.player.moves;
    let reserve = crate::league_readiness::preferred_uses(&battle.player)?.map(|n| n * 2);
    let hp = u32::from(battle.opponent.hp);
    if reserve[best] == 0 || hp > u32::from(battle.opponent.max_hp) {
        return None;
    }
    // Keep estimates for indirect, variable, recoil and multi-hit effects
    // out of the turn comparison.
    let estimate = |slot: usize| {
        let id = moves.ids[slot];
        let data = move_data(Game::Crystal, id)?;
        if data.power <= 1
            || !matches!(
                data.effect,
                "EFFECT_NORMAL_HIT"
                    | "EFFECT_FLINCH_HIT"
                    | "EFFECT_BURN_HIT"
                    | "EFFECT_FLAME_WHEEL"
                    | "EFFECT_PARALYZE_HIT"
                    | "EFFECT_FREEZE_HIT"
                    | "EFFECT_POISON_HIT"
                    | "EFFECT_CONFUSE_HIT"
                    | "EFFECT_LEECH_HIT"
                    | "EFFECT_SPEED_DOWN_HIT"
                    | "EFFECT_SP_DEF_DOWN_HIT"
                    | "EFFECT_ACCURACY_DOWN_HIT"
                    | "EFFECT_DEFENSE_DOWN_HIT"
                    | "EFFECT_ALWAYS_HIT"
            )
        {
            return None;
        }
        estimate_move(Game::Crystal, id, &battle.player, &battle.opponent)
    };
    let first = estimate(best)?;
    if first.two_turn
        || first.min_damage == 0
        || hp <= (first.average_damage * 255).div_ceil(236) + 1
    {
        return None;
    }
    let turns = hp.div_ceil(first.min_damage);
    let average_turns = hp.div_ceil(first.average_damage);
    if !(2..=3).contains(&turns) || u32::from(moves.pp[best]) >= u32::from(reserve[best]) + turns {
        return None;
    }
    usable
        .iter()
        .copied()
        .filter_map(|slot| {
            let spare = moves.pp[slot].saturating_sub(reserve[slot]);
            if slot == best || spare == 0 {
                return None;
            }
            let alt = estimate(slot)?;
            if alt.two_turn || alt.accuracy < 95 || alt.min_damage == 0 {
                return None;
            }
            let alone = hp.div_ceil(alt.min_damage) <= turns.min(u32::from(spare))
                && hp.div_ceil(alt.average_damage) <= average_turns;
            let combined = u32::from(moves.pp[best]) >= turns - 1
                && alt.min_damage + (turns - 1) * first.min_damage >= hp
                && alt.average_damage + (average_turns - 1) * first.average_damage >= hp;
            (alone || combined).then_some((
                alone,
                alt.accuracy,
                alt.expected_score,
                spare,
                std::cmp::Reverse(slot),
            ))
        })
        .max()
        .map(|(_, _, _, _, slot)| slot.0)
}

// Spend one abundant move first if a single remaining use of the preferred
// move would finish the current HP at the estimated minimum rolls. The next
// turn always reads a new observation. Never schedule a second hit here.
fn mixed_opener(
    battle: &crate::observation::Battle,
    usable: &[usize],
    best: usize,
) -> Option<usize> {
    use crate::game::{Game, estimate_move};
    let moves = &battle.player.moves;
    let estimate = |slot: usize| {
        estimate_move(
            Game::Crystal,
            moves.ids[slot],
            &battle.player,
            &battle.opponent,
        )
    };
    let first = estimate(best)?;
    let hp = u32::from(battle.opponent.hp);
    if first.two_turn
        || first.min_damage == 0
        || moves.pp[best] > 15
        || hp.div_ceil(first.min_damage) != 2
        || hp <= (first.average_damage * 255).div_ceil(236) + 1
    {
        return None;
    }
    usable
        .iter()
        .copied()
        .filter_map(|slot| {
            let other = estimate(slot)?;
            (moves.pp[slot] > moves.pp[best]
                && !other.two_turn
                && other.accuracy >= 95
                && other.min_damage > 0
                && first.min_damage + other.min_damage >= hp)
                .then_some((
                    other.accuracy,
                    other.expected_score,
                    moves.pp[slot],
                    std::cmp::Reverse(slot),
                ))
        })
        .max()
        .map(|(_, _, _, slot)| slot.0)
}

fn reserve_attack(
    battle: &crate::observation::Battle,
    usable: &[usize],
    best: usize,
) -> Option<usize> {
    let moves = &battle.player.moves;
    let estimate = |slot: usize| {
        crate::game::estimate_move(
            crate::game::Game::Crystal,
            moves.ids[slot],
            &battle.player,
            &battle.opponent,
        )
    };
    let first = estimate(best)?;
    let hp = u32::from(battle.opponent.hp);
    if first.two_turn || first.min_damage == 0 || hp <= first.average_damage || moves.pp[best] > 10
    {
        return None;
    }
    let turns = hp.div_ceil(first.min_damage);
    if turns != 2 {
        return None;
    }
    usable
        .iter()
        .copied()
        .filter_map(|slot| {
            let e = estimate(slot)?;
            (moves.pp[slot] > moves.pp[best]
                && !e.two_turn
                && e.min_damage > 0
                && e.accuracy >= 95
                && hp.div_ceil(e.min_damage) <= turns)
                .then_some((
                    e.accuracy,
                    e.expected_score,
                    moves.pp[slot],
                    std::cmp::Reverse(slot),
                ))
        })
        .max()
        .map(|(_, _, _, slot)| slot.0)
}

/// The current HP on a party list row such as `▶  QUILAVA     0/ 45`: the
/// number before the slash. None when the row has no slash.
fn row_hp(row: &str) -> Option<u32> {
    // The HP is the last field of the row, so a slash in a nickname is
    // not mistaken for it.
    let before = &row[..row.rfind('/')?];
    let digits: String = before
        .chars()
        .rev()
        .skip_while(|character| character.is_whitespace())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.chars().rev().collect::<String>().parse().ok()
}

/// Input for one battle decision under the given plan, state, and protected moves.
fn battle_input_with_plan_and_protected(
    observation: &Observation,
    plan: &BattlePlan,
    state: &mut BattleState,
    protected_moves: &[u8],
) -> Vec<Segment> {
    let cursor = observation.menu.as_ref();
    let game = crate::game::Game::from_id(&observation.game_id);
    // Stay bound to the decision made on PKMN. A changed list cannot turn
    // into a forced replacement or an item target while we back out.
    if let Some(pending) = state.pending_switch.as_mut()
        && main_battle_menu_cursor(observation).is_none()
    {
        if pending.attempted {
            return press(B, 4, 12);
        }
        if state.switch_blocked
            || !plan.switch_on_wall
            || !switch_observed(observation)
            || observation.game_id != pending.game_id
            || observation.party.as_ref() != Some(&pending.party)
            || observation.battle.as_ref() != Some(&pending.battle)
        {
            state.switch_blocked = true;
            return press(B, 4, 12);
        }
        let Some(menu) = cursor else {
            return press(0, 4, 8);
        };
        let mut marked = observation
            .screen_text
            .iter()
            .flatten()
            .filter(|line| line.contains('\u{25b6}'));
        if marked.next().map(|line| line.trim()) != Some(menu.cursor_line.as_str())
            || marked.next().is_some()
            || menu.cursor_line.matches('\u{25b6}').count() != 1
        {
            state.switch_blocked = true;
            return press(B, 4, 12);
        }
        if cursor_entry(&menu.cursor_line) == Some("SWITCH") && pending.selected {
            pending.attempted = true;
            return press(A, 4, 16);
        }
        if text_contains_ci(observation, "which pkmn?")
            && !text_contains_ci(observation, "use on")
            && let Some(current) = usize::from(menu.current_item).checked_sub(1)
            && current < pending.party.len()
        {
            match current.cmp(&pending.party_slot) {
                std::cmp::Ordering::Less if !pending.selected => return press(DOWN, 4, 10),
                std::cmp::Ordering::Greater if !pending.selected => return press(UP, 4, 10),
                std::cmp::Ordering::Equal
                    if crate::league_care::selected(
                        observation,
                        &pending.party[current],
                        menu.current_item,
                    ) =>
                {
                    if pending.selected {
                        return press(0, 4, 8);
                    }
                    pending.selected = true;
                    return press(A, 4, 16);
                }
                _ => {}
            }
        }
        state.switch_blocked = true;
        return press(B, 4, 12);
    }
    // Level-up move replacement prompt: accept only when enabled, readable,
    // strictly stronger, and without overwriting any protected move.
    if text_contains(observation, "make room")
        && let Some(menu) = cursor
    {
        let accept = plan
            .learn_better_moves
            .then_some(())
            .and(game)
            .and_then(|game| {
                let new_move = state.pending_new_move_id.or_else(|| {
                    observation
                        .screen_text
                        .as_deref()
                        .and_then(|rows| parse_offered_move(game, rows))
                })?;
                let learner = observation.battle.as_ref().map(|b| &b.player)?;
                state.pending_new_move_id = Some(new_move);
                choose_forgotten_slot(game, learner, new_move, protected_moves)
            })
            .is_some();
        return if accept {
            if menu.cursor_line.contains("▶YES") {
                press(A, 4, 16)
            } else {
                press(UP, 4, 8)
            }
        } else {
            state.pending_new_move_id = None;
            press(B, 4, 16)
        };
    }
    if text_contains(observation, "Which move")
        && let Some(menu) = cursor
    {
        let slot = plan
            .learn_better_moves
            .then_some(())
            .and(game)
            .and_then(|game| {
                let new_move = state.pending_new_move_id?;
                let learner = observation.battle.as_ref().map(|b| &b.player)?;
                choose_forgotten_slot(game, learner, new_move, protected_moves)
            });
        return match slot {
            Some(target) => {
                let current = usize::from(menu.current_item).saturating_sub(1);
                match current.cmp(&target) {
                    std::cmp::Ordering::Less => press(DOWN, 4, 8),
                    std::cmp::Ordering::Greater => press(UP, 4, 8),
                    std::cmp::Ordering::Equal => {
                        state.pending_new_move_id = None;
                        press(A, 4, 16)
                    }
                }
            }
            None => {
                state.pending_new_move_id = None;
                press(B, 4, 16)
            }
        };
    }
    // "Will PLAYER change POKeMON?" after a trainer's Pokemon faints, when
    // the party has another that can battle. The lead stays in.
    if text_contains(observation, "change")
        && text_contains(observation, "Will")
        && cursor.is_some_and(|menu| menu.cursor_line.contains("▶YES"))
    {
        return press(B, 4, 16);
    }
    if cursor.is_some_and(|menu| cursor_entry(&menu.cursor_line) == Some("SWITCH")) {
        return press(B, 4, 12);
    }
    // Crystal's party list: forced faint replacement or item target
    // ("Which PKMN?" on faint/switch, "Use on which PKMN?" on battle item use).
    if text_contains_ci(observation, "which pkmn?")
        && let Some(menu) = cursor
    {
        if let Some(pending) = state.pending_item.as_mut() {
            let current = usize::from(menu.current_item).saturating_sub(1);
            return match current.cmp(&state.active_party_slot) {
                std::cmp::Ordering::Less => press(DOWN, 4, 10),
                std::cmp::Ordering::Greater => press(UP, 4, 10),
                std::cmp::Ordering::Equal => {
                    pending.selected = true;
                    press(A, 4, 16)
                }
            };
        }
        if plan.switch_on_wall && observation.battle.as_ref().is_none_or(|b| b.player.hp != 0) {
            return press(B, 4, 12);
        }
        return if row_hp(&menu.cursor_line).is_some_and(|hp| hp > 0) {
            press(A, 4, 16)
        } else {
            press(DOWN, 4, 12)
        };
    }
    let main_cursor = main_battle_menu_cursor(observation);
    // Battle Pack navigation for an active `pending_item`.
    if let Some(mut pending) = state.pending_item
        && let Some(menu) = cursor
        && main_cursor.is_none()
        && !text_contains(observation, "TYPE/")
    {
        let marked = cursor_entry(&menu.cursor_line).unwrap_or(menu.cursor_line.trim());
        // Crystal opens a `▶USE` / `CANCEL` submenu after selecting an item.
        if marked.starts_with("USE") {
            pending.selected = true;
            state.pending_item = Some(pending);
            return press(A, 4, 16);
        }
        if pack_row_matches(&menu.cursor_line, pending.name) {
            state.pending_item = Some(pending);
            return press(A, 4, 16);
        }
        if marked.contains("CANCEL") || pending.rows_seen >= MAX_PACK_ROWS {
            if pending.pocket_switches >= MAX_PACK_POCKET_SWITCHES {
                if !state.failed_items.contains(&pending.item) {
                    state.failed_items.push(pending.item);
                }
                state.pending_item = None;
                return press(B, 4, 16);
            }
            pending.pocket_switches = pending.pocket_switches.saturating_add(1);
            pending.rows_seen = 0;
            state.pending_item = Some(pending);
            return press(LEFT, 4, 12);
        }
        pending.rows_seen = pending.rows_seen.saturating_add(1);
        state.pending_item = Some(pending);
        return press(
            if medicine_above(observation, marked, pending.item) {
                UP
            } else {
                DOWN
            },
            4,
            10,
        );
    }
    // Top-level 2x2 battle menu: choose cure/heal/switch, or navigate back to FIGHT.
    if let Some(which) = main_cursor {
        state.pending_switch = None;
        let action = choose_battle_action(observation, plan, state);
        if let Some(BattleAction::UseItem { item, name }) = action
            && let Some(count_before) = observation
                .pockets
                .as_ref()
                .and_then(|p| p.item_count(item))
            && count_before > 0
        {
            state.pending_item = Some(PendingItem {
                item,
                name,
                count_before,
                is_cure: choose_cure_item(observation, plan, state)
                    .is_some_and(|(id, ..)| id == item),
                pocket_switches: 0,
                rows_seen: 0,
                selected: false,
                left_main_menu: false,
            });
            return match which {
                MainMenuCursor::Pack => press(A, 4, 16),
                MainMenuCursor::Fight => press(DOWN, 4, 10),
                MainMenuCursor::Pkmn | MainMenuCursor::Run => press(LEFT, 4, 10),
            };
        }
        if let Some(BattleAction::SwitchTo(party_slot)) = action
            && let (Some(party), Some(battle)) = (&observation.party, &observation.battle)
        {
            if which == MainMenuCursor::Pkmn {
                state.pending_switch = Some(PendingSwitch {
                    party_slot,
                    game_id: observation.game_id.clone(),
                    party: party.clone(),
                    battle: battle.clone(),
                    selected: false,
                    attempted: false,
                    left_main_menu: false,
                });
            }
            return match which {
                MainMenuCursor::Pkmn => press(A, 4, 16),
                MainMenuCursor::Fight => press(RIGHT, 4, 10),
                MainMenuCursor::Pack | MainMenuCursor::Run => press(UP, 4, 10),
            };
        }
        return match which {
            MainMenuCursor::Fight => press(A, 4, 16),
            MainMenuCursor::Pack => press(UP, 4, 10),
            MainMenuCursor::Pkmn | MainMenuCursor::Run => press(LEFT, 4, 10),
        };
    }
    // Match the highlighted move before treating a Disable message as a
    // menu. Keep the exclusion when TYPE/ reappears on an adjacent row.
    let disabled = game == Some(crate::game::Game::Crystal)
        && text_contains(observation, "Disabled!")
        && cursor.is_some();
    if disabled && let Some(menu) = cursor {
        let slot = usize::from(menu.current_item).wrapping_sub(1);
        let id = observation
            .battle
            .as_ref()
            .and_then(|b| b.player.moves.ids.get(slot));
        let marked = cursor_entry(&menu.cursor_line)
            .and_then(|name| crate::game::find_move_id(crate::game::Game::Crystal, name));
        if marked.is_none() || id.copied() != marked {
            return press(0, 4, 8);
        }
        state.disabled_slot = Some(slot);
    }
    if (disabled || text_contains(observation, "TYPE/"))
        && let (Some(menu), Some(best)) = (cursor, choose_move(observation, plan, state))
    {
        // The move list cursor is 1-based in wCurrentMenuItem.
        let current = usize::from(menu.current_item).saturating_sub(1);
        return match current.cmp(&best) {
            std::cmp::Ordering::Less => press(DOWN, 4, 8),
            std::cmp::Ordering::Greater => press(UP, 4, 8),
            std::cmp::Ordering::Equal => {
                if let (Some(battle), Some(game)) = (observation.battle.as_ref(), game)
                    && crate::game::is_accuracy_drop_move(game, battle.player.moves.ids[best])
                {
                    state.pending_drop = true;
                }
                press(A, 4, 16)
            }
        };
    }
    if disabled {
        return press(B, 4, 12);
    }
    press(A, 4, 12)
}

#[cfg(test)]
fn battle_input(observation: &Observation) -> Vec<Segment> {
    let mut state = BattleState::default();
    let protected =
        crate::game::Game::from_id(&observation.game_id).map_or(&[][..], default_protected_moves);
    battle_input_with_plan_and_protected(observation, &BattlePlan::DEFAULT, &mut state, protected)
}

/// Fight the current battle with the local scripted policy: FIGHT, then the
/// move chosen by `BattlePlan::DEFAULT`, declining to replace moves on
/// level-up and advancing all other text. Returns once the battle has ended
/// and the state settles.
pub fn fight(driver: &mut impl Driver, budget: u64) -> Result<(Observation, BattleOutcome)> {
    fight_with(driver, budget, Returns::NEVER)
}

/// `fight`, with the stops in `returns`. A stop presses nothing more: the
/// faint text or the move offer is left on screen for the player.
pub fn fight_with(
    driver: &mut impl Driver,
    budget: u64,
    returns: Returns,
) -> Result<(Observation, BattleOutcome)> {
    fight_with_plan(driver, budget, returns, BattlePlan::DEFAULT)
}

/// `fight_with`, using an explicit `BattlePlan`.
pub fn fight_with_plan(
    driver: &mut impl Driver,
    budget: u64,
    returns: Returns,
    plan: BattlePlan,
) -> Result<(Observation, BattleOutcome)> {
    fight_with_plan_and_protected(driver, budget, returns, plan, None)
}

/// `fight_with_plan`, optionally overriding the protected move list that
/// level-up move learning may never overwrite (defaults to HM moves in Crystal).
pub fn fight_with_plan_and_protected(
    driver: &mut impl Driver,
    budget: u64,
    returns: Returns,
    plan: BattlePlan,
    protected_override: Option<&[u8]>,
) -> Result<(Observation, BattleOutcome)> {
    let limit = driver.frames() + budget;
    let mut observation = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    let mut last = None;
    let mut left_battle = 0;
    let mut state = BattleState::default();
    loop {
        state.observe(&observation);
        if let Some(battle) = &observation.battle {
            last = Some((battle.player.hp, battle.opponent.hp));
            if returns.on_faint && observation.scene == Scene::Battle && battle.player.hp == 0 {
                return Ok((observation, BattleOutcome::LeadFainted));
            }
        }
        // "X is trying to learn Y!" comes before the question, in both games.
        if returns.on_new_move && text_contains(&observation, "trying to") {
            return Ok((observation, BattleOutcome::NewMove));
        }
        if observation.scene == Scene::Battle || observation.scene == Scene::Unknown {
            left_battle = 0;
        } else {
            left_battle += 1;
            // The battle byte clears before its closing text finishes.
            if left_battle >= 3 {
                let outcome = match last {
                    Some((_, 0)) => BattleOutcome::Won,
                    Some((0, _)) => BattleOutcome::Lost,
                    _ => BattleOutcome::Ended,
                };
                return Ok((settle(driver, budget)?, outcome));
            }
        }
        if driver.frames() >= limit {
            return Err(format!("Battle did not end within {budget} frames").into());
        }
        let input = if observation.scene == Scene::Battle {
            let protected = protected_override.unwrap_or_else(|| {
                crate::game::Game::from_id(&observation.game_id)
                    .map_or(&[][..], default_protected_moves)
            });
            battle_input_with_plan_and_protected(&observation, &plan, &mut state, protected)
        } else if state.pending_switch.is_some() {
            press(0, 4, 8)
        } else {
            press(A, 4, 12)
        };
        observation = driver.run(&input)?;
    }
}

/// Shortest walkable path in the observed map view from the player to the
/// step nearest `target` (view coordinates, possibly outside the view).
/// Returns the first direction to press, or None when no reachable step is
/// closer to the target than the player's own.
pub fn plan_step(view: &[String], target: (i32, i32)) -> Option<u8> {
    use std::collections::VecDeque;
    let rows: Vec<&[u8]> = view.iter().map(|row| row.as_bytes()).collect();
    let height = rows.len() as i32;
    let width = rows.first().map_or(0, |row| row.len()) as i32;
    let open = |x: i32, y: i32| {
        (0..width).contains(&x)
            && (0..height).contains(&y)
            && matches!(rows[y as usize][x as usize], b'.' | b',' | b'@')
    };
    let start = (4, 4);
    let distance = |(x, y): (i32, i32)| (x - target.0).abs() + (y - target.1).abs();
    // Breadth-first search records the first move that reaches each step.
    let mut first = vec![vec![None::<u8>; width as usize]; height as usize];
    let mut seen = vec![vec![false; width as usize]; height as usize];
    seen[4][4] = true;
    let mut queue = VecDeque::from([start]);
    let mut best = (distance(start), 0, start);
    let mut depth = vec![vec![0u32; width as usize]; height as usize];
    while let Some((x, y)) = queue.pop_front() {
        let here = (distance((x, y)), depth[y as usize][x as usize], (x, y));
        if (here.0, here.1) < (best.0, best.1) {
            best = here;
        }
        for (dx, dy, key) in [(0, -1, UP), (0, 1, DOWN), (-1, 0, LEFT), (1, 0, RIGHT)] {
            let (nx, ny) = (x + dx, y + dy);
            if open(nx, ny) && !seen[ny as usize][nx as usize] {
                seen[ny as usize][nx as usize] = true;
                depth[ny as usize][nx as usize] = depth[y as usize][x as usize] + 1;
                first[ny as usize][nx as usize] = first[y as usize][x as usize].or(Some(key));
                queue.push_back((nx, ny));
            }
        }
    }
    let (_, _, (bx, by)) = best;
    first[by as usize][bx as usize]
}

/// Walk to (x, y) on `map` using the observed map view: plan a path each
/// step (sprites move), and press toward the target directly when no
/// visible step is closer, which covers doors and map edges. Dismisses text,
/// waits out scripts, and returns on arrival, a map change, or a battle.
pub fn navigate_to(
    driver: &mut impl Driver,
    map: u8,
    x: u8,
    y: u8,
    budget: u64,
) -> Result<Observation> {
    let limit = driver.frames() + budget;
    let mut observation = settle(driver, budget)?;
    let mut stalls = 0;
    // Tiles the game refused although the view showed them walkable
    // (furniture, invisible walls): remembered for this navigation.
    let mut refused: Vec<(u8, i32, i32)> = Vec::new();
    let mut last_stall: Option<(u8, u8, u8, u8)> = None;
    loop {
        if driver.frames() >= limit {
            return Err(format!(
                "Navigation to ({x}, {y}) stalled at {:?}",
                position(&observation)
            )
            .into());
        }
        // A map change ends navigation whatever the scene: entering a building
        // can start a script at once.
        if position(&observation).is_some_and(|(current_map, _, _)| current_map != map) {
            return Ok(observation);
        }
        match observation.scene {
            Scene::Overworld => {}
            Scene::Battle => return Ok(observation),
            Scene::TextOrMenu => {
                observation = driver.run(&press(A, 4, 12))?;
                continue;
            }
            _ => {
                observation = driver.run(&[Segment { keys: 0, frames: 8 }])?;
                continue;
            }
        }
        let (Some((current_map, px, py)), Some(view)) =
            (position(&observation), observation.map_view.as_ref())
        else {
            observation = driver.run(&[Segment { keys: 0, frames: 8 }])?;
            continue;
        };
        if current_map != map || (px, py) == (x, y) {
            return Ok(observation);
        }
        let target = (
            4 + i32::from(x) - i32::from(px),
            4 + i32::from(y) - i32::from(py),
        );
        let mut view = view.clone();
        for &(refused_map, rx, ry) in &refused {
            let (vx, vy) = (4 + rx - i32::from(px), 4 + ry - i32::from(py));
            if refused_map == current_map && (0..10).contains(&vx) && (0..9).contains(&vy) {
                view[vy as usize].replace_range(vx as usize..vx as usize + 1, "#");
            }
        }
        let direction = plan_step(&view, target).unwrap_or({
            // Nothing visible is closer: push toward the target (a door,
            // warp, or the edge of the view) along its longer axis.
            let (dx, dy) = (target.0 - 4, target.1 - 4);
            if dx.abs() >= dy.abs() {
                if dx > 0 { RIGHT } else { LEFT }
            } else if dy > 0 {
                DOWN
            } else {
                UP
            }
        });
        let next = driver.run(&press(direction, 16, 2))?;
        if position(&next) == Some((current_map, px, py)) && next.scene == Scene::Overworld {
            stalls += 1;
            let (dx, dy) = match direction {
                UP => (0, -1),
                DOWN => (0, 1),
                LEFT => (-1, 0),
                _ => (1, 0),
            };
            let tile = (current_map, i32::from(px) + dx, i32::from(py) + dy);
            // The first press in a new direction can only turn the player
            // (Crystal); refuse the tile only after a repeated attempt fails.
            let attempt = (current_map, px, py, direction);
            if last_stall == Some(attempt) && !refused.contains(&tile) {
                refused.push(tile);
            }
            last_stall = Some(attempt);
            if stalls > 8 {
                return Err(format!(
                    "Navigation to ({x}, {y}) on map {map} is blocked at ({px}, {py}) on map {current_map}"
                )
                .into());
            }
        } else {
            stalls = 0;
        }
        observation = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(rows: &[&str]) -> Vec<String> {
        rows.iter().map(|row| (*row).to_owned()).collect()
    }

    #[test]
    fn plans_around_walls_and_toward_off_view_targets() {
        let grid = view(&[
            "##########",
            "#........#",
            "#.######.#",
            "#.#....#.#",
            "#.#.@#.#.#",
            "#.#..#.#.#",
            "#.####.#.#",
            "#........#",
            "##########",
        ]);
        // The target right of the wall is reached around it, through row 3.
        assert_eq!(plan_step(&grid, (6, 4)), Some(UP));
        // A step directly beside the player is taken directly.
        assert_eq!(plan_step(&grid, (3, 4)), Some(LEFT));
        // Nothing reachable is closer to a target beyond a solid wall.
        let boxed = view(&[
            "##########",
            "##########",
            "##########",
            "###...####",
            "###.@.####",
            "###...####",
            "##########",
            "##########",
            "##########",
        ]);
        assert_eq!(plan_step(&boxed, (4, 20)), Some(DOWN));
        assert_eq!(plan_step(&boxed, (4, 5)), Some(DOWN));
        let stuck = view(&[
            "##########",
            "##########",
            "##########",
            "##########",
            "####@#####",
            "##########",
            "##########",
            "##########",
            "##########",
        ]);
        assert_eq!(plan_step(&stuck, (4, 20)), None);
    }

    #[test]
    fn the_lead_stays_in_when_a_trainer_battle_offers_a_switch() {
        use crate::testkit::{battle, mon, overworld};

        let base = overworld(vec![mon(25, [0x12, 0x34], 20)], 0);
        let asked = battle(
            &base,
            mon(16, [0x12, 0x34], 10),
            &["▶YES", "NO", "Will A", "change POKéMON?"],
        );
        assert_eq!(battle_input(&asked)[0].keys, u16::from(B));
        // After a faint the list is read: a fainted row and an Egg row are
        // passed over, and a row with HP left is sent out.
        assert_eq!(row_hp("▶  QUILAVA     0/ 45"), Some(0));
        assert_eq!(row_hp("▶  PIDGEY     15/ 15"), Some(15));
        assert_eq!(row_hp("▶  QUILAVA    10/ 45"), Some(10));
        assert_eq!(row_hp("▶  EGG"), None);
        assert_eq!(row_hp("▶  A/7        0/ 45"), Some(0));
        let list = |row: &str| {
            let shown = battle(
                &base,
                mon(16, [0x12, 0x34], 10),
                &[row, "CANCEL", "Which PKMN?"],
            );
            battle_input(&shown)[0].keys
        };
        assert_eq!(list("▶  QUILAVA     0/ 45"), u16::from(DOWN));
        assert_eq!(list("▶  EGG"), u16::from(DOWN));
        assert_eq!(list("▶  PIDGEY     15/ 15"), u16::from(A));
        // The same cursor under any other text is not that question.
        let other = battle(
            &base,
            mon(16, [0x12, 0x34], 10),
            &["▶YES", "NO", "Give up?"],
        );
        assert_eq!(battle_input(&other)[0].keys, u16::from(A));
    }

    #[test]
    fn crystal_disable_excludes_a_move_until_the_next_command_menu() {
        use crate::{
            game::{Game, crystal_care::MOVE_HEADBUTT},
            testkit::{battle, mon, overworld},
        };
        let mut lead = mon(156, [0; 2], 20);
        lead.moves.ids = [33, 0, MOVE_HEADBUTT, 0];
        lead.moves.pp = [12, 0, 10, 0];
        let mut base = overworld(vec![lead], 0);
        base.game_id = Game::Crystal.id().into();
        let menu = |rows: &[&str], slot| {
            let mut obs = battle(&base, mon(39, [0; 2], 1), rows);
            obs.menu.as_mut().unwrap().current_item = slot;
            obs
        };
        let blocked = menu(&[" Disabled!  69/ 74", "\u{25b6}HEADBUTT"], 3);
        let normal = menu(&["TYPE/", "\u{25b6}TACKLE"], 1);
        let main = menu(&["\u{25b6}FIGHT  PKMN", " PACK   RUN"], 1);
        for plan in [BattlePlan::DEFAULT, BattlePlan::SEARCH] {
            let mut state = BattleState::default();
            state.observe(&blocked);
            let input = battle_input_with_plan_and_protected(&blocked, &plan, &mut state, &[]);
            assert_eq!(input[0].keys, u16::from(UP));
            state.observe(&normal);
            assert_eq!(choose_move(&normal, &plan, &state), Some(0));
            assert_eq!(
                battle_input_with_plan_and_protected(&normal, &plan, &mut state, &[])[0].keys,
                u16::from(A)
            );
            state.observe(&main);
            assert_eq!(state.disabled_slot, None);
            let mismatch = menu(&["Disabled!", "\u{25b6}HEADBUTT"], 1);
            assert_eq!(
                battle_input_with_plan_and_protected(&mismatch, &plan, &mut state, &[])[0].keys,
                0
            );
            assert_eq!(state.disabled_slot, None);
        }
    }

    #[test]
    fn move_choice_uses_stats_ko_accuracy_pp_and_bounded_smokescreen() {
        use crate::game::{Dvs, Game};
        use crate::observation::{Battle, BattleKind, Menu, Moves, Pokemon, Stats};
        use crate::testkit::{Script, overworld};

        const TACKLE: u8 = 33;
        const EMBER: u8 = 52;
        const FLAMETHROWER: u8 = 53;
        const FIRE_BLAST: u8 = 126;
        const SMOKESCREEN: u8 = 108;

        let crystal_mon =
            |species_index, level, hp, max_hp, ids: [u8; 4], pp: [u8; 4], stats| Pokemon {
                species_index,
                species: None,
                nickname: None,
                level,
                hp,
                max_hp,
                status: 0,
                dvs: Dvs::from_packed([0x88, 0x88]),
                moves: Moves { ids, pp },
                stats,
                experience: None,
                shiny: None,
                held_item: None,
                egg: false,
            };
        let make_obs = |kind, player: Pokemon, opponent: Pokemon, current_item: u8| {
            let mut obs = overworld(vec![player.clone()], 0);
            obs.game_id = Game::Crystal.id().into();
            obs.scene = Scene::Battle;
            obs.battle = Some(Battle {
                modifiers: None,
                kind,
                player,
                opponent,
            });
            obs.screen_text = Some(vec!["TYPE/".into()]);
            obs.menu = Some(Menu {
                cursor_line: "▶MOVE".into(),
                current_item,
                max_item: 4,
            });
            obs
        };
        let quilava_stats = Stats {
            attack: 36,
            defense: 34,
            speed: 44,
            special: 43,
            special_defense: Some(36),
        };
        let croconaw_stats = Stats {
            attack: 40,
            defense: 40,
            speed: 31,
            special: 32,
            special_defense: Some(33),
        };

        // Exact Quilava vs Croconaw case: legacy chooses Tackle (slot 0),
        // expected damage chooses Ember (slot 1), and Smokescreen plan
        // chooses Smokescreen (slot 2) on turns 1 and 2, then Ember.
        let quilava = crystal_mon(
            156,
            22,
            56,
            56,
            [TACKLE, EMBER, SMOKESCREEN, 0],
            [35, 25, 20, 0],
            quilava_stats,
        );
        let croconaw = crystal_mon(
            159,
            20,
            54,
            54,
            [TACKLE, 0, 0, 0],
            [35, 0, 0, 0],
            croconaw_stats,
        );
        let obs = make_obs(BattleKind::Trainer, quilava.clone(), croconaw.clone(), 1);
        assert_eq!(
            choose_move(&obs, &BattlePlan::LEGACY, &BattleState::default()),
            Some(0)
        );
        assert_eq!(
            choose_move(&obs, &BattlePlan::DAMAGE_ONLY, &BattleState::default()),
            Some(1)
        );
        assert_eq!(best_move(&obs), Some(1));
        assert_eq!(
            choose_move(&obs, &BattlePlan::SMOKESCREEN, &BattleState::default()),
            Some(2)
        );

        // Wild battles never use Smokescreen.
        let wild = make_obs(BattleKind::Wild, quilava.clone(), croconaw.clone(), 1);
        assert_eq!(
            choose_move(&wild, &BattlePlan::SMOKESCREEN, &BattleState::default()),
            Some(1)
        );

        // Low player HP or weakened opponent skips Smokescreen.
        let hurt_player = crystal_mon(
            156,
            22,
            28,
            56,
            [TACKLE, EMBER, SMOKESCREEN, 0],
            [35, 25, 20, 0],
            quilava_stats,
        );
        let hurt_obs = make_obs(BattleKind::Trainer, hurt_player, croconaw.clone(), 1);
        assert_eq!(
            choose_move(&hurt_obs, &BattlePlan::SMOKESCREEN, &BattleState::default()),
            Some(1)
        );
        let low_enemy = crystal_mon(
            159,
            20,
            26,
            54,
            [TACKLE, 0, 0, 0],
            [35, 0, 0, 0],
            croconaw_stats,
        );
        let low_enemy_obs = make_obs(BattleKind::Trainer, quilava.clone(), low_enemy, 1);
        assert_eq!(
            choose_move(
                &low_enemy_obs,
                &BattlePlan::SMOKESCREEN,
                &BattleState::default()
            ),
            Some(1)
        );

        // KO preference: guaranteed KO (Ember, 100% acc, 25 max PP) beats
        // stronger low-PP moves (Flamethrower 15 PP, Fire Blast 5 PP) and
        // lower-accuracy Tackle (95% acc), even when Ember has fewer PP left.
        let strong = crystal_mon(
            156,
            30,
            80,
            80,
            [FIRE_BLAST, FLAMETHROWER, EMBER, TACKLE],
            [5, 15, 10, 35],
            Stats {
                attack: 50,
                defense: 48,
                speed: 60,
                special: 65,
                special_defense: Some(50),
            },
        );
        let weak_foe = crystal_mon(
            19,
            5,
            10,
            10,
            [TACKLE, 0, 0, 0],
            [35, 0, 0, 0],
            Stats {
                attack: 12,
                defense: 10,
                speed: 12,
                special: 9,
                special_defense: Some(10),
            },
        );
        let ko_obs = make_obs(BattleKind::Trainer, strong, weak_foe, 1);
        assert_eq!(best_move(&ko_obs), Some(2));

        // When max PP ties, higher remaining PP wins.
        let tied = crystal_mon(
            156,
            30,
            80,
            80,
            [1, 10, 0, 0], // Pound and Scratch (both Normal, 40 power, 100 acc, 35 PP)
            [5, 30, 0, 0],
            Stats {
                attack: 50,
                defense: 48,
                speed: 60,
                special: 65,
                special_defense: Some(50),
            },
        );
        let tied_foe = crystal_mon(
            19,
            5,
            10,
            10,
            [TACKLE, 0, 0, 0],
            [35, 0, 0, 0],
            Stats {
                attack: 12,
                defense: 10,
                speed: 12,
                special: 9,
                special_defense: Some(10),
            },
        );
        assert_eq!(
            best_move(&make_obs(BattleKind::Wild, tied, tied_foe, 1)),
            Some(1)
        );

        // Full state transition test: exactly 2 Smokescreens against Croconaw,
        // then Ember; resets to 0 on a new tough opponent.
        let mut state = BattleState::default();
        let menu = make_obs(BattleKind::Trainer, quilava.clone(), croconaw.clone(), 3);
        let mut text = menu.clone();
        text.screen_text = Some(vec!["QUILAVA used SMOKESCREEN!".into()]);
        text.menu = None;
        for expected in [1u8, 2] {
            state.observe(&menu);
            assert_eq!(
                choose_move(&menu, &BattlePlan::SMOKESCREEN, &state),
                Some(2)
            );
            assert_eq!(
                battle_input_with_plan_and_protected(
                    &menu,
                    &BattlePlan::SMOKESCREEN,
                    &mut state,
                    &[]
                )[0]
                .keys,
                u16::from(A)
            );
            state.observe(&text);
            assert_eq!(state.drops_used(), expected);
        }
        state.observe(&menu);
        assert_eq!(
            choose_move(&menu, &BattlePlan::SMOKESCREEN, &state),
            Some(1)
        );
        // Switching to a different tough opponent (different DVs) resets the counter.
        let mut other_foe = croconaw.clone();
        other_foe.dvs = Dvs::from_packed([0x99, 0x99]);
        let next_menu = make_obs(BattleKind::Trainer, quilava, other_foe, 3);
        state.observe(&next_menu);
        assert_eq!(state.drops_used(), 0);
        assert_eq!(
            choose_move(&next_menu, &BattlePlan::SMOKESCREEN, &state),
            Some(2)
        );

        // `BattlePlan` round-trips through JSON and rejects unknown fields.
        let json = serde_json::to_string(&BattlePlan::SMOKESCREEN).unwrap();
        let parsed: BattlePlan = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, BattlePlan::SMOKESCREEN);
        assert!(
            serde_json::from_str::<BattlePlan>(
                r#"{"move_policy":"expected_damage","max_accuracy_drops":2,"setup_min_turns":4,"bogus":1}"#
            )
            .is_err()
        );

        // `fight_with_plan` runs end-to-end and never loops on Smokescreen.
        let mut ended = overworld(vec![], 0);
        ended.game_id = Game::Crystal.id().into();
        let mut script = Script::new(
            vec![
                menu.clone(),
                text.clone(),
                menu.clone(),
                text.clone(),
                menu.clone(),
            ],
            ended,
        );
        let (_, outcome) =
            fight_with_plan(&mut script, 5000, Returns::NEVER, BattlePlan::SMOKESCREEN).unwrap();
        assert_eq!(outcome, BattleOutcome::Ended);
        // Third menu frame chooses Ember (slot 1), so cursor moves UP from slot 3 (index 2).
        assert_eq!(script.presses[4], UP);
    }

    #[test]
    fn pack_reopens_on_full_heal_below_hyper_potion() {
        use crate::game::crystal_care::{ITEM_FULL_HEAL, ITEM_HYPER_POTION};
        use crate::observation::{ItemCount, Menu};
        let mut obs = crate::testkit::overworld(vec![], 0);
        obs.game_id = crate::game::Game::Crystal.id().into();
        obs.scene = Scene::Battle;
        obs.menu = Some(Menu {
            cursor_line: "\u{25b6}FULL HEAL".into(),
            current_item: 3,
            max_item: 4,
        });
        obs.pockets = Some(crate::story::Pockets {
            items: Some(vec![
                ItemCount {
                    item: ITEM_HYPER_POTION,
                    count: 5,
                },
                ItemCount {
                    item: ITEM_FULL_HEAL,
                    count: 4,
                },
            ]),
            ..Default::default()
        });
        let mut state = BattleState {
            pending_item: Some(PendingItem {
                item: ITEM_HYPER_POTION,
                name: "HYPER POTION",
                count_before: 5,
                is_cure: false,
                pocket_switches: 0,
                rows_seen: 0,
                selected: false,
                left_main_menu: true,
            }),
            ..Default::default()
        };
        let next = |o: &Observation, s: &mut BattleState| {
            battle_input_with_plan_and_protected(o, &BattlePlan::TACTICAL, s, &[])[0].keys
        };
        assert_eq!(next(&obs, &mut state), u16::from(UP));
        assert!(!state.pending_item.unwrap().selected);
        assert!(!medicine_above(&obs, "FULL HEALER", ITEM_HYPER_POTION));
        obs.menu.as_mut().unwrap().cursor_line = "\u{25b6}HYPER POTION".into();
        assert_eq!(next(&obs, &mut state), u16::from(A));
        obs.pockets = None;
        assert!(!medicine_above(&obs, "FULL HEAL", ITEM_HYPER_POTION));
    }

    #[test]
    fn crystal_magikarp_switches_from_tackle_to_flail_after_damage() {
        use crate::testkit::{battle, mon, overworld};
        let mut lead = mon(129, [0; 2], 60);
        lead.max_hp = 60;
        lead.level = 30;
        lead.moves.ids = [150, 33, 175, 0];
        lead.moves.pp = [40, 35, 15, 0];
        let mut obs = battle(&overworld(vec![lead], 0), mon(129, [0; 2], 20), &[]);
        obs.game_id = crate::game::Game::Crystal.id().into();
        assert_eq!(best_move(&obs), Some(1));
        obs.battle.as_mut().unwrap().player.hp = 5;
        assert_eq!(best_move(&obs), Some(2));
        obs.battle.as_mut().unwrap().player.moves.pp[2] = 0;
        assert_eq!(best_move(&obs), Some(1));
    }

    #[test]
    fn a_possible_miss_or_disabled_move_does_not_veto_recovery() {
        use crate::{
            game::{Game, crystal_care::ITEM_POTION},
            observation::{BattleKind, BattleModifiers, ItemCount},
            story::Pockets,
            testkit::{battle, mon, overworld},
        };
        let mut lead = mon(156, [0; 2], 4);
        lead.stats.speed = 50;
        lead.moves.ids = [52, 33, 0, 0]; // Ember and Tackle
        lead.moves.pp = [20, 20, 0, 0];
        let mut obs = battle(&overworld(vec![lead], 0), mon(19, [0; 2], 1), &[]);
        obs.game_id = Game::Crystal.id().into();
        obs.battle.as_mut().unwrap().kind = BattleKind::Trainer;
        obs.pockets = Some(Pockets {
            items: Some(vec![ItemCount {
                item: ITEM_POTION,
                count: 1,
            }]),
            ..Default::default()
        });
        let choose = |obs: &Observation, state: &BattleState| {
            choose_battle_action(obs, &BattlePlan::WITH_HEALS, state)
        };
        let state = BattleState::default();
        let heal = Some(BattleAction::UseItem {
            item: ITEM_POTION,
            name: "POTION",
        });
        assert_eq!(choose(&obs, &state), Some(BattleAction::UseMove(0)));
        assert_eq!(
            choose(
                &obs,
                &BattleState {
                    disabled_slot: Some(0),
                    ..BattleState::default()
                }
            ),
            heal
        );
        let mut search = obs.clone();
        search.story_facts = Some(crate::story::StoryFacts {
            johto_badges: Some(0),
            kanto_badges: Some(0),
            ..Default::default()
        });
        search.battle.as_mut().unwrap().modifiers = Some([BattleModifiers::default(); 2]);
        let pair = search.battle.as_mut().unwrap();
        pair.player.stats.special_defense = Some(6);
        pair.opponent.stats.special_defense = Some(6);
        assert_eq!(
            crate::battle_search::choose(&search, 0, &[]),
            Some(BattleAction::UseMove(0))
        );
        assert_eq!(
            choose_battle_action(
                &search,
                &BattlePlan::SEARCH,
                &BattleState {
                    disabled_slot: Some(0),
                    ..BattleState::default()
                }
            ),
            heal
        );
        obs.battle.as_mut().unwrap().modifiers = Some([
            BattleModifiers {
                accuracy: -1,
                ..Default::default()
            },
            BattleModifiers::default(),
        ]);
        assert_eq!(choose(&obs, &state), heal);
        obs.battle.as_mut().unwrap().modifiers = None;
        obs.battle.as_mut().unwrap().player.status = 0x40;
        assert_eq!(choose(&obs, &state), heal);
        let user = &mut obs.battle.as_mut().unwrap().player;
        user.status = 0;
        user.moves.pp[0] = 0;
        assert_eq!(choose(&obs, &state), heal);
    }

    #[test]
    fn lethal_hit_takes_priority_over_status_and_combined_care_saves_a_turn() {
        use crate::{
            game::{
                Game,
                crystal_care::{ITEM_FULL_HEAL, ITEM_FULL_RESTORE, ITEM_HYPER_POTION},
            },
            observation::{BattleKind, ItemCount},
            story::Pockets,
            testkit::{battle, mon, overworld},
        };
        let mut lead = mon(154, [8; 2], 86);
        lead.max_hp = 200;
        lead.status = 16;
        lead.stats.speed = 80;
        let mut foe = mon(229, [9; 2], 141);
        foe.max_hp = 141;
        let mut obs = battle(&overworld(vec![lead], 0), foe, &[]);
        obs.battle.as_mut().unwrap().kind = BattleKind::Trainer;
        obs.game_id = Game::Crystal.id().into();
        obs.pockets = Some(Pockets {
            items: Some(
                [ITEM_FULL_HEAL, ITEM_HYPER_POTION, ITEM_FULL_RESTORE]
                    .map(|item| ItemCount { item, count: 1 })
                    .to_vec(),
            ),
            key_items: None,
            balls: None,
            tm_hms: None,
        });
        let state = BattleState {
            max_observed_hit_on_us: 89,
            ..Default::default()
        };
        let item = |o: &Observation| match choose_battle_action(o, &BattlePlan::TACTICAL, &state) {
            Some(BattleAction::UseItem { item, .. }) => Some(item),
            _ => None,
        };
        assert_eq!(item(&obs), Some(ITEM_FULL_RESTORE));
        obs.pockets.as_mut().unwrap().items.as_mut().unwrap().pop();
        assert_eq!(item(&obs), Some(ITEM_HYPER_POTION));
        obs.unknown
            .insert("pockets.items".into(), "transition".into());
        assert_eq!(item(&obs), None);
        obs.unknown.clear();
        obs.pockets
            .as_mut()
            .unwrap()
            .items
            .as_mut()
            .unwrap()
            .push(ItemCount {
                item: ITEM_HYPER_POTION,
                count: 1,
            });
        assert_eq!(item(&obs), None);
    }

    #[test]
    fn conserve_only_when_two_hits_still_suffice_and_both_slots_are_available() {
        use crate::{
            game::{Game, estimate_move},
            observation::{BattleKind, Moves},
            testkit::{battle, mon, overworld},
        };
        let mut lead = mon(154, [8; 2], 180);
        lead.level = 58;
        lead.stats.attack = 100;
        lead.moves = Moves {
            ids: [29, 15, 0, 0],
            pp: [5, 28, 0, 0],
        };
        let mut foe = mon(197, [9; 2], 100);
        foe.stats.defense = 90;
        let cut = estimate_move(Game::Crystal, 15, &lead, &foe).unwrap();
        let headbutt = estimate_move(Game::Crystal, 29, &lead, &foe).unwrap();
        foe.hp = (cut.min_damage * 2) as u16;
        foe.max_hp = foe.hp + 1;
        assert!(headbutt.average_damage < u32::from(foe.hp));
        let mut b = battle(&overworld(vec![lead], 0), foe, &[]).battle.unwrap();
        b.kind = BattleKind::Trainer;
        assert_eq!(reserve_attack(&b, &[0, 1], 0), Some(1));
        assert_eq!(reserve_attack(&b, &[0], 0), None);
        b.opponent.hp += 1;
        assert_eq!(reserve_attack(&b, &[0, 1], 0), None);
        b.opponent.hp = (headbutt.min_damage + cut.min_damage) as u16;
        b.opponent.max_hp = b.opponent.hp + 1;
        assert_eq!(mixed_opener(&b, &[0, 1], 0), Some(1));
        assert_eq!(mixed_opener(&b, &[0], 0), None);
        b.opponent.hp += 1;
        assert_eq!(mixed_opener(&b, &[0, 1], 0), None);
        b.opponent.hp = headbutt.average_damage as u16;
        assert_eq!(mixed_opener(&b, &[0, 1], 0), None);
        b.opponent.hp = 1;
        assert_eq!(reserve_attack(&b, &[0, 1], 0), None);
    }

    #[test]
    fn mixed_league_rechecks_the_opponent_and_preserves_default_scope() {
        use crate::{
            game::{Game, estimate_move},
            observation::{BattleKind, Moves},
            testkit::{battle, mon, overworld},
        };
        let mut lead = mon(154, [8; 2], 180);
        lead.level = 58;
        lead.stats.attack = 100;
        lead.moves = Moves {
            ids: [29, 15, 0, 0],
            pp: [15, 30, 0, 0],
        };
        let mut foe = mon(197, [9; 2], 100);
        foe.stats.defense = 90;
        let damage = |id| {
            estimate_move(Game::Crystal, id, &lead, &foe)
                .unwrap()
                .min_damage
        };
        let hit = damage(29);
        foe.hp = (hit + damage(15)) as u16;
        foe.max_hp = foe.hp;
        let mut o = battle(&overworld(vec![lead], 0), foe, &[]);
        o.game_id = Game::Crystal.id().into();
        o.battle.as_mut().unwrap().kind = BattleKind::Trainer;
        let loc = o.location.as_mut().unwrap();
        loc.map_group = Some(16);
        loc.map_id = 3;
        let plan = BattlePlan {
            move_policy: MovePolicy::MixedLeague,
            ..BattlePlan::TACTICAL
        };
        let state = BattleState::default();
        let pick = |o: &Observation| choose_move(o, &plan, &state);
        assert_eq!(choose_move(&o, &BattlePlan::TACTICAL, &state), Some(0));
        assert_eq!(pick(&o), Some(1));
        let disabled = BattleState {
            disabled_slot: Some(1),
            ..BattleState::default()
        };
        assert_eq!(choose_move(&o, &plan, &disabled), Some(0));
        for room in [2, 6, 7] {
            o.location.as_mut().unwrap().map_id = room;
            assert_eq!(pick(&o), Some(0));
        }
        o.location.as_mut().unwrap().map_id = 5;
        o.unknown
            .insert("battle.opponent.hp".into(), "unread".into());
        assert_eq!(pick(&o), Some(0));
        o.unknown.clear();
        o.unknown.insert("party[0].moves".into(), "unread".into());
        assert_eq!(pick(&o), Some(0));
        o.unknown.clear();
        let active = &mut o.battle.as_mut().unwrap().player;
        active.hp = active.max_hp / 2;
        assert_eq!(pick(&o), Some(0));
        let active = &mut o.battle.as_mut().unwrap().player;
        active.hp = active.max_hp;
        assert_eq!(pick(&o), Some(1));
        o.battle.as_mut().unwrap().opponent.hp = hit as u16;
        assert_eq!(pick(&o), Some(0));
    }

    fn coverage_match() -> Observation {
        use crate::{
            game::Game,
            observation::{BattleKind, Moves},
            testkit::{battle, mon, overworld},
        };
        let mut lead = mon(154, [8; 2], 180);
        lead.max_hp = lead.hp;
        lead.level = 58;
        lead.stats.attack = 100;
        lead.moves = Moves {
            ids: [29, 15, 0, 0],
            pp: [15, 30, 0, 0],
        };
        let mut foe = mon(197, [9; 2], 80);
        foe.max_hp = 100;
        foe.stats.defense = 90;
        let mut o = battle(&overworld(vec![lead], 0), foe, &[]);
        o.game_id = Game::Crystal.id().into();
        o.battle.as_mut().unwrap().kind = BattleKind::Trainer;
        let loc = o.location.as_mut().unwrap();
        loc.map_group = Some(16);
        loc.map_id = 3;
        o
    }

    const COVERAGE: BattlePlan = BattlePlan {
        move_policy: MovePolicy::CoverageLeague,
        ..BattlePlan::TACTICAL
    };

    #[test]
    fn coverage_preserves_turn_counts_and_recalculates_pp_and_ko() {
        let mut o = coverage_match();
        let state = BattleState::default();
        let pick = |o: &Observation| choose_move(o, &COVERAGE, &state);
        let mixed = BattlePlan {
            move_policy: MovePolicy::MixedLeague,
            ..COVERAGE
        };
        assert_eq!(choose_move(&o, &BattlePlan::TACTICAL, &state), Some(0));
        assert_eq!(choose_move(&o, &mixed, &state), Some(0));
        // Headbutt deals 34 minimum, 37 average. Cut deals 24 and 26.
        // At 80 HP Cut plus two Headbutts is enough even on minimum rolls.
        assert_eq!(pick(&o), Some(1));
        for (hp, slot) in [(92, 1), (93, 0), (74, 0), (39, 0), (34, 0)] {
            o.battle.as_mut().unwrap().opponent.hp = hp;
            assert_eq!(pick(&o), Some(slot), "opponent HP {hp}");
        }
        // Ten late opponents favor Headbutt. With 23 PP the current
        // three hits fit above the reserve. With one PP the line fails.
        o.battle.as_mut().unwrap().opponent.hp = 80;
        for (pp, slot) in [(23, 0), (22, 1), (1, 0)] {
            o.battle.as_mut().unwrap().player.moves.pp[0] = pp;
            assert_eq!(pick(&o), Some(slot), "Headbutt PP {pp}");
        }
        let b = o.battle.as_mut().unwrap();
        b.player.moves.pp = [15, 2, 0, 0];
        b.opponent.hp = 48;
        assert_eq!(pick(&o), Some(1));
    }

    #[test]
    fn coverage_requires_current_healthy_early_trainer_state() {
        let mut o = coverage_match();
        let pick = |o: &Observation| choose_move(o, &COVERAGE, &BattleState::default());
        for room in [2, 6, 7] {
            o.location.as_mut().unwrap().map_id = room;
            assert_eq!(pick(&o), Some(0));
        }
        o.location.as_mut().unwrap().map_id = 5;
        assert_eq!(pick(&o), Some(1));
        o.unknown.insert("party[0].moves".into(), "unread".into());
        assert_eq!(pick(&o), Some(0));
        o.unknown.clear();
        let disabled = BattleState {
            disabled_slot: Some(1),
            ..BattleState::default()
        };
        assert_eq!(choose_move(&o, &COVERAGE, &disabled), Some(0));
        o.battle.as_mut().unwrap().player.status = 8;
        assert_eq!(pick(&o), Some(0));
        o.battle.as_mut().unwrap().player.status = 0;
        o.battle.as_mut().unwrap().player.hp = 90;
        assert_eq!(pick(&o), Some(0));
        o.battle.as_mut().unwrap().player.hp = 180;
        o.battle.as_mut().unwrap().kind = crate::observation::BattleKind::Wild;
        assert_eq!(pick(&o), Some(0));
    }

    #[test]
    fn coverage_finds_special_attacks_in_reordered_slots() {
        let mut o = coverage_match();
        let b = o.battle.as_mut().unwrap();
        b.player.species_index = 157;
        b.player.moves.ids = [172, 53, 0, 0];
        b.player.moves.pp = [25, 15, 0, 0];
        b.player.stats.special = 100;
        b.opponent.stats.special_defense = Some(90);
        b.opponent.hp = 160;
        b.opponent.max_hp = 160;
        assert_eq!(coverage_opener(b, &[0, 1], 1), Some(0));
        b.player.moves.pp[0] = 0;
        assert_eq!(coverage_opener(b, &[0, 1], 1), None);
    }

    #[test]
    fn voluntary_switch_requires_unique_live_party_and_matching_active() {
        let obs = switch_ready();
        let choose = |o: &Observation| {
            choose_switch_slot(o, &BattlePlan::WITH_SWITCH, &BattleState::default())
        };
        assert_eq!(choose(&obs), Some(1));
        for path in [
            "party[1].moves",
            "battle.opponent.hp",
            "menu.current_item",
            "screen_text[0]",
            "scene",
        ] {
            let mut unread = obs.clone();
            unread.unknown.insert(path.into(), "changed".into());
            assert_eq!(choose(&unread), None, "{path}");
        }
        let mut unrelated = obs.clone();
        unrelated
            .unknown
            .insert("party_size_hint".into(), "changed".into());
        assert_eq!(choose(&unrelated), Some(1));
        let mut stale = obs.clone();
        stale.party.as_mut().unwrap().swap(0, 1);
        assert_eq!(choose(&stale), None);
        let mut observed = BattleState::default();
        observed.observe(&stale);
        assert_eq!(
            choose_switch_slot(&stale, &BattlePlan::WITH_SWITCH, &observed),
            Some(0)
        );
        assert_eq!(
            choose_switch_slot(&obs, &BattlePlan::WITH_SWITCH, &observed),
            None
        );
        for slot in [0, 1] {
            let mut changed = obs.clone();
            let party = changed.party.as_mut().unwrap();
            party.push(party[slot].clone());
            assert_eq!(choose(&changed), None);
            let mut changed = obs.clone();
            changed.party.as_mut().unwrap()[slot].egg = true;
            assert_eq!(choose(&changed), None);
            let mut changed = obs.clone();
            changed.party.as_mut().unwrap()[slot].hp = 0;
            assert_eq!(choose(&changed), None);
        }
        let mut changed = obs.clone();
        changed.party.as_mut().unwrap()[0].hp -= 1;
        assert_eq!(choose(&changed), None);
        changed.party = None;
        assert_eq!(choose(&changed), None);
    }

    fn switch_ready() -> Observation {
        use crate::testkit::{battle, mon, overworld};
        let mut lead = mon(19, [0x88; 2], 20);
        lead.stats.special_defense = Some(6);
        let mut backup = lead.clone();
        backup.species_index = 197;
        backup.nickname = Some("ALLY".into());
        backup.moves.ids[0] = 44;
        let mut foe = lead.clone();
        foe.species_index = 93;
        let mut obs = battle(
            &overworld(vec![lead, backup], 0),
            foe,
            &["FIGHT  \u{25b6}PKMN"],
        );
        obs.game_id = crate::game::Game::Crystal.id().into();
        obs.battle.as_mut().unwrap().kind = crate::observation::BattleKind::Trainer;
        obs
    }

    #[test]
    fn voluntary_switch_revalidates_both_menus_and_confirms_once() {
        let key = |o: &Observation, state: &mut BattleState| {
            state.observe(o);
            battle_input_with_plan_and_protected(o, &BattlePlan::WITH_SWITCH, state, &[])[0].keys
        };
        let obs = switch_ready();
        let mut state = BattleState::default();
        assert_eq!(key(&obs, &mut state), u16::from(A));
        let mut list = obs.clone();
        list.screen_text = Some(vec![
            String::new(),
            "\u{25b6}LEAD 20/ 20".into(),
            String::new(),
            "ALLY 20/ 20".into(),
            "Which PKMN?".into(),
        ]);
        list.menu.as_mut().unwrap().cursor_line = "\u{25b6}LEAD 20/ 20".into();
        assert_eq!(key(&list, &mut state), u16::from(DOWN));
        list.menu.as_mut().unwrap().current_item = 2;
        list.menu.as_mut().unwrap().cursor_line = "\u{25b6}ALLY 20/ 20".into();
        list.screen_text.as_mut().unwrap()[1] = "LEAD 20/ 20".into();
        list.screen_text.as_mut().unwrap()[3] = "\u{25b6}ALLY 20/ 20".into();
        let mut confirm = obs.clone();
        confirm.menu.as_mut().unwrap().cursor_line = "\u{25b6}SWITCH".into();
        confirm.screen_text = Some(vec!["\u{25b6}SWITCH".into()]);
        assert_eq!(key(&confirm, &mut state.clone()), u16::from(B));
        for bad in [0, 3, 255] {
            let mut stale = list.clone();
            stale.menu.as_mut().unwrap().current_item = bad;
            assert_eq!(key(&stale, &mut state.clone()), u16::from(B));
        }
        let mut stale = list.clone();
        stale.menu.as_mut().unwrap().cursor_line = "\u{25b6}ALLY 0/ 20".into();
        stale.screen_text.as_mut().unwrap()[3] = "\u{25b6}ALLY 0/ 20".into();
        assert_eq!(key(&stale, &mut state.clone()), u16::from(B));
        stale.menu.as_mut().unwrap().cursor_line = "\u{25b6}LEAD 20/ 20".into();
        stale.screen_text.as_mut().unwrap()[3] = "\u{25b6}LEAD 20/ 20".into();
        assert_eq!(key(&stale, &mut state.clone()), u16::from(B));
        for menu in [&list, &confirm] {
            for path in [
                "party[1].hp",
                "battle.player.moves[0]",
                "screen_text[0]",
                "menu.cursor_line",
            ] {
                let mut unread = menu.clone();
                unread.unknown.insert(path.into(), "changed".into());
                let mut aborted = state.clone();
                assert_eq!(key(&unread, &mut aborted), u16::from(B), "{path}");
                assert!(aborted.switch_blocked());
                assert_eq!(key(menu, &mut aborted), u16::from(B));
            }
            for change in 0..8 {
                let mut stale = menu.clone();
                match change {
                    0 => stale.party = None,
                    1 => stale.party.as_mut().unwrap()[1].egg = true,
                    2 => stale.party.as_mut().unwrap()[1].hp = 0,
                    3 => stale.party.as_mut().unwrap().swap(0, 1),
                    4 => stale.battle.as_mut().unwrap().opponent.hp -= 1,
                    5 => stale.battle.as_mut().unwrap().player.level += 1,
                    6 => stale.battle.as_mut().unwrap().opponent.level += 1,
                    _ => {
                        stale.unknown.insert("party".into(), "changed".into());
                    }
                }
                let mut aborted = state.clone();
                assert_eq!(key(&stale, &mut aborted), u16::from(B));
                assert_eq!(key(menu, &mut aborted), u16::from(B));
            }
            assert_eq!(key(menu, &mut state), u16::from(A));
            assert_ne!(key(menu, &mut state), u16::from(A));
        }
        let mut switched = obs.clone();
        let mut unexpected = state.clone();
        switched.battle.as_mut().unwrap().player.level += 1;
        unexpected.observe(&switched);
        assert!(unexpected.switch_blocked());
        switched.battle.as_mut().unwrap().player = switched.party.as_ref().unwrap()[1].clone();
        state.observe(&switched);
        assert_eq!(state.active_party_slot, 1);
        assert!(state.pending_switch.is_none());
        assert!(!state.switch_blocked());
    }

    #[test]
    fn tactical_cures_heals_switches_and_move_learning_behave_safely() {
        use crate::game::{
            Dvs, Game,
            crystal_care::{
                ITEM_ANTIDOTE, ITEM_AWAKENING, ITEM_FULL_HEAL, ITEM_FULL_RESTORE, ITEM_POTION,
                ITEM_SUPER_POTION, MOVE_CUT, MOVE_HEADBUTT, PROTECTED_HM_MOVES,
            },
        };
        use crate::observation::{Battle, BattleKind, ItemCount, Menu, Moves, Pokemon, Stats};
        use crate::story::Pockets;
        use crate::testkit::overworld;

        const TACKLE: u8 = 33;
        const LEER: u8 = 43;
        const EMBER: u8 = 52;
        const SMOKESCREEN: u8 = 108;
        const FLAME_WHEEL: u8 = 172;
        const BITE: u8 = 44;

        let crystal_mon = |species_index, level, hp, max_hp, status, ids, pp, stats| Pokemon {
            species_index,
            species: None,
            nickname: None,
            level,
            hp,
            max_hp,
            status,
            dvs: Dvs::from_packed([0x88, 0x88]),
            moves: Moves { ids, pp },
            stats,
            experience: None,
            shiny: None,
            held_item: None,
            egg: false,
        };
        let base_stats = Stats {
            attack: 36,
            defense: 36,
            speed: 40,
            special: 42,
            special_defense: Some(36),
        };
        let make_battle =
            |kind, player: Pokemon, opponent: Pokemon, items: Option<Vec<ItemCount>>| {
                let mut obs = overworld(vec![player.clone()], 0);
                obs.game_id = Game::Crystal.id().into();
                obs.scene = Scene::Battle;
                obs.pockets = Some(Pockets {
                    items,
                    key_items: Some(vec![]),
                    balls: Some(vec![]),
                    tm_hms: Some(vec![]),
                });
                obs.battle = Some(Battle {
                    modifiers: None,
                    kind,
                    player,
                    opponent,
                });
                obs.menu = Some(Menu {
                    cursor_line: "▶FIGHT  PKMN".into(),
                    current_item: 1,
                    max_item: 4,
                });
                obs
            };

        // Rule 1: Cure picks most specific item (Awakening over Full Heal / Full Restore),
        // skips wild battles and unread pockets, cures sleep even with a KO move, and caps at 3.
        let asleep_lead = crystal_mon(
            156,
            28,
            60,
            70,
            0x02,
            [EMBER, TACKLE, 0, 0],
            [25, 35, 0, 0],
            base_stats,
        );
        let weak_foe = crystal_mon(
            93,
            20,
            5,
            50,
            0,
            [TACKLE, 0, 0, 0],
            [35, 0, 0, 0],
            Stats {
                attack: 20,
                defense: 20,
                speed: 35,
                special: 30,
                special_defense: Some(20),
            },
        );
        let bag = Some(vec![
            ItemCount {
                item: ITEM_FULL_RESTORE,
                count: 1,
            },
            ItemCount {
                item: ITEM_FULL_HEAL,
                count: 2,
            },
            ItemCount {
                item: ITEM_AWAKENING,
                count: 1,
            },
            ItemCount {
                item: ITEM_ANTIDOTE,
                count: 1,
            },
        ]);
        let obs = make_battle(
            BattleKind::Trainer,
            asleep_lead.clone(),
            weak_foe.clone(),
            bag.clone(),
        );
        assert_eq!(
            choose_battle_action(&obs, &BattlePlan::WITH_CURES, &BattleState::default()),
            Some(BattleAction::UseItem {
                item: ITEM_AWAKENING,
                name: "AWAKENING",
            })
        );
        assert_eq!(
            choose_battle_action(&obs, &BattlePlan::DEFAULT, &BattleState::default()),
            Some(BattleAction::UseMove(0))
        );
        let wild = make_battle(
            BattleKind::Wild,
            asleep_lead.clone(),
            weak_foe.clone(),
            bag.clone(),
        );
        assert_eq!(
            choose_battle_action(&wild, &BattlePlan::WITH_CURES, &BattleState::default()),
            Some(BattleAction::UseMove(0))
        );
        let unread = make_battle(
            BattleKind::Trainer,
            asleep_lead.clone(),
            weak_foe.clone(),
            None,
        );
        assert_eq!(
            choose_battle_action(&unread, &BattlePlan::WITH_CURES, &BattleState::default()),
            Some(BattleAction::UseMove(0))
        );
        let poisoned = crystal_mon(
            156,
            28,
            60,
            70,
            0x08,
            [EMBER, TACKLE, 0, 0],
            [25, 35, 0, 0],
            base_stats,
        );
        // Poisoned with a guaranteed 1-turn KO: attack instead of wasting Antidote.
        let poison_ko = make_battle(
            BattleKind::Trainer,
            poisoned.clone(),
            weak_foe.clone(),
            bag.clone(),
        );
        assert_eq!(
            choose_battle_action(&poison_ko, &BattlePlan::WITH_CURES, &BattleState::default()),
            Some(BattleAction::UseMove(0))
        );
        let mut sturdy_foe = weak_foe.clone();
        sturdy_foe.hp = 60;
        let poison_long = make_battle(BattleKind::Trainer, poisoned, sturdy_foe.clone(), bag);
        assert_eq!(
            choose_battle_action(
                &poison_long,
                &BattlePlan::WITH_CURES,
                &BattleState::default()
            ),
            Some(BattleAction::UseItem {
                item: ITEM_ANTIDOTE,
                name: "ANTIDOTE",
            })
        );
        let capped = BattleState {
            cures_used: MAX_CURES_PER_OPPONENT,
            ..BattleState::default()
        };
        assert_eq!(
            choose_battle_action(&poison_long, &BattlePlan::WITH_CURES, &capped),
            Some(BattleAction::UseMove(0))
        );

        // Rule 2: Net-turn heal check (slower at 20 HP vs 22 hit skips Potion 40 <= 44,
        // picks Super Potion 70 > 44; faster accepts Potion 40 > 22).
        let slower_hurt = crystal_mon(
            156,
            28,
            20,
            70,
            0,
            [EMBER, 0, 0, 0],
            [25, 0, 0, 0],
            Stats {
                speed: 30,
                ..base_stats
            },
        );
        let fast_foe = crystal_mon(
            93,
            28,
            60,
            60,
            0,
            [TACKLE, 0, 0, 0],
            [35, 0, 0, 0],
            Stats {
                attack: 25,
                defense: 35,
                speed: 55,
                special: 40,
                special_defense: Some(35),
            },
        );
        let potions = Some(vec![
            ItemCount {
                item: ITEM_POTION,
                count: 2,
            },
            ItemCount {
                item: ITEM_SUPER_POTION,
                count: 2,
            },
        ]);
        let heal_obs = make_battle(
            BattleKind::Trainer,
            slower_hurt,
            fast_foe.clone(),
            potions.clone(),
        );
        let mut hit_state = BattleState {
            max_observed_hit_on_us: 22,
            ..BattleState::default()
        };
        assert_eq!(
            choose_battle_action(&heal_obs, &BattlePlan::WITH_HEALS, &hit_state),
            Some(BattleAction::UseItem {
                item: ITEM_SUPER_POTION,
                name: "SUPER POTION",
            })
        );
        let faster_hurt = crystal_mon(
            156,
            28,
            20,
            70,
            0,
            [EMBER, 0, 0, 0],
            [25, 0, 0, 0],
            Stats {
                speed: 65,
                ..base_stats
            },
        );
        // When missing 50 HP against a 22-dmg threat, prefer Super Potion (+50,
        // zero waste) over burning a tiny Potion (+20) or wasting a Hyper Potion (+200).
        let rich_potions = Some(vec![
            ItemCount {
                item: ITEM_POTION,
                count: 2,
            },
            ItemCount {
                item: ITEM_SUPER_POTION,
                count: 2,
            },
            ItemCount {
                item: crate::game::crystal_care::ITEM_HYPER_POTION,
                count: 1,
            },
        ]);
        let fast_obs = make_battle(
            BattleKind::Trainer,
            faster_hurt,
            fast_foe.clone(),
            rich_potions,
        );
        assert_eq!(
            choose_battle_action(&fast_obs, &BattlePlan::WITH_HEALS, &hit_state),
            Some(BattleAction::UseItem {
                item: ITEM_SUPER_POTION,
                name: "SUPER POTION",
            })
        );
        // Small missing HP still chooses Potion to conserve Super Potion.
        let small_gap = crystal_mon(
            156,
            18,
            15,
            30,
            0,
            [EMBER, 0, 0, 0],
            [25, 0, 0, 0],
            Stats {
                speed: 65,
                ..base_stats
            },
        );
        let small_obs = make_battle(BattleKind::Trainer, small_gap, fast_foe.clone(), potions);
        assert_eq!(
            choose_battle_action(
                &small_obs,
                &BattlePlan::WITH_HEALS,
                &BattleState {
                    max_observed_hit_on_us: 15,
                    ..BattleState::default()
                }
            ),
            Some(BattleAction::UseItem {
                item: ITEM_POTION,
                name: "POTION",
            })
        );
        // On a Pokemon with max_hp < 200, Hyper Potion is chosen over Max Potion
        // and Full Restore, and Max Potion is chosen over Full Restore.
        let low_max_full_bag = Some(vec![
            ItemCount {
                item: crate::game::crystal_care::ITEM_FULL_RESTORE,
                count: 1,
            },
            ItemCount {
                item: crate::game::crystal_care::ITEM_MAX_POTION,
                count: 1,
            },
            ItemCount {
                item: crate::game::crystal_care::ITEM_HYPER_POTION,
                count: 1,
            },
        ]);
        let conserve_full_mon = crystal_mon(
            156,
            24,
            10,
            68,
            0,
            [EMBER, 0, 0, 0],
            [25, 0, 0, 0],
            Stats {
                speed: 65,
                ..base_stats
            },
        );
        let conserve_full_obs = make_battle(
            BattleKind::Trainer,
            conserve_full_mon.clone(),
            fast_foe.clone(),
            low_max_full_bag,
        );
        assert_eq!(
            choose_battle_action(&conserve_full_obs, &BattlePlan::WITH_HEALS, &hit_state),
            Some(BattleAction::UseItem {
                item: crate::game::crystal_care::ITEM_HYPER_POTION,
                name: "HYPER POTION",
            })
        );
        let no_hyper_bag = Some(vec![
            ItemCount {
                item: crate::game::crystal_care::ITEM_FULL_RESTORE,
                count: 1,
            },
            ItemCount {
                item: crate::game::crystal_care::ITEM_MAX_POTION,
                count: 1,
            },
        ]);
        let no_hyper_obs = make_battle(
            BattleKind::Trainer,
            conserve_full_mon,
            fast_foe.clone(),
            no_hyper_bag,
        );
        assert_eq!(
            choose_battle_action(&no_hyper_obs, &BattlePlan::WITH_HEALS, &hit_state),
            Some(BattleAction::UseItem {
                item: crate::game::crystal_care::ITEM_MAX_POTION,
                name: "MAX POTION",
            })
        );
        // Item failure blacklist prevents looping on the same item.
        hit_state.failed_items.push(ITEM_SUPER_POTION);
        assert_eq!(
            choose_battle_action(&heal_obs, &BattlePlan::WITH_HEALS, &hit_state),
            Some(BattleAction::UseMove(0))
        );

        // Rule 3: Switch when lead cannot hurt Ghost opponent (Normal-only moves),
        // skipping Eggs, fainted allies, and allies that also cannot hurt Ghost.
        let normal_only = crystal_mon(
            19,
            25,
            50,
            50,
            0,
            [TACKLE, 0, 0, 0],
            [35, 0, 0, 0],
            base_stats,
        );
        let mut egg = normal_only.clone();
        egg.egg = true;
        let fainted_dark = crystal_mon(
            197,
            25,
            0,
            60,
            0,
            [BITE, 0, 0, 0],
            [25, 0, 0, 0],
            base_stats,
        );
        let mut healthy_dark = fainted_dark.clone();
        healthy_dark.hp = 60;
        let mut switch_obs = make_battle(BattleKind::Trainer, normal_only.clone(), fast_foe, None);
        switch_obs.party = Some(vec![normal_only, egg, fainted_dark, healthy_dark]);
        assert_eq!(
            choose_battle_action(
                &switch_obs,
                &BattlePlan::WITH_SWITCH,
                &BattleState::default()
            ),
            Some(BattleAction::SwitchTo(3))
        );
        let blocked = BattleState {
            switch_blocked: true,
            ..BattleState::default()
        };
        assert_eq!(
            choose_switch_slot(&switch_obs, &BattlePlan::WITH_SWITCH, &blocked),
            None
        );
        assert_eq!(
            choose_battle_action(&switch_obs, &BattlePlan::WITH_SWITCH, &blocked),
            Some(BattleAction::UseMove(0))
        );

        // Rule 4: Move learning parses offered move, protects HM/field moves,
        // picks Leer (0) before Smokescreen (500) before Tackle, and fails closed
        // on unknown or weaker moves.
        assert_eq!(
            parse_offered_move(
                Game::Crystal,
                &[
                    "QUILAVA is".into(),
                    "trying to learn".into(),
                    "FLAME WHEEL!".into(),
                ]
            ),
            Some(FLAME_WHEEL)
        );
        assert_eq!(
            parse_offered_move(Game::Crystal, &["make room for ???".into()]),
            None
        );
        let learner = crystal_mon(
            156,
            31,
            70,
            70,
            0,
            [MOVE_CUT, SMOKESCREEN, LEER, TACKLE],
            [30, 20, 30, 35],
            base_stats,
        );
        assert_eq!(
            choose_forgotten_slot(Game::Crystal, &learner, FLAME_WHEEL, PROTECTED_HM_MOVES),
            Some(2)
        );
        let hm_learner = crystal_mon(
            156,
            31,
            70,
            70,
            0,
            [MOVE_CUT, MOVE_HEADBUTT, EMBER, TACKLE],
            [30, 15, 25, 35],
            base_stats,
        );
        assert_eq!(
            choose_forgotten_slot(
                Game::Crystal,
                &hm_learner,
                FLAME_WHEEL,
                &[MOVE_CUT, MOVE_HEADBUTT]
            ),
            Some(3)
        );
        // Offering a weaker move (Leer) returns None so the prompt is declined.
        assert_eq!(
            choose_forgotten_slot(Game::Crystal, &hm_learner, LEER, PROTECTED_HM_MOVES),
            None
        );

        // Backward-compatible BattlePlan JSON without #163 fields defaults all 4 to false.
        let legacy_json =
            r#"{"move_policy":"expected_damage","max_accuracy_drops":2,"setup_min_turns":4}"#;
        let parsed: BattlePlan = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(parsed, BattlePlan::SMOKESCREEN);
        assert!(
            !parsed.use_cures
                && !parsed.use_heals
                && !parsed.switch_on_wall
                && !parsed.learn_better_moves
        );

        // Pack row matching avoids prefix traps (POTION vs SUPER POTION).
        assert!(pack_row_matches("▶POTION × 3", "POTION"));
        assert!(!pack_row_matches("▶SUPER POTION × 2", "POTION"));
        assert!(pack_row_matches("▶AWAKENING", "AWAKENING"));

        // Pack exhaustion after MAX_PACK_POCKET_SWITCHES blacklists item instead of looping.
        let mut pack_state = BattleState {
            pending_item: Some(PendingItem {
                item: ITEM_AWAKENING,
                name: "AWAKENING",
                count_before: 1,
                is_cure: true,
                pocket_switches: MAX_PACK_POCKET_SWITCHES,
                rows_seen: 0,
                selected: false,
                left_main_menu: true,
            }),
            ..BattleState::default()
        };
        let mut cancel_obs = obs.clone();
        cancel_obs.menu = Some(Menu {
            cursor_line: "▶CANCEL".into(),
            current_item: 1,
            max_item: 1,
        });
        assert_eq!(
            battle_input_with_plan_and_protected(
                &cancel_obs,
                &BattlePlan::WITH_CURES,
                &mut pack_state,
                PROTECTED_HM_MOVES,
            )[0]
            .keys,
            u16::from(B)
        );
        assert!(pack_state.pending_item.is_none());
        assert!(pack_state.failed_items.contains(&ITEM_AWAKENING));

        // Crystal battle Pack `▶USE` submenu and `"Use on which PKMN?"` (lowercase w),
        // followed by returning to `▶PACK` which reconciles `pending_item` and increments
        // `cures_used`.
        let mut use_state = BattleState {
            pending_item: Some(PendingItem {
                item: ITEM_AWAKENING,
                name: "AWAKENING",
                count_before: 1,
                is_cure: true,
                pocket_switches: 0,
                rows_seen: 0,
                selected: false,
                left_main_menu: true,
            }),
            active_party_slot: 0,
            ..BattleState::default()
        };
        let mut use_submenu = obs.clone();
        use_submenu.screen_text = Some(vec!["USE".into(), "CANCEL".into()]);
        use_submenu.menu = Some(Menu {
            cursor_line: "▶USE".into(),
            current_item: 1,
            max_item: 2,
        });
        assert_eq!(
            battle_input_with_plan_and_protected(
                &use_submenu,
                &BattlePlan::WITH_CURES,
                &mut use_state,
                PROTECTED_HM_MOVES,
            )[0]
            .keys,
            u16::from(A)
        );
        let mut target_prompt = obs.clone();
        target_prompt.screen_text = Some(vec!["Use on which PKMN?".into()]);
        target_prompt.menu = Some(Menu {
            cursor_line: "▶QUILAVA 60/ 70".into(),
            current_item: 1,
            max_item: 1,
        });
        assert_eq!(
            battle_input_with_plan_and_protected(
                &target_prompt,
                &BattlePlan::WITH_CURES,
                &mut use_state,
                PROTECTED_HM_MOVES,
            )[0]
            .keys,
            u16::from(A)
        );
        assert!(use_state.pending_item.unwrap().selected);
        let mut forced_state = use_state.clone();
        let mut forced = target_prompt.clone();
        forced.battle.as_mut().unwrap().player.hp = 0;
        forced.pockets.as_mut().unwrap().items = Some(vec![]);
        forced.screen_text = Some(vec!["Which PKMN?".into()]);
        forced.menu.as_mut().unwrap().cursor_line = "\u{25b6}LEAD 0/ 70".into();
        forced_state.observe(&forced);
        assert!(forced_state.pending_item.is_none());
        assert_eq!(forced_state.cures_used(), 1);
        assert_eq!(
            battle_input_with_plan_and_protected(
                &forced,
                &BattlePlan::SEARCH,
                &mut forced_state,
                PROTECTED_HM_MOVES,
            )[0]
            .keys,
            u16::from(DOWN)
        );
        let mut back_on_pack = obs.clone();
        back_on_pack.pockets = Some(Pockets {
            items: Some(vec![]),
            key_items: Some(vec![]),
            balls: Some(vec![]),
            tm_hms: Some(vec![]),
        });
        back_on_pack.menu = Some(Menu {
            cursor_line: "▶PACK   RUN".into(),
            current_item: 1,
            max_item: 2,
        });
        use_state.observe(&back_on_pack);
        assert!(use_state.pending_item.is_none());
        assert_eq!(use_state.cures_used(), 1);

        // Mean Look / unchanged active mon returning to `FIGHT  ▶PKMN` latches
        // `switch_blocked` and navigates LEFT back to `▶FIGHT`.
        let mut blocked_state = BattleState {
            pending_switch: Some(PendingSwitch {
                party_slot: 3,
                game_id: switch_obs.game_id.clone(),
                party: switch_obs.party.clone().unwrap(),
                battle: switch_obs.battle.clone().unwrap(),
                selected: true,
                attempted: true,
                left_main_menu: true,
            }),
            active_party_slot: 0,
            last_player: Some(PlayerKey {
                species_index: switch_obs.battle.as_ref().unwrap().player.species_index,
                level: switch_obs.battle.as_ref().unwrap().player.level,
                dvs: switch_obs.battle.as_ref().unwrap().player.dvs,
            }),
            ..BattleState::default()
        };
        let mut pkmn_cursor = switch_obs.clone();
        pkmn_cursor.menu = Some(Menu {
            cursor_line: "FIGHT  ▶PKMN".into(),
            current_item: 2,
            max_item: 2,
        });
        blocked_state.observe(&pkmn_cursor);
        assert!(blocked_state.switch_blocked());
        assert!(blocked_state.pending_switch.is_none());
        assert_eq!(
            battle_input_with_plan_and_protected(
                &pkmn_cursor,
                &BattlePlan::WITH_SWITCH,
                &mut blocked_state,
                PROTECTED_HM_MOVES,
            )[0]
            .keys,
            u16::from(LEFT)
        );

        // When no item/switch applies, `▶PACK` moves UP and `PACK   ▶RUN` moves LEFT to `▶FIGHT`.
        let mut plain_state = BattleState::default();
        let mut on_pack = obs.clone();
        on_pack.menu = Some(Menu {
            cursor_line: "▶PACK   RUN".into(),
            current_item: 1,
            max_item: 2,
        });
        assert_eq!(
            battle_input_with_plan_and_protected(
                &on_pack,
                &BattlePlan::DEFAULT,
                &mut plain_state,
                PROTECTED_HM_MOVES,
            )[0]
            .keys,
            u16::from(UP)
        );
        let mut on_run = obs.clone();
        on_run.menu = Some(Menu {
            cursor_line: "PACK   ▶RUN".into(),
            current_item: 2,
            max_item: 2,
        });
        assert_eq!(
            battle_input_with_plan_and_protected(
                &on_run,
                &BattlePlan::DEFAULT,
                &mut plain_state,
                PROTECTED_HM_MOVES,
            )[0]
            .keys,
            u16::from(LEFT)
        );
    }
}
