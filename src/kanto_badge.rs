//! A single opt-in run from a blank Red, Blue or Yellow cartridge. All
//! gameplay, including losses, purchases and saves, uses ordinary inputs.
//! The caller supplies trusted worker and bridge paths, never a save.
use crate::{
    Result,
    client::Client,
    game::{self, Game},
    observation::{Observation, Scene},
    protocol::Segment,
    routine::{self, Driver, WorkerDriver},
    search, session,
    world_state::Packet,
};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

mod route;

pub const MAX_FRAMES: u64 = 240_000;

/// Only for a new game. A failure leaves the new session in the library,
/// including any valid saves made before the stop. No resume or auto-retry.
pub struct Request<'a> {
    pub rom: &'a Path,
    pub sessions: &'a Path,
    pub program: &'a Path,
    pub backend: &'a Path,
    pub frames: u64,
    /// Off the input thread, one new stream per worker.
    pub world: Option<fn(&Packet) -> io::Result<()>>,
    pub cancelled: fn() -> bool,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Parcel,
    Forest,
    Train,
    Return,
    Shop,
    Recruit,
    Raise,
    Pewter,
    Verify,
}
#[derive(Debug, Serialize)]
pub struct Progress {
    pub stage: Stage,
    pub frames: u64,
    pub event: &'static str,
    pub level: Option<u8>,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub game_id: &'static str,
    pub session_id: String,
    pub frames: u64,
    pub revision: u64,
    pub cold_continues: u8,
    pub boulder_badge: bool,
    pub training_wins: u32,
    pub training_heals: u32,
    pub blackout: Option<&'static str>,
    pub balls_bought: u8,
}

fn require(ok: bool, message: &'static str) -> Result<()> {
    if !ok {
        return Err(message.into());
    }
    Ok(())
}

// Resolve the existing ancestor first. Never create even a missing output
// folder under a session or through an alias to one.
fn library(root: &Path) -> Result<PathBuf> {
    require(!root.as_os_str().is_empty(), "Missing sessions directory")?;
    let path = std::env::current_dir()?.join(root);
    let mut base = path.as_path();
    while fs::symlink_metadata(base).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
        require(base.file_name().is_some(), "Invalid sessions directory")?;
        base = base.parent().ok_or("No sessions parent")?;
    }
    let resolved = fs::canonicalize(base)?;
    require(resolved.is_dir(), "Expected a sessions directory")?;
    for dir in resolved.ancestors() {
        match fs::symlink_metadata(dir.join("session.json")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
            Ok(_) => return Err("Choose a library outside any existing session".into()),
        }
    }
    Ok(resolved.join(path.strip_prefix(base)?))
}

fn check_frames(current: u64, segments: &[Segment], limit: u64) -> Result<()> {
    let requested = segments.iter().map(|s| u64::from(s.frames)).sum::<u64>();
    require(
        requested > 0 && requested <= limit.saturating_sub(current),
        "Kanto frame limit reached",
    )
}

fn same_progress(a: &Observation, b: &Observation) -> bool {
    a.game_id == b.game_id
        && a.scene == Scene::Overworld
        && b.scene == Scene::Overworld
        && routine::position(a).is_some()
        && routine::position(a) == routine::position(b)
        && a.player.is_some()
        && a.player == b.player
        && a.party.as_ref().is_some_and(|p| !p.is_empty())
        && a.party == b.party
        && a.bag.is_some()
        && a.bag == b.bag
}

// Route helpers only see this driver's bounded run method. Count continuations,
// normal saves and waiting frames against the same limit as travel and combat.
struct Play<'a> {
    worker: WorkerDriver<'a>,
    stage: Stage,
    budget: u64,
    cancelled: fn() -> bool,
    notify: &'a mut dyn FnMut(Progress),
    report: &'a mut Report,
}

impl Play<'_> {
    fn event(&mut self, event: &'static str, level: Option<u8>) {
        (self.notify)(Progress {
            stage: self.stage,
            frames: self.report.frames,
            event,
            level,
        });
    }
    fn publish(&mut self, end: &Observation) -> Result<u64> {
        let before = self.worker.flush()?;
        let settled = routine::settle(self, 2000)?;
        require(same_progress(end, &settled), "Progress changed before SAVE")?;
        search::save_from_overworld(self, settled)?;
        let revision = self.worker.flush()?;
        if revision <= before {
            return Err(routine::not_published(before).into());
        }
        Ok(revision)
    }
}

impl Driver for Play<'_> {
    fn frames(&self) -> u64 {
        self.worker.frames()
    }
    fn sampled(&self) -> &[u8] {
        self.worker.memory()
    }
    fn run(&mut self, segments: &[Segment]) -> Result<Observation> {
        require(!(self.cancelled)(), "Kanto run interrupted")?;
        let prior = self.report.frames;
        check_frames(prior, segments, self.budget)?;
        let before = self.worker.frames();
        let result = self.worker.run(segments);
        self.report.frames += self.worker.frames() - before;
        let o = result?;
        require(
            o.game_id == self.report.game_id && o.frame == self.worker.frames(),
            "Unexpected worker frame or game",
        )?;
        if prior / 4096 != self.report.frames / 4096 {
            self.event(
                "playing",
                o.party.as_ref().and_then(|p| p.first()).map(|p| p.level),
            );
        }
        Ok(o)
    }
}

fn reopen(dir: &Path, report: &Report) -> Result<session::Session> {
    require(
        session::require_session(dir)? == dir,
        "Session moved during Kanto play",
    )?;
    let stored = session::Session::open(dir)?;
    require(
        stored.game.id() == report.game_id
            && stored.manifest.session_id == report.session_id
            && stored.manifest.parent.is_none()
            && stored.manifest.source_save.is_none()
            && stored.recovery().is_none()
            && stored.revision() == report.revision,
        "Session changed or needs recovery",
    )?;
    Ok(stored)
}

/// Play only in the newly created session. The final worker must Continue
/// from published SRAM and reproduce the position, player and whole party.
pub fn new_game(request: Request<'_>, mut notify: impl FnMut(Progress)) -> Result<Report> {
    require(
        (1..=MAX_FRAMES).contains(&request.frames),
        "Use a frame limit from 1 to 240000",
    )?;
    require(!(request.cancelled)(), "Kanto run interrupted")?;
    let root = library(request.sessions)?;
    let game = Game::identify(&game::read_bounded(request.rom, game::MAX_ROM_SIZE, "ROM")?)?;
    require(
        matches!(game, Game::Red | Game::Blue | Game::Yellow),
        "Kanto badge requires an admitted Red, Blue or Yellow ROM",
    )?;
    require(
        request.backend.is_file() && request.program.is_file(),
        "A trusted worker and native bridge are required",
    )?;
    let program = fs::canonicalize(request.program)?;
    let backend = fs::canonicalize(request.backend)?;
    let dir = session::prepare(request.rom, None, &root)?;
    let id = dir
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Missing new session ID")?;
    let mut report = Report {
        game_id: game.id(),
        session_id: id.into(),
        frames: 0,
        revision: 0,
        cold_continues: 0,
        boulder_badge: false,
        training_wins: 0,
        training_heals: 0,
        blackout: None,
        balls_bought: 0,
    };
    let mut stage = Stage::Parcel;
    let mut saved: Option<Observation> = None;
    let mut run = || -> Result<()> {
        require(
            dir.parent() == Some(root.as_path())
                && reopen(&dir, &report)?.newest_save() == game.blank_save(),
            "Expected a fresh blank session",
        )?;
        for _ in 0..7 {
            require(!(request.cancelled)(), "Kanto run interrupted")?;
            let mut client = Client::spawn_headless(&program, &dir, &backend)?;
            if let Some(sink) = request.world {
                client.watch_world(sink)?;
            }
            let worker = WorkerDriver::start(&mut client)?;
            require(
                worker.game == game && worker.client.revision() == Some(report.revision),
                "Worker opened a different game or revision",
            )?;
            let mut d = Play {
                worker,
                stage,
                budget: request.frames,
                cancelled: request.cancelled,
                notify: &mut notify,
                report: &mut report,
            };
            d.event("starting", None);
            let continued = if let Some(first) = saved.take() {
                let o = routine::continue_saved_game(&mut d, 8000)?;
                require(
                    same_progress(&o, &first),
                    "Cold Continue did not match published progress",
                )?;
                d.report.cold_continues += 1;
                Some(o)
            } else {
                None
            };
            let Some((end, next)) = route::advance(&mut d, continued.as_ref())? else {
                client.stop()?;
                let final_save = reopen(&dir, &report)?;
                require(
                    crate::fast_finish::plan(game, final_save.newest_save())?
                        .context
                        .kanto_badge_mask
                        == Some(1),
                    "Badge missing from verified SRAM",
                )?;
                require(!(request.cancelled)(), "Kanto run interrupted")?;
                report.boulder_badge = true;
                return Ok(());
            };
            report.revision = d.publish(&end)?;
            client.stop()?;
            let stored = reopen(&dir, &report)?;
            require(
                stored.revision_save(report.revision)? == stored.newest_save(),
                "Published SRAM mismatch",
            )?;
            saved = Some(end);
            stage = next;
        }
        Err("Kanto stage limit reached".into())
    };
    let result = run();
    result.map_err(|e| {
        let frames = report.frames;
        format!(
            "Kanto {stage:?} stopped after {frames} frames in new session {id}. Any published saves remain. {e}"
        )
    })?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{observation::Player, testkit};
    #[test]
    fn cap_includes_the_entire_next_packet() {
        let packet = [
            Segment { keys: 1, frames: 4 },
            Segment {
                keys: 0,
                frames: 12,
            },
        ];
        assert!(check_frames(34, &packet, 50).is_ok());
        assert!(check_frames(35, &packet, 50).is_err());
        assert!(check_frames(51, &packet, 50).is_err());
        assert!(check_frames(0, &[], 50).is_err());
    }
    #[test]
    fn progress_must_be_known_and_match_on_both_sides_of_a_save() {
        let mut a = testkit::overworld(vec![testkit::mon(1, [0, 0], 5)], 0);
        assert!(!same_progress(&a, &a));
        a.player = Some(Player {
            name: "test".into(),
            trainer_id: 1,
            money: 5,
            badges: 1,
        });
        assert!(same_progress(&a, &a));
        let mut unknown = a.clone();
        unknown.bag = None;
        assert!(!same_progress(&unknown, &unknown));
        assert!(!same_progress(&a, &unknown));
        let mut b = a.clone();
        b.player.as_mut().unwrap().badges = 0;
        assert!(!same_progress(&a, &b));
        let mut b = a.clone();
        b.party.as_mut().unwrap()[0].hp = 0;
        assert!(!same_progress(&a, &b));
        let mut b = a.clone();
        b.location.as_mut().unwrap().x += 1;
        assert!(!same_progress(&a, &b));
        a.party = None;
        assert!(!same_progress(&a, &a));
    }
}
