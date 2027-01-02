//! The Library start screen: the player's games, adding one from files or a
//! cartridge, and accepting a recovered save.
//!
//! The window's thread owns all of the screen's state. File, hash, and
//! reader work runs on other threads that send one event back, so nothing
//! waits on a lock and the window never waits on a disk. One job runs at a
//! time, and the buttons that start another are off until it ends.

mod balances;

use super::{
    place,
    preferences::{self, Preferences},
    theme::{self, ThemeKind},
    view::{Ability, GameCard, StartWindow},
};
use pokebrute::{
    Result,
    cart::Cartridge,
    game::{
        self, Capability, Game,
        collection::{Held, Place},
    },
    session::{
        self, Session, goals,
        library::{self, Library, SessionView, age},
    },
};
use slint::{ComponentHandle, Model as _, ModelRc, Timer, TimerMode, VecModel};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::{Duration, Instant, SystemTime},
};

/// Where cartridges read from this screen are kept, inside the sessions
/// folder. It holds no `session.json`, so it is never listed as a game.
const CARTRIDGES: &str = "cartridges";

const READER_LINE: &str = "A GB Operator is plugged in. This copies the cartridge's game and save here. Nothing is written to the cartridge.";

/// One of the player's games, as its card shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    directory: PathBuf,
    session_id: Option<String>,
    game_id: Option<String>,
    title: String,
    player: String,
    team: String,
    stats: String,
    stats_ja: String,
    when: String,
    when_ja: String,
    team_ja: String,
    /// Why it cannot be opened, or something to know about its saves.
    note: String,
    kind: Kind,
    /// Why each passed over save does not read, for the review.
    reasons: String,
    /// A copy made by a search, not a game the player added.
    copy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    Ready,
    Broken,
    /// Waits for the player to accept a recovery that passed over these.
    Recovered(Vec<String>),
}

/// Files that were identified and can be added.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Checked {
    rom: PathBuf,
    save: Option<PathBuf>,
    title: String,
    save_line: String,
    abilities: Vec<Capability>,
}

/// What another thread found or did.
enum Event {
    Budgets(
        PathBuf,
        std::result::Result<session::allowance::Page, String>,
    ),
    History(PathBuf, std::result::Result<goals::History, String>),
    Goal(
        Box<SessionView>,
        std::result::Result<Box<goals::Report>, String>,
    ),
    Folder(std::result::Result<Library, String>),
    Listed(std::result::Result<Library, String>),
    Reader(std::result::Result<(), String>),
    Checked(std::result::Result<Checked, String>),
    Added {
        play: bool,
        result: std::result::Result<PathBuf, String>,
    },
    CanOpen(PathBuf, std::result::Result<(), String>),
    Accepted(std::result::Result<u64, String>),
    /// The game and save files read from the cartridge.
    Read(std::result::Result<(PathBuf, PathBuf), String>),
}

/// Work for another thread.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Budgets(PathBuf, Option<String>),
    History(PathBuf, Option<usize>),
    Goal(PathBuf, goals::Request),
    UseFolder(String),
    List,
    FindReader,
    Check(PathBuf, Option<PathBuf>),
    Add(Checked, bool),
    CanOpen(PathBuf),
    Accept(PathBuf, Vec<String>),
    ReadCartridge,
}

/// Newest first. Cache only display lines from the bounded journal, never
/// the token from the goal panel. Back requests a fresh status.
struct GoalHistory {
    directory: PathBuf,
    session_id: String,
    game_id: String,
    lines: Vec<String>,
    cursor: usize,
    before: Option<usize>,
}

impl GoalHistory {
    fn append(&mut self, page: goals::History) -> bool {
        if page.session_id != self.session_id
            || page.game_id != self.game_id
            || page.authorizes_input
            || self.lines.len() + page.entries.len() > goals::MAX_BEFORE
            || self
                .before
                .is_some_and(|before| page.entries.first().map(|e| e.event) != Some(before - 1))
        {
            return false;
        }
        self.cursor = self.lines.len();
        self.before = page.next_before;
        self.lines.extend(page.entries.iter().map(history_line));
        true
    }

    fn earlier(&self) -> bool {
        self.cursor + 1 < self.lines.len() || self.before.is_some()
    }

    fn text(&self) -> &str {
        self.lines
            .get(self.cursor)
            .map_or("No recorded goals yet.", String::as_str)
    }
}

fn history_line(entry: &goals::HistoryEntry) -> String {
    let progress = &entry.progress;
    let action = match entry.action.as_str() {
        "start" => "Goal started",
        "retarget" => "Target changed",
        "pause" => "Paused",
        "resume" => "Resumed",
        "check" => "Progress checked",
        "cancel" => "Cancelled",
        _ => "Unknown action",
    };
    let outcome = match entry.state {
        goals::State::Complete => "   /   Goal reached",
        goals::State::Paused if entry.action == "retarget" => "   /   Still paused",
        _ => "",
    };
    let target = entry
        .previous_target
        .filter(|n| *n != progress.target)
        .map_or_else(String::new, |n| format!("{n} to "));
    let revision = entry
        .previous_revision
        .filter(|n| *n != entry.revision)
        .map_or_else(String::new, |n| format!("{n} to "));
    let levels = entry
        .party
        .iter()
        .map(|m| {
            if m.egg {
                "egg".into()
            } else {
                m.level.to_string()
            }
        })
        .collect::<Vec<_>>();
    format!(
        "{action}{outcome}   /   Goal {}   /   Entry {}\nTarget Lv. {target}{}   /   Save {revision}{}\nParty levels: {}   /   {} of {} at target, {} levels left.",
        entry.job,
        entry.event,
        progress.target,
        entry.revision,
        if levels.is_empty() {
            "none".into()
        } else {
            levels.join(", ")
        },
        progress.at_goal,
        progress.eligible,
        progress.remaining_levels
    )
}

/// Everything the screen shows.
struct Model {
    balances: Option<balances::Balances>,
    history: Option<GoalHistory>,
    goal: Option<(PathBuf, Box<goals::Report>)>,
    root: PathBuf,
    generation: u64,
    changing_folder: bool,
    folder_problem: String,
    notebook: pokebrute::session::notebook::Notebook,
    entries: Vec<Entry>,
    loading: bool,
    copies_shown: bool,
    /// The game whose recovery is being reviewed.
    reviewing: Option<PathBuf>,
    /// The running job's sentence and when it started.
    busy: Option<(&'static str, Instant)>,
    notice: Option<(String, bool)>,
    rom: String,
    save: String,
    problem: String,
    checked: Option<Checked>,
    reader: std::result::Result<(), String>,
    theme: ThemeKind,
    palettes: [theme::Swatches; 3],
    preference_writer: Option<thread::JoinHandle<()>>,
    custom: Option<super::companion::Companion>,
    /// The session to open; the screen then closes.
    chosen: Option<PathBuf>,
    tools_open: bool,
    lets_play_goal: i32,
    lets_play_value: i32,
    tools_notice: String,
}

impl Model {
    fn new(root: &Path) -> Self {
        Self {
            goal: None,
            balances: None,
            history: None,
            root: root.into(),
            generation: 0,
            changing_folder: false,
            folder_problem: String::new(),
            notebook: Default::default(),
            entries: Vec::new(),
            loading: true,
            copies_shown: false,
            reviewing: None,
            busy: None,
            notice: None,
            rom: String::new(),
            save: String::new(),
            problem: String::new(),
            checked: None,
            reader: Err(String::new()),
            theme: ThemeKind::System(false),
            palettes: theme::defaults(),
            preference_writer: None,
            custom: None,
            chosen: None,
            tools_open: false,
            lets_play_goal: 0,
            lets_play_value: 0,
            tools_notice: String::new(),
        }
    }

    #[allow(dead_code)]
    fn close_tools(&mut self) -> bool {
        let was_open = self.tools_open;
        self.tools_open = false;
        was_open
    }

    fn handle_open_tool(&mut self, tool: &str, japanese: bool) {
        self.tools_notice = match tool {
            "starter-search" if japanese => "ゲームを開き、「相棒に任せる」から「最初の１匹を探す」を選びます。".into(),
            "wild-hunt" if japanese => "野生、釣り、ずつき、なぞのタマゴの探索には CLI を使います。".into(),
            "library" if japanese => "下の一覧でゲームを開き、「その他」から「ライブラリとセーブ」を選びます。閲覧専用です。".into(),
            "cartridge" if japanese => "「カートリッジ」で GB Operator を使ってバックアップします。読み取り専用です。".into(),
            "export" if japanese => "ゲームを開き、「その他」から「セーブを書き出す」を選びます。".into(),
            "starter-search" => {
                "Open any game card below and choose Hand over -> Find a starter.".into()
            }
            "wild-hunt" => {
                "Wild, fishing, headbutt, and Odd Egg hunts run from the CLI today.".into()
            }
            "library" => {
                "Every added game appears in the list below; open one for read-only Library details.".into()
            }
            "cartridge" => {
                "Use Cartridges on the right for a read-only GB Operator backup.".into()
            }
            "export" => {
                "Open any game below and choose More -> Export saved progress.".into()
            }
            _ => "Choose a tool from the menu.".into(),
        };
    }

    /// The cards on the screen, in order.
    fn shown(&self) -> Vec<&Entry> {
        self.entries
            .iter()
            .filter(|entry| self.copies_shown || !entry.copy)
            .collect()
    }

    fn toggle_copies(&mut self, selected: i32) -> i32 {
        if !self.idle() || self.reviewing.is_some() || self.history.is_some() || self.goal.is_some()
        {
            return selected;
        }
        let directory = self.at(selected).map(|e| e.directory.clone());
        self.copies_shown = !self.copies_shown;
        self.shown()
            .iter()
            .position(|e| Some(&e.directory) == directory.as_ref())
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(0)
    }

    fn at(&self, index: i32) -> Option<&Entry> {
        self.shown().get(usize::try_from(index).ok()?).copied()
    }

    fn begin(&mut self, sentence: &'static str) {
        self.busy = Some((sentence, Instant::now()));
        self.notice = None;
    }

    fn say(&mut self, text: impl Into<String>, warning: bool) {
        self.notice = Some((text.into(), warning));
    }

    /// The typed paths changed, so what was identified no longer applies.
    fn edited(&mut self) {
        self.checked = None;
        self.problem.clear();
    }

    fn idle(&self) -> bool {
        !self.loading && self.busy.is_none() && self.chosen.is_none()
    }

    fn use_folder(&mut self, path: String) -> Option<Job> {
        if !self.idle() {
            return None;
        }
        if self.reviewing.is_some() {
            self.folder_problem = "Finish reviewing the recovered save first.".into();
            return None;
        }
        self.folder_problem.clear();
        self.changing_folder = true;
        self.begin("Checking the library folder.");
        Some(Job::UseFolder(path))
    }

    fn show_library(&mut self, library: Library, now: SystemTime) {
        self.goal = None;
        self.history = None;
        self.balances = None;
        self.notebook = pokebrute::session::notebook::collect(&library);
        self.entries = entries(&library, now);
    }

    fn check(&mut self) -> Option<Job> {
        if !self.idle() {
            return None;
        }
        self.edited();
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        let home = home.as_deref().map(Path::new);
        let Some(rom) = typed_path(&self.rom, home) else {
            self.problem = "Name a game file first.".into();
            return None;
        };
        let save = typed_path(&self.save, home);
        self.begin("Checking the files.");
        Some(Job::Check(rom, save))
    }

    fn add(&mut self, play: bool) -> Option<Job> {
        if !self.idle() {
            return None;
        }
        let checked = self.checked.clone()?;
        self.begin("Copying the files into a new session.");
        Some(Job::Add(checked, play))
    }

    fn party_goal(&mut self, index: i32, action: &str, level: i32) -> Option<Job> {
        let entry = self.at(index)?;
        if !self.idle() || entry.kind != Kind::Ready {
            return None;
        }
        let directory = entry.directory.clone();
        if action == "close" {
            self.goal = None;
            self.history = None;
            return None;
        }
        if action == "history" {
            let (path, report) = self.goal.as_ref()?;
            if path != &directory {
                return None;
            }
            self.history = Some(GoalHistory {
                directory: directory.clone(),
                session_id: report.session_id.clone(),
                game_id: report.game_id.clone(),
                lines: Vec::new(),
                cursor: 0,
                before: None,
            });
            self.goal = None;
            self.begin("Reading goal history.");
            return Some(Job::History(directory, None));
        }
        if matches!(action, "earlier" | "later") {
            let history = self.history.as_mut().filter(|h| h.directory == directory)?;
            if action == "later" {
                history.cursor = history.cursor.saturating_sub(1);
            } else if history.cursor + 1 < history.lines.len() {
                history.cursor += 1;
            } else if let Some(before) = history.before {
                self.begin("Reading earlier goals.");
                return Some(Job::History(directory, Some(before)));
            }
            return None;
        }
        let expect = if action == "status" {
            None
        } else {
            let (path, report) = self.goal.as_ref()?;
            if path != &directory || !report.next.contains(&action) {
                return None;
            }
            Some(report.token.clone())
        };
        let level = if matches!(action, "start" | "retarget") {
            let level = u8::try_from(level).ok().filter(|n| (1..=100).contains(n))?;
            if action == "retarget" && self.goal.as_ref()?.1.last.as_ref()?.target == level {
                self.say("Choose a different target level.", true);
                return None;
            }
            Some(level)
        } else {
            None
        };
        self.begin("Checking saved party levels.");
        Some(Job::Goal(
            directory,
            goals::Request {
                action: action.into(),
                expect,
                level,
            },
        ))
    }

    fn open(&mut self, index: i32) -> Option<Job> {
        let entry = self.at(index)?;
        if !self.idle() || entry.kind != Kind::Ready {
            return None;
        }
        let directory = entry.directory.clone();
        self.begin("Opening the game.");
        Some(Job::CanOpen(directory))
    }

    fn accept(&mut self, index: i32) -> Option<Job> {
        let entry = self.at(index)?;
        let Kind::Recovered(passed_over) = &entry.kind else {
            return None;
        };
        if !self.idle() || self.reviewing.as_ref() != Some(&entry.directory) {
            return None;
        }
        let job = Job::Accept(entry.directory.clone(), passed_over.clone());
        self.begin("Recording that you accept this save.");
        Some(job)
    }

    fn read_cartridge(&mut self) -> Option<Job> {
        if !self.idle() || self.reader.is_err() {
            return None;
        }
        self.edited();
        self.begin("Reading the cartridge. Leave it in the reader.");
        Some(Job::ReadCartridge)
    }

    // Only reader discovery is independent of the selected folder.
    fn current(&self, generation: u64, event: &Event) -> bool {
        matches!(event, Event::Reader(_))
            || (generation == self.generation
                && self.changing_folder == matches!(event, Event::Folder(_)))
    }

    /// Take in what a job found. Returns the jobs that follow from it.
    fn apply(&mut self, event: Event, now: SystemTime) -> Vec<Job> {
        // Listing and looking for the reader run beside other work.
        if !matches!(event, Event::Listed(_) | Event::Reader(_)) {
            self.busy = None;
        }
        match event {
            Event::Budgets(path, result) => self.show_budgets(&path, result),
            Event::History(directory, result) => {
                let Some(history) = self.history.as_mut().filter(|h| h.directory == directory)
                else {
                    return vec![];
                };
                match result {
                    Ok(page) => {
                        if !history.append(page) {
                            self.history = None;
                            self.say("Goal history changed. Open the goal again.", true);
                        }
                    }
                    Err(error) => {
                        if history.lines.is_empty() {
                            self.history = None;
                        }
                        self.say(format!("Goal history unavailable. {error}"), true);
                    }
                }
            }
            Event::Goal(view, result) => {
                self.history = None;
                self.goal = None;
                let updated = entry(&view, now);
                let path = updated.directory.clone();
                let Some(row) = self.entries.iter_mut().find(|row| row.directory == path) else {
                    return vec![Job::List];
                };
                *row = updated;
                // Another client may have saved between the locked observation
                // and the library read. Never show controls for a different save.
                let latest = view.revisions.last();
                match result {
                    Ok(report)
                        if row.kind == Kind::Ready
                            && view.session_id.as_ref() == Some(&report.session_id)
                            && match latest {
                                None => report.current.revision == 0,
                                Some(r) => {
                                    r.problem.is_none()
                                        && r.sequence == report.current.revision
                                        && r.save_sha256.as_ref()
                                            == Some(&report.current.save_sha256)
                                }
                            } =>
                    {
                        self.goal = Some((path, report));
                    }
                    Ok(_) => self.say(
                        "Game changed. Reopen Level goal to review the latest save.",
                        true,
                    ),
                    Err(error) => self.say(format!("Party goal unavailable. {error}"), true),
                }
            }
            Event::Folder(result) => {
                self.changing_folder = false;
                match result {
                    Ok(library) => {
                        self.generation += 1;
                        self.root = PathBuf::from(&library.root);
                        self.copies_shown = false;
                        self.rom.clear();
                        self.save.clear();
                        self.edited();
                        self.show_library(library, now);
                    }
                    Err(error) => self.folder_problem = error,
                }
            }
            Event::Listed(Ok(library)) => {
                self.loading = false;
                self.show_library(library, now);
            }
            Event::Listed(Err(error)) => {
                self.loading = false;
                self.entries.clear();
                self.notebook = Default::default();
                self.say(format!("Your games could not be listed: {error}"), true);
            }
            Event::Reader(found) => self.reader = found,
            Event::Checked(Ok(checked)) => self.checked = Some(checked),
            Event::Checked(Err(error)) => self.problem = error,
            Event::Added { play, result } => match result {
                Ok(directory) => {
                    let title = self.checked.take().map(|checked| checked.title);
                    self.rom.clear();
                    self.save.clear();
                    if play {
                        self.chosen = Some(directory);
                    } else {
                        let title = title.unwrap_or_else(|| "The game".into());
                        self.say(
                            format!("{title} was added. Your own files were not changed."),
                            false,
                        );
                        return vec![Job::List];
                    }
                }
                Err(error) => self.problem = format!("Nothing was added: {error}"),
            },
            Event::CanOpen(directory, Ok(())) => self.chosen = Some(directory),
            Event::CanOpen(_, Err(error)) => {
                self.say(error, true);
                return vec![Job::List];
            }
            Event::Accepted(result) => {
                self.reviewing = None;
                self.folder_problem.clear();
                match result {
                    Ok(revision) => self.say(
                        format!(
                            "Accepted. The game continues from {}. Nothing was deleted.",
                            continues_from(revision)
                        ),
                        false,
                    ),
                    Err(error) => self.say(error, true),
                }
                return vec![Job::List];
            }
            Event::Read(Ok((rom, save))) => {
                self.rom = rom.display().to_string();
                self.save = save.display().to_string();
                self.say(
                    format!(
                        "The cartridge was read and copied to {}. Nothing was written to it.",
                        rom.parent().unwrap_or(&rom).display()
                    ),
                    false,
                );
                // Shown in the form like any other files, so the player sees
                // what was found before a session is made from it.
                self.busy = Some(("Checking the files.", Instant::now()));
                return vec![Job::Check(rom, Some(save))];
            }
            Event::Read(Err(error)) => self.say(error, true),
        }
        Vec::new()
    }

    fn busy_line(&self, now: Instant) -> String {
        match &self.busy {
            None => String::new(),
            Some((sentence, started)) => match now.duration_since(*started).as_secs() {
                0..2 => (*sentence).to_owned(),
                seconds => format!("{sentence} {seconds} s."),
            },
        }
    }
}

fn continues_from(revision: u64) -> String {
    match revision {
        0 => "the save the session started with".into(),
        revision => format!("saved revision {revision}"),
    }
}

/// A path as a person types or pastes it: quoted, with `~`, or as the
/// `file://` address a file manager copies.
fn typed_path(text: &str, home: Option<&Path>) -> Option<PathBuf> {
    let text = text.trim();
    let text = ['"', '\'']
        .iter()
        .find_map(|&quote| text.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(text);
    if text.is_empty() {
        return None;
    }
    if let Some(address) = text.strip_prefix("file://") {
        return Some(PathBuf::from(unescape(address)));
    }
    match (text.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => Some(home.join(rest)),
        _ => Some(PathBuf::from(text)),
    }
}

/// `%20` and the like, as they appear in a `file://` address.
fn unescape(address: &str) -> String {
    let bytes = address.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let code = address
            .get(index + 1..index + 3)
            .filter(|_| bytes[index] == b'%')
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        plain.push(code.unwrap_or(bytes[index]));
        index += if code.is_some() { 3 } else { 1 };
    }
    // A Windows address has a slash before its drive letter.
    let plain = String::from_utf8_lossy(&plain).into_owned();
    match plain.strip_prefix('/') {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.to_owned(),
        _ => plain,
    }
}

/// The cards for a library, most recently saved first. A game that was never
/// saved counts from when it was added.
fn entries(library: &Library, now: SystemTime) -> Vec<Entry> {
    let mut sessions: Vec<&SessionView> = library.sessions.iter().collect();
    let latest = |session: &SessionView| {
        session
            .revisions
            .iter()
            .filter_map(|revision| revision.written_unix)
            .chain(session.created_unix)
            .max()
    };
    // Games that cannot be opened go last, however recent.
    sessions.sort_by_key(|session| {
        (
            session.problem.is_some(),
            std::cmp::Reverse(latest(session)),
        )
    });
    sessions
        .into_iter()
        .map(|session| entry(session, now))
        .collect()
}

fn member_line(member: &Held) -> String {
    let shiny = if member.shiny == Some(true) {
        "Shiny "
    } else {
        ""
    };
    format!("{shiny}{} Lv {}", member.species, member.level)
}

fn entry(session: &SessionView, now: SystemTime) -> Entry {
    let directory = PathBuf::from(&session.directory);
    let newest = session
        .revisions
        .iter()
        .rev()
        .find(|revision| revision.problem.is_none());
    let holds = newest.or(session.imported.as_ref());
    let who: Vec<String> = holds
        .into_iter()
        .flat_map(|revision| {
            revision
                .player
                .clone()
                .into_iter()
                .chain(revision.location.as_deref().map(place))
        })
        .collect();
    let team: Vec<String> = holds
        .into_iter()
        .flat_map(|revision| {
            let gen3 = revision.gen3_party.iter().filter(|party| !party.is_empty());
            revision
                .party
                .iter()
                .map(member_line)
                .chain(gen3.map(|party| super::library::gen3_line(party)))
        })
        .collect();
    let when = match newest {
        Some(revision) => format!("Saved {}", age(revision.written_unix, now)),
        None if session.problem.is_some() => String::new(),
        None => format!(
            "Added {}{}. Not saved here yet.",
            age(session.created_unix, now),
            if session.imported.is_some() {
                " with your save"
            } else {
                " as a new game"
            }
        ),
    };
    let when_ja = match newest {
        Some(revision) => format!(
            "セーブ {}",
            session::library::age_ja(revision.written_unix, now)
        ),
        None if session.problem.is_some() => String::new(),
        None => format!(
            "{}に追加（{}） このセッションでは未セーブ",
            session::library::age_ja(session.created_unix, now),
            if session.imported.is_some() {
                "セーブを読み込み"
            } else {
                "新規"
            }
        ),
    };
    let (kind, note) = if let Some(problem) = &session.problem {
        (Kind::Broken, format!("Cannot be opened: {problem}"))
    } else if session.recovery.is_empty() {
        let damaged = holds.is_some_and(|revision| revision.damaged_slot);
        let note = if damaged {
            super::library::DAMAGED_SLOT
        } else {
            ""
        };
        (Kind::Ready, note.to_owned())
    } else {
        let reasons: Vec<String> = session
            .recovery
            .iter()
            .map(|skipped| {
                let number = skipped
                    .entry
                    .strip_prefix("revision-")
                    .and_then(|number| number.parse::<u64>().ok());
                match number {
                    Some(number) => format!("saved revision {number} does not read back"),
                    None => "a save was started and never finished".to_owned(),
                }
            })
            .collect();
        let opens_at = newest.map_or(0, |revision| revision.sequence);
        (
            Kind::Recovered(
                session
                    .recovery
                    .iter()
                    .map(|skipped| skipped.entry.clone())
                    .collect(),
            ),
            format!(
                "Something interrupted a save here: {}. The game would continue from {}.",
                reasons.join("; "),
                continues_from(opens_at)
            ),
        )
    };
    let folder = directory
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    Entry {
        session_id: session.session_id.clone(),
        game_id: session.game_id.clone(),
        stats: format!(
            "Saves {}   ·   Unfinished {}   ·   {}",
            session.revisions.len(),
            session.unfinished,
            session.dex.as_ref().map_or_else(
                || "Dex unavailable".to_owned(),
                |dex| format!(
                    "Dex {}/{} owned at revision {}",
                    dex.owned.len(),
                    dex.species_total,
                    dex.revision
                )
            )
        ),
        stats_ja: format!(
            "セーブ {}件   ·   未完了 {}件   ·   {}",
            session.revisions.len(),
            session.unfinished,
            session.dex.as_ref().map_or_else(
                || "図鑑不明".into(),
                |dex| format!(
                    "図鑑 {}/{} 種（記録 {}）",
                    dex.owned.len(),
                    dex.species_total,
                    dex.revision
                )
            )
        ),
        team_ja: team
            .iter()
            .map(|line| line.replacen("Shiny ", "色違い ", 1))
            .collect::<Vec<_>>()
            .join("、"),
        when_ja,
        title: session.game.clone().unwrap_or(folder),
        player: who.join("  \u{b7}  "),
        team: team.join(", "),
        when,
        note,
        kind,
        reasons: session
            .recovery
            .iter()
            .filter(|skipped| skipped.entry.starts_with("revision-"))
            .map(|skipped| format!(" {}: {}.", skipped.entry, skipped.reason))
            .collect(),
        copy: session.parent_session_id.is_some(),
        directory,
    }
}

/// Identify the files without creating anything.
fn check(rom_path: &Path, save_path: Option<&Path>) -> Result<Checked> {
    let rom = game::read_bounded(rom_path, game::MAX_ROM_SIZE, "game file")?;
    let game = Game::identify(&rom)?;
    let save_line = match save_path {
        None => "No save: this starts a new game.".to_owned(),
        Some(path) => {
            let bytes = game::read_bounded(path, game::MAX_IMPORTED_SAVE, "save file")?;
            let (who, team) = game::cartridge_sram(&bytes)
                .and_then(|save| {
                    let summary = game.inspect_save(save)?;
                    if game.gen3() {
                        let party = summary.gen3_party.unwrap_or_default();
                        let team = (!party.is_empty()).then(|| super::library::gen3_line(&party));
                        return Ok((Vec::new(), Vec::from_iter(team)));
                    }
                    let held = game.collection(save)?;
                    let team: Vec<String> = held
                        .held
                        .iter()
                        .filter(|member| member.place == Place::Party)
                        .map(member_line)
                        .collect();
                    let who: Vec<String> = held
                        .player
                        .into_iter()
                        .chain(held.location.as_deref().map(place))
                        .collect();
                    Ok((who, team))
                })
                .map_err(|error| {
                    format!(
                        "This is {}, but the save does not belong to it or is damaged: {error}. Clear the save file to start a new game.",
                        game.name()
                    )
                })?;
            let damaged =
                game::cartridge_sram(&bytes).is_ok_and(|save| game::gen3::damaged_slot(game, save));
            let other = game::cartridge_sram(&bytes)
                .ok()
                .and_then(|save| game::other_version(game, save));
            format!(
                "Save: {}. {}.{}{}",
                if who.is_empty() {
                    "read".to_owned()
                } else {
                    who.join(", ")
                },
                if team.is_empty() {
                    "No Pokémon in the party".to_owned()
                } else {
                    team.join(", ")
                },
                if damaged {
                    format!(" {}", super::library::DAMAGED_SLOT)
                } else {
                    String::new()
                },
                other.map(|text| format!(" {text}")).unwrap_or_default()
            )
        }
    };
    Ok(Checked {
        rom: rom_path.into(),
        save: save_path.map(Path::to_owned),
        title: game.name().into(),
        save_line,
        abilities: game.capabilities().to_vec(),
    })
}

/// Whether the session can be opened now. This takes the writer lock and
/// gives it back, so the reason appears on this screen instead of in a
/// window that stops as it starts.
fn can_open(directory: &Path) -> Result<()> {
    open_here(directory).map(|_| ())
}

fn open_here(directory: &Path) -> Result<Session> {
    match Session::open(directory) {
        Ok(session) => Ok(session),
        Err(error) if error.to_string().contains("already owned") => Err(
            "This game is open in another window or a search is using it. Close that first.".into(),
        ),
        Err(error) => Err(format!("This game cannot be opened: {error}").into()),
    }
}

/// Accept the recovery the player was shown. If the session now holds
/// anything else, accept nothing, so that no entry is accepted unseen.
fn accept(directory: &Path, shown: &[String]) -> Result<u64> {
    let mut session = open_here(directory)?;
    let found: std::collections::BTreeSet<&str> = session
        .recovery_entries()
        .iter()
        .map(|skipped| skipped.entry.as_str())
        .collect();
    if found != shown.iter().map(String::as_str).collect() {
        return Err("This game's saves changed since they were listed, so nothing was accepted. Look at its card again.".into());
    }
    session.acknowledge_recovery_on_disk()?;
    Ok(session.revision())
}

/// Why this cartridge cannot become a session, before the time a full read
/// takes. The reader names the platform and the sizes at once; which game it
/// is shows only in the whole ROM.
fn cartridge_refusal(cartridge: &Cartridge) -> Result<()> {
    match (
        cartridge.platform,
        cartridge.rom_size >> 20,
        cartridge.save_size,
    ) {
        ("gb", 1 | 2, 0x8000) | ("gba", 16, 0x2_0000) => return Ok(()),
        _ => {}
    }
    Err(format!(
        "No supported game has this cartridge's sizes: the reader reports {} KiB of game and {} KiB of save. If it should be supported, clean its contacts and put it in again.",
        cartridge.rom_size / 1024,
        cartridge.save_size / 1024
    )
    .into())
}

fn read_cartridge(root: &Path) -> Result<(PathBuf, PathBuf)> {
    let folder = root.join(CARTRIDGES);
    session::durable::create_dir_all(&folder)?;
    let seconds = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let out = folder.join(format!("cartridge-{seconds}-{}", std::process::id()));
    if let Err(error) = crate::dump_cartridge(&out, &BTreeMap::new(), cartridge_refusal) {
        // Leaves no empty folder behind. One that holds a dump stays.
        let _ = std::fs::remove_dir(&folder);
        return Err(error);
    }
    let game = ["game.gb", "game.gba"]
        .map(|name| out.join(name))
        .into_iter()
        .find(|path| path.is_file())
        .ok_or("The cartridge dump holds no game file")?;
    Ok((game, out.join("save.sav")))
}

/// Only an explicit folder change can create a folder here. Never create
/// missing ancestors or move sessions out of the previous library.
fn use_folder(input: &str) -> Result<Library> {
    let root = Path::new(input.trim());
    if !root.is_absolute() {
        return Err("Enter the full path to a folder.".into());
    }
    if !root.try_exists()? {
        std::fs::create_dir(root).map_err(|error| {
            format!("Cannot create the folder. Check its parent folder and permissions. {error}")
        })?;
    }
    if !root.is_dir() {
        return Err("Choose a folder instead of a file.".into());
    }
    library::list(root)
}

fn work(job: Job, root: &Path) -> Event {
    fn text<T>(result: Result<T>) -> std::result::Result<T, String> {
        result.map_err(|error| error.to_string())
    }
    match job {
        Job::Budgets(path, after) => {
            let result = text(session::allowance::list(&path, after.as_deref()));
            Event::Budgets(path, result)
        }
        Job::History(path, before) => {
            let result = text(goals::history(&path, before));
            Event::History(path, result)
        }
        Job::Goal(path, request) => {
            let result = text(goals::run(&path, request).map(Box::new));
            Event::Goal(Box::new(library::session(&path)), result)
        }
        Job::UseFolder(path) => Event::Folder(text(use_folder(&path))),
        // The default folder appears with the first game.
        Job::List if !root.exists() => Event::Listed(Ok(Library {
            schema_version: library::SCHEMA_VERSION,
            root: root.display().to_string(),
            sessions: Vec::new(),
        })),
        Job::List => Event::Listed(text(library::list(root))),
        Job::FindReader => Event::Reader(text(crate::cart_reader_attached())),
        Job::Check(rom, save) => Event::Checked(text(check(&rom, save.as_deref()))),
        Job::Add(checked, play) => Event::Added {
            play,
            result: text(session::prepare(
                &checked.rom,
                checked.save.as_deref(),
                root,
            )),
        },
        Job::CanOpen(directory) => {
            let result = text(can_open(&directory));
            Event::CanOpen(directory, result)
        }
        Job::Accept(directory, shown) => Event::Accepted(text(accept(&directory, &shown))),
        Job::ReadCartridge => Event::Read(text(read_cartridge(root))),
    }
}

type Completion = (u64, Event);

fn spawn(job: Job, model: &mut Model, events: &Sender<Completion>) {
    if job == Job::List {
        model.loading = true;
    }
    let (root, generation, events) = (model.root.clone(), model.generation, events.clone());
    thread::spawn(move || {
        // A closed screen no longer listens, which is fine.
        let _ = events.send((generation, work(job, &root)));
    });
}

/// Put the model on the screen. Only cards that changed are replaced, so
/// keyboard focus stays on the button that has it.
fn goal_text(report: &goals::Report) -> String {
    let levels = report
        .current
        .party
        .iter()
        .map(|m| {
            if m.egg {
                "egg".into()
            } else {
                m.level.to_string()
            }
        })
        .collect::<Vec<_>>();
    let party = if levels.is_empty() {
        "No saved party".into()
    } else {
        format!("Saved levels: {}", levels.join(", "))
    };
    let title = report.last.as_ref().map_or_else(
        || "Level goal".to_string(),
        |r| {
            format!(
                "{:?} at level {} (save {})",
                r.state, r.target, r.observed.revision
            )
        },
    );
    let change = if report.changed_since_receipt {
        "Save changed. Review before continuing. "
    } else {
        ""
    };
    let limit = match report.next {
        [] => " Journal full.",
        ["cancel"] => " Final entry reserved for cancellation.",
        _ => "",
    };
    let progress = report.progress().map_or_else(String::new, |p| {
        if p.eligible == 0 {
            return "No eligible members. ".into();
        }
        let mut text = format!("{}/{} at target. ", p.at_goal, p.eligible);
        if let Some(slot) = p.pending_slots.first() {
            text.push_str(&format!(
                "{} levels left. Lowest in slot {slot}. ",
                p.remaining_levels
            ));
        }
        if !p.slot_changes.is_empty() {
            text.push_str(&format!(
                "Changed slots: {}. ",
                p.slot_changes
                    .iter()
                    .map(|c| c.slot.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        text
    });
    format!(
        "{title} | {party}. {change}{progress}Tracks all current non-eggs. No automatic training.{limit}"
    )
}

fn milestone_ja(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "published" => ("最初の一歩", "セーブデータを１つ記録する。"),
        "changed_save" => (
            "物語の続き",
            "同じセッションで内容の異なるセーブを２つ記録する。",
        ),
        "level_25" => ("一人前", "手持ちにレベル25以上の仲間がいる。"),
        "full_party" => ("満員御礼", "タマゴを除いて手持ちを６匹にする。"),
        "six_species" => ("個性豊か", "手持ちに６種類の仲間をそろえる。"),
        "pikachu" => ("高電圧", "手持ちにピカチュウがいる。"),
        "eevee" => ("進化の可能性", "手持ちにイーブイがいる。"),
        "magikarp_20" => ("まだまだはねる", "手持ちにレベル20以上のコイキングがいる。"),
        "level_50" => ("折り返し地点", "手持ちにレベル50以上の仲間がいる。"),
        "veteran_party" => ("歴戦の仲間", "手持ち６匹全員のレベルを50以上にする。"),
        "kanto_starters" => (
            "カントーの御三家",
            "フシギダネ、ヒトカゲ、ゼニガメを同時に手持ちに入れる。",
        ),
        "shiny" => ("二度見", "手持ちに色違いの仲間がいる。"),
        "max_stats" => ("最高の個体値", "手持ちにすべての個体値が最大の仲間がいる。"),
        "level_100" => ("頂点へ", "手持ちにレベル100の仲間がいる。"),
        "two_games" => ("旅慣れた人", "２種類のゲームでセーブを記録する。"),
        "three_generations" => (
            "時を超えて",
            "第１世代から第３世代まですべての世代でセーブを記録する。",
        ),
        _ => return None,
    })
}

fn render(app: &StartWindow, model: &Model, shown: &VecModel<GameCard>) {
    let games = model.shown();
    let first = games.iter().position(|entry| entry.kind == Kind::Ready);
    app.set_first_crystal(
        games
            .iter()
            .position(|entry| {
                entry.kind == Kind::Ready && entry.game_id.as_deref() == Some(Game::Crystal.id())
            })
            .map_or(-1, |n| n as i32),
    );
    let budgets = model
        .balances
        .as_ref()
        .and_then(|v| games.iter().position(|row| v.matches(row)).map(|i| (i, v)));
    app.set_budget_row(budgets.map_or(-1, |(i, _)| i as i32));
    app.set_budget_text(budgets.map_or("", |(_, v)| v.text()).into());
    app.set_budget_text_ja(budgets.map_or("", |(_, v)| v.text_ja()).into());
    app.set_budget_back(budgets.is_some_and(|(_, v)| v.back()));
    app.set_budget_forward(budgets.is_some_and(|(_, v)| v.forward()));
    let cards: Vec<GameCard> = games
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let reviewing = model.reviewing.as_ref() == Some(&entry.directory);
            let mut note = entry.note.clone();
            if reviewing {
                note.push_str(&entry.reasons);
                note.push_str(" Accepting records that you have seen this. Nothing is deleted, and your save is not changed.");
            }
            let goal=model.goal.as_ref().filter(|(p,_)| p==&entry.directory).map(|(_,r)|r.as_ref());
            let history = model.history.as_ref().filter(|h| h.directory == entry.directory);
            GameCard {
                crystal: entry.game_id.as_deref() == Some(Game::Crystal.id()),
                goal_text:history.map(|h| if h.lines.is_empty() && model.busy.is_some() { "Reading goal history.".to_string() } else { h.text().to_owned() }).or_else(||goal.map(goal_text)).unwrap_or_default().into(),
                can_cancel: goal.is_some_and(|r|r.next.contains(&"cancel")),
                can_retarget:goal.is_some_and(|r|r.next.contains(&"retarget")),
                can_start:goal.is_some_and(|r|r.next.contains(&"start")),
                can_check:goal.is_some_and(|r|r.next.contains(&"check")),
                can_resume:goal.is_some_and(|r|r.next.contains(&"resume")),
                title: entry.title.as_str().into(),
                player: entry.player.as_str().into(),
                stats: entry.stats.as_str().into(),
                stats_ja: entry.stats_ja.as_str().into(),
                team_ja: entry.team_ja.as_str().into(),
                when_ja: entry.when_ja.as_str().into(),
                team: entry.team.as_str().into(),
                when: entry.when.as_str().into(),
                note: note.into(),
                kind: match entry.kind {
                    Kind::Ready => 0,
                    Kind::Broken => 1,
                    Kind::Recovered(_) => 2,
                },
                primary: first == Some(index),
                reviewing,
            }
        })
        .collect();
    let goal_row = cards
        .iter()
        .position(|card| !card.goal_text.is_empty())
        .map_or(-1, |i| i as i32);
    app.set_history_open(model.history.is_some());
    app.set_history_earlier(model.history.as_ref().is_some_and(GoalHistory::earlier));
    app.set_history_later(model.history.as_ref().is_some_and(|h| h.cursor > 0));
    let goal_changed = usize::try_from(goal_row)
        .is_ok_and(|index| shown.row_data(index).as_ref() != cards.get(index));
    if app.get_goal_row() != goal_row || goal_changed {
        if goal_row >= 0 {
            app.set_selected_game(goal_row);
        }
        app.set_goal_row(goal_row);
        app.set_goal_cursor(0);
        app.set_goal_pending("".into());
        app.set_goal_target(
            model
                .goal
                .as_ref()
                .and_then(|(_, r)| r.last.as_ref())
                .map_or(10, |receipt| i32::from(receipt.target)),
        );
    }
    if shown.row_count() == cards.len() {
        for (row, card) in cards.into_iter().enumerate() {
            if shown.row_data(row).as_ref() != Some(&card) {
                shown.set_row_data(row, card);
            }
        }
    } else {
        shown.set_vec(cards);
    }
    let book = &model.notebook;
    app.set_guide_level(book.level);
    app.set_guide_xp(book.xp);
    app.set_guide_title(book.title.into());
    let current = app.get_achievements();
    if current.row_count() != book.entries.len()
        || book.entries.iter().enumerate().any(|(i, item)| {
            current
                .row_data(i)
                .is_none_or(|row| row.earned != item.earned)
        })
    {
        // Pack each filter before splitting into columns. Filtering a paired
        // row leaves gaps when only one of its achievements matches.
        let rows = book
            .entries
            .iter()
            .map(|item| {
                let (name_ja, detail_ja) =
                    milestone_ja(item.id).unwrap_or((item.name, item.detail));
                super::view::AchievementRow {
                    name: item.name.into(),
                    detail: item.detail.into(),
                    name_ja: name_ja.into(),
                    detail_ja: detail_ja.into(),
                    earned: item.earned,
                }
            })
            .collect::<Vec<_>>();
        let (earned, open): (Vec<_>, Vec<_>) = rows.iter().cloned().partition(|row| row.earned);
        app.set_achievements(ModelRc::new(VecModel::from(rows)));
        app.set_earned_milestones(ModelRc::new(VecModel::from(earned)));
        app.set_open_milestones(ModelRc::new(VecModel::from(open)));
    }
    app.set_loading(model.loading);
    app.set_library_empty(model.entries.is_empty() && !model.loading);
    let copies = model.entries.iter().filter(|entry| entry.copy).count();
    app.set_copies(i32::try_from(copies).unwrap_or(i32::MAX));
    app.set_copies_shown(model.copies_shown);
    app.set_folder_line(model.root.display().to_string().into());
    app.set_folder_problem(model.folder_problem.as_str().into());
    app.set_changing_folder(model.changing_folder);
    let (notice, warning) = model.notice.clone().unwrap_or_default();
    app.set_notice(notice.into());
    app.set_notice_warning(warning);
    app.set_busy(model.busy_line(Instant::now()).into());
    app.set_add_problem(model.problem.as_str().into());
    let found = model.checked.as_ref();
    let abilities = found.map_or(0, |checked| checked.abilities.len());
    app.set_found_save(found.map_or("", |checked| &checked.save_line).into());
    if app.get_found_title() != found.map_or("", |checked| &checked.title) || abilities == 0 {
        app.set_found_title(found.map_or("", |checked| &checked.title).into());
        app.set_found_abilities(ModelRc::new(VecModel::from(found.map_or_else(
            Vec::new,
            |checked| {
                checked
                    .abilities
                    .iter()
                    .map(|ability| Ability {
                        name: capital(ability.name).into(),
                        note: ability.note.into(),
                        available: ability.available,
                    })
                    .collect()
            },
        ))));
    }
    app.set_reader_found(model.reader.is_ok());
    app.set_tools_open(model.tools_open);
    app.set_lets_play_goal(model.lets_play_goal);
    app.set_lets_play_value(model.lets_play_value);
    app.set_tools_notice(model.tools_notice.as_str().into());
    app.set_reader_line_ja(match &model.reader {
        Ok(()) => "GB Operator が接続されています。ゲームとセーブをコピーします。カートリッジへの書き込みは行いません。".into(),
        Err(reason) => match reason.as_str() {
            "" => "GB Operator を探しています。".into(),
            "No reader connected" | "No GB Operator found. Plug it in, or name its port with --port." => "リーダーが見つかりません。GB Operator を接続してください。".into(),
            "More than one GB Operator found; name one with --port." => "GB Operator が複数接続されています。１台だけ接続してください。".into(),
            "The cartridge reader works on Linux and macOS for now." => "カートリッジの読み取りは現在 Linux と macOS のみ対応しています。".into(),
            _ => reason.as_str().into(),
        }
    });
    app.set_reader_line(match &model.reader {
        Ok(()) => READER_LINE.into(),
        Err(reason) if reason.is_empty() => "Looking for a GB Operator.".into(),
        Err(reason) => reason.replace(", or name its port with --port", "").into(),
    });
}

fn capital(name: &str) -> String {
    let mut letters = name.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

pub(super) fn saved_theme(settings: &Preferences, dark: bool) -> ThemeKind {
    ThemeKind::ALL
        .into_iter()
        .find(|kind| kind.name() == settings.theme)
        .unwrap_or(ThemeKind::System(false))
        .resolve(dark)
        .personalized(&settings.palettes)
}

fn current_preferences(app: &StartWindow, model: &Model) -> Preferences {
    Preferences {
        import_folder: app.get_import_folder().into(),
        pad_profile: app.get_pad_profile(),
        japanese: app.get_japanese(),
        style: app.get_art_style(),
        plain_backdrop: app.get_plain_backdrop(),
        palettes: model.palettes,
        theme: app.get_theme_name().into(),
        show_brute: app.get_guide_visible(),
        buddy_name: app.get_buddy_name().into(),
        custom: model.custom.clone(),
        avatar: app.get_avatar(),
        still_portraits: app.get_still_portraits(),
    }
}

// Require a neutral poll between menu actions. A held button from play
// or a change of window focus must never choose a game.
fn menu_step(keys: u16, armed: &mut bool, focused: bool) -> Option<i32> {
    use super::gamepad::*;
    let ready = *armed;
    *armed = focused && keys == 0;
    if !ready || !focused {
        return None;
    }
    match keys {
        A => Some(0),
        START => Some(4),
        SELECT => Some(5),
        B => Some(2),
        DOWN => Some(1),
        UP => Some(-1),
        LEFT => Some(-3),
        RIGHT => Some(3),
        _ => None,
    }
}

pub(super) struct Launch {
    pub directory: PathBuf,
    pub preferences: Preferences,
    pub episode_menu: bool,
}

/// Show the screen until the player opens a game or closes it.
pub(super) fn choose(
    root: &Path,
    settings: Preferences,
    fullscreen: bool,
) -> Result<Option<Launch>> {
    let app = StartWindow::new()?;
    app.set_fullscreen_display(fullscreen);
    if fullscreen {
        app.window().set_fullscreen(true);
    }
    super::browser::connect(&app);
    app.set_import_folder(settings.import_folder.as_str().into());
    app.set_pad_profile(settings.pad_profile);
    app.set_japanese(settings.japanese);
    app.set_art_style(settings.style);
    app.set_plain_backdrop(settings.plain_backdrop);
    app.set_profiles(ModelRc::new(VecModel::from(
        super::gamepad::PROFILES
            .map(slint::SharedString::from)
            .to_vec(),
    )));
    app.set_guide_visible(settings.show_brute);
    app.set_buddy_name(settings.buddy_name.as_str().into());
    app.set_name_input(app.get_buddy_name());
    app.set_avatar(settings.avatar);
    app.set_still_portraits(settings.still_portraits);
    super::portraits(app.global::<super::view::Cast>(), &settings)?;
    app.set_has_custom(settings.custom.is_some());
    app.set_reactions(ModelRc::new(VecModel::from(
        super::acting::NAMES.map(slint::SharedString::from).to_vec(),
    )));
    let weak = app.as_weak();
    app.on_edit_name(move |name| {
        if let Some(app) = weak.upgrade() {
            app.set_name_valid(preferences::valid_name(name.as_str()));
        }
    });
    let (sender, events) = channel();
    let model = Rc::new(RefCell::new(Model::new(root)));
    model.borrow_mut().theme = saved_theme(&settings, app.get_system_dark());
    model.borrow_mut().palettes = settings.palettes;
    model.borrow_mut().custom = settings.custom;
    theme::apply_start(&app, model.borrow().theme);
    let shown = Rc::new(VecModel::default());
    app.set_games(ModelRc::from(Rc::clone(&shown)));
    connect(&app, &model, &shown, &sender);
    spawn(Job::List, &mut model.borrow_mut(), &sender);
    spawn(Job::FindReader, &mut model.borrow_mut(), &sender);
    render(&app, &model.borrow(), &shown);
    let timer = Timer::default();
    {
        let weak = app.as_weak();
        let model = Rc::clone(&model);
        let mut pads = super::gamepad::Pads::new();
        let mut armed = false;
        timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
            if let Some(app) = weak.upgrade() {
                tick(&app, &model, &shown, &events, &sender);
                if pads.profile != app.get_pad_profile() {
                    pads.profile = app.get_pad_profile();
                    armed = false;
                }
                let (keys, connected) = pads.poll();
                let hint = match (app.get_japanese(), pads.hint) {
                    (true, "Cross Select   Circle Back") => "× 決定   ○ 戻る",
                    (true, "South Select   West Back") => "下 決定   左 戻る",
                    (true, "A Select   B Back") => "A 決定   B 戻る",
                    _ => pads.hint,
                };
                if app.get_pad_hint().as_str() != hint {
                    app.set_pad_hint(hint.into());
                }
                let aux = match pads.layout {
                    2 | 4 => "View",
                    3 => "Create",
                    5 => "Back",
                    _ => "Select",
                };
                if app.get_pad_aux().as_str() != aux {
                    app.set_pad_aux(aux.into());
                }
                app.set_pad_count(connected as i32);
                app.set_pad_keys(i32::from(keys));
                if let Some(step) = menu_step(
                    keys,
                    &mut armed,
                    connected == 1
                        && !super::gamepad::GamepadBackend::blocked(&pads)
                        && app.get_menu_focus(),
                ) {
                    app.invoke_navigate(step);
                }
            }
        });
    }
    let result = app.run();
    drop(timer);
    // Let an explicit save finish if the player closes the window immediately.
    let writer = model.borrow_mut().preference_writer.take();
    if let Some(writer) = writer {
        writer
            .join()
            .map_err(|_| "Settings writer stopped unexpectedly.")?;
    }
    result?;
    let model = model.borrow();
    super::set_lets_play_prefs(model.lets_play_goal, model.lets_play_value);
    Ok(model.chosen.clone().map(|directory| Launch {
        directory,
        preferences: current_preferences(&app, &model),
        episode_menu: app.get_watch_library(),
    }))
}

fn tick(
    app: &StartWindow,
    model: &RefCell<Model>,
    shown: &VecModel<GameCard>,
    events: &Receiver<Completion>,
    sender: &Sender<Completion>,
) {
    let mut model = model.borrow_mut();
    let mut changed = model.busy.is_some();
    while let Ok((generation, event)) = events.try_recv() {
        if !model.current(generation, &event) {
            continue;
        }
        changed = true;
        let form = (model.rom.clone(), model.save.clone());
        let jobs = model.apply(event, SystemTime::now());
        if form != (model.rom.clone(), model.save.clone()) {
            app.set_rom_path(model.rom.as_str().into());
            app.set_save_path(model.save.as_str().into());
        }
        for job in jobs {
            spawn(job, &mut model, sender);
        }
    }
    if changed {
        render(app, &model, shown);
    }
    if model.chosen.is_some() {
        let _ = app.hide();
    }
}

/// Changes the model for a button and returns the work that starts. The
/// number is the card the button is on, where there is one.
type Action = dyn Fn(&StartWindow, &mut Model, i32) -> Vec<Job>;

/// Wire the window's callbacks to the model.
fn connect(
    app: &StartWindow,
    model: &Rc<RefCell<Model>>,
    shown: &Rc<VecModel<GameCard>>,
    sender: &Sender<Completion>,
) {
    // Every action changes the model, may start jobs, and redraws.
    let act = |action: Box<Action>| {
        let (weak, model) = (app.as_weak(), Rc::clone(model));
        let (shown, sender) = (Rc::clone(shown), sender.clone());
        move |index: i32| {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let mut model = model.borrow_mut();
            if model.changing_folder || model.chosen.is_some() {
                return;
            }
            for job in action(&app, &mut model, index) {
                spawn(job, &mut model, &sender);
            }
            render(&app, &model, &shown);
        }
    };
    {
        let (weak, model) = (app.as_weak(), Rc::clone(model));
        let (shown, sender) = (Rc::clone(shown), sender.clone());
        app.on_use_folder(move |path| {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let mut model = model.borrow_mut();
            if let Some(job) = model.use_folder(path.into()) {
                spawn(job, &mut model, &sender);
            }
            render(&app, &model, &shown);
        });
    }
    let one = |job: Option<Job>| job.into_iter().collect::<Vec<_>>();
    {
        let (weak, model) = (app.as_weak(), Rc::clone(model));
        let (shown, sender) = (Rc::clone(shown), sender.clone());
        app.on_goal_action(move |index, action, level| {
            let Some(app) = weak.upgrade() else { return };
            let mut model = model.borrow_mut();
            if let Some(job) = model.party_goal(index, action.as_str(), level) {
                spawn(job, &mut model, &sender);
            }
            render(&app, &model, &shown);
        });
    }
    {
        let (weak, model) = (app.as_weak(), Rc::clone(model));
        let (shown, sender) = (Rc::clone(shown), sender.clone());
        app.on_budget_action(move |index, step| {
            let Some(app) = weak.upgrade() else { return };
            let mut model = model.borrow_mut();
            if let Some(job) = model.budget_step(index, step) {
                spawn(job, &mut model, &sender);
            }
            render(&app, &model, &shown);
        });
    }
    app.on_open_game(act(Box::new(move |_, model, index| one(model.open(index)))));
    app.on_accept_game(act(Box::new(move |_, model, index| {
        one(model.accept(index))
    })));
    app.on_review_game(act(Box::new(|_, model, index| {
        if model.idle() {
            model.reviewing = model.at(index).map(|entry| entry.directory.clone());
        }
        Vec::new()
    })));
    let leave = act(Box::new(|_, model, _| {
        model.reviewing = None;
        model.folder_problem.clear();
        Vec::new()
    }));
    app.on_leave_review(move || leave(0));
    let copies = act(Box::new(|app, model, _| {
        app.set_selected_game(model.toggle_copies(app.get_selected_game()));
        Vec::new()
    }));
    app.on_toggle_copies(move || copies(0));
    let refresh = act(Box::new(|_, model, _| {
        if !model.idle() || model.reviewing.is_some() {
            return Vec::new();
        }
        model.notice = None;
        vec![Job::List, Job::FindReader]
    }));
    app.on_refresh(move || refresh(0));
    let edited = act(Box::new(|app, model, _| {
        model.rom = app.get_rom_path().into();
        model.save = app.get_save_path().into();
        model.edited();
        Vec::new()
    }));
    app.on_paths_edited(move || edited(0));
    let check = act(Box::new(move |app, model, _| {
        model.rom = app.get_rom_path().into();
        model.save = app.get_save_path().into();
        one(model.check())
    }));
    app.on_check_files(move || check(0));
    let add = act(Box::new(move |_, model, play| one(model.add(play == 1))));
    app.on_add_game(move |play| add(i32::from(play)));
    let cartridge = act(Box::new(move |_, model, _| one(model.read_cartridge())));
    app.on_read_cartridge(move || cartridge(0));
    {
        let (weak, model) = (app.as_weak(), Rc::clone(model));
        app.on_save_preferences(move || {
            let Some(app) = weak.upgrade() else {
                return;
            };
            if app.get_saving_preferences() {
                return;
            }
            let name = app.get_name_input();
            if !preferences::valid_name(name.as_str()) {
                return;
            }
            app.set_buddy_name(name);
            let settings = current_preferences(&app, &model.borrow());
            app.set_saving_preferences(true);
            app.set_preference_notice(
                if app.get_japanese() {
                    "設定を保存中…"
                } else {
                    "Saving settings..."
                }
                .into(),
            );
            let window = app.as_weak();
            let writer = thread::Builder::new().spawn(move || {
                let result = preferences::save(&settings);
                let _ = window.upgrade_in_event_loop(move |app| {
                    app.set_saving_preferences(false);
                    app.set_preference_notice(match result {
                        Ok(()) if app.get_japanese() => "設定を保存しました。".into(),
                        Ok(()) => "Settings saved.".into(),
                        Err(error) => error.into(),
                    });
                });
            });
            match writer {
                Ok(writer) => model.borrow_mut().preference_writer = Some(writer),
                Err(error) => {
                    app.set_saving_preferences(false);
                    app.set_preference_notice(format!("Could not save settings: {error}").into());
                }
            }
        });
    }
    app.on_select_theme(act(Box::new(|app, model, index| {
        if !app.get_saving_preferences()
            && let Some(theme) = ThemeKind::from_index(index, app.get_system_dark())
        {
            app.set_preference_notice("".into());
            let theme = theme.personalized(&model.palettes);
            model.theme = theme;
            theme::apply_start(app, theme);
        }
        Vec::new()
    })));
    app.on_copy_palette({
        let window = app.as_weak();
        let model = Rc::clone(model);
        move || {
            if let Some(app) = window.upgrade() {
                let palette = model.borrow().theme.palette();
                let code =
                    |c: slint::Color| format!("#{:06X}", c.as_argb_encoded() & 0xffffff).into();
                app.set_draft_bg(code(palette.background));
                app.set_draft_panel(code(palette.surface));
                app.set_draft_text(code(palette.text));
                app.set_draft_accent(code(palette.accent));
                app.set_draft_error("".into());
            }
        }
    });
    app.on_apply_palette(act(Box::new(|app, model, slot| {
        if app.get_saving_preferences() {
            return vec![];
        }
        let Ok(i) = usize::try_from(slot) else {
            return vec![];
        };
        let Some(target) = model.palettes.get_mut(i) else {
            return vec![];
        };
        match theme::Swatches::parse([
            app.get_draft_bg().as_str(),
            app.get_draft_panel().as_str(),
            app.get_draft_text().as_str(),
            app.get_draft_accent().as_str(),
        ]) {
            Ok(colors) => {
                *target = colors;
                model.theme = ThemeKind::Personal(i, colors);
                theme::apply_start(app, model.theme);
                app.set_draft_error("".into());
                app.set_look_page(4);
                app.set_look_cursor(slot);
                app.set_preference_notice(
                    if app.get_japanese() {
                        "今回のみ適用しました。次回も使うには外観を保存してください。"
                    } else {
                        "Applied for this launch. Save appearance to keep the palette."
                    }
                    .into(),
                );
            }
            Err(problem) => app.set_draft_error(problem.into()),
        }
        Vec::new()
    })));
    let toggle_tools = act(Box::new(|_, model, _| {
        model.tools_open = !model.tools_open;
        Vec::new()
    }));
    app.on_toggle_tools(move || toggle_tools(0));
    let set_goal = act(Box::new(|_, model, goal| {
        model.lets_play_goal = goal.clamp(0, 1);
        super::set_lets_play_prefs(model.lets_play_goal, model.lets_play_value);
        Vec::new()
    }));
    app.on_set_lets_play_goal(set_goal);
    let set_value = act(Box::new(|_, model, value| {
        model.lets_play_value = value.clamp(0, 2);
        super::set_lets_play_prefs(model.lets_play_goal, model.lets_play_value);
        Vec::new()
    }));
    app.on_set_lets_play_value(set_value);
    {
        let (weak, model) = (app.as_weak(), Rc::clone(model));
        let shown = Rc::clone(shown);
        app.on_open_tool(move |tool| {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let mut model = model.borrow_mut();
            model.handle_open_tool(&tool, app.get_japanese());
            render(&app, &model, &shown);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pokebrute::session::{
        Skipped,
        library::{RevisionView, SCHEMA_VERSION},
    };
    use std::time::UNIX_EPOCH;

    const NOW: u64 = 10_000_000;

    fn now() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(NOW)
    }

    fn revision(sequence: u64, hours_ago: u64) -> RevisionView {
        RevisionView {
            sequence,
            written_unix: Some(NOW - hours_ago * 3600),
            save_sha256: None,
            player: Some("GOLD".into()),
            location: Some("ROUTE_29".into()),
            party: vec![Held {
                dex: 155,
                species: "Cyndaquil".into(),
                level: 8,
                dvs: game::Dvs::from_packed([0xaa, 0xaa]),
                shiny: Some(true),
                place: Place::Party,
            }],
            gen3_party: None,
            damaged_slot: false,
            problem: None,
        }
    }

    fn view(name: &str, added_hours_ago: u64) -> SessionView {
        SessionView {
            directory: format!("games/{name}"),
            session_id: Some(name.into()),
            game_id: Some("crystal-en-1.1".into()),
            game: Some("Crystal".into()),
            capabilities: Vec::new(),
            parent_session_id: None,
            problem: None,
            unfinished: 0,
            created_unix: Some(NOW - added_hours_ago * 3600),
            imported: None,
            recovery: Vec::new(),
            revisions: Vec::new(),
            dex: None,
        }
    }

    fn library(sessions: Vec<SessionView>) -> Library {
        Library {
            schema_version: SCHEMA_VERSION,
            root: "games".into(),
            sessions,
        }
    }

    fn names(model: &Model) -> Vec<String> {
        model
            .shown()
            .iter()
            .map(|entry| entry.directory.display().to_string())
            .collect()
    }

    /// A model that has listed: an old saved game, a new one, a search
    /// copy, one that cannot be opened, and one with an interrupted save.
    fn listed() -> Model {
        let mut saved = view("saved", 90);
        saved.revisions = vec![revision(1, 80), revision(2, 3)];
        let mut copy = view("copy", 1);
        copy.parent_session_id = Some("saved".into());
        let mut broken = view("broken", 200);
        broken.game = None;
        broken.problem = Some("Unsupported ROM".into());
        let mut torn = view("torn", 300);
        torn.revisions = vec![revision(1, 100)];
        torn.recovery = vec![
            Skipped {
                entry: ".pending-7".into(),
                reason: "unfinished publication".into(),
            },
            Skipped {
                entry: "revision-00000000000000000002".into(),
                reason: "checksum".into(),
            },
        ];
        let mut model = Model::new(Path::new("games"));
        let library = library(vec![broken, copy, view("new", 2), saved, torn]);
        assert!(model.apply(Event::Listed(Ok(library)), now()).is_empty());
        model
    }

    #[test]
    fn every_notebook_entry_has_a_japanese_name_and_condition() {
        let book = pokebrute::session::notebook::Notebook::default();
        for item in book.entries {
            let (name, condition) = milestone_ja(item.id).expect("Japanese achievement");
            assert!(!name.is_ascii() && !condition.is_ascii());
        }
        assert!(milestone_ja("future-id").is_none());
    }

    #[test]
    fn showing_search_copies_tracks_the_selected_folder_and_freezes_during_review() {
        let mut model = listed();
        assert_eq!(model.toggle_copies(1), 2);
        assert_eq!(model.at(2).unwrap().directory, PathBuf::from("games/saved"));
        model.reviewing = Some("games/torn".into());
        assert_eq!(model.toggle_copies(2), 2);
        assert!(model.copies_shown);
        model.reviewing = None;
        assert_eq!(model.toggle_copies(2), 1);
        assert_eq!(model.toggle_copies(0), 1);
        assert_eq!(model.toggle_copies(0), 0);
        assert!(!model.copies_shown);
    }

    #[test]
    fn games_are_listed_newest_first_and_search_copies_are_folded_away() {
        let mut model = listed();
        assert!(!model.loading);
        assert_eq!(
            names(&model),
            ["games/new", "games/saved", "games/torn", "games/broken"]
        );
        let shown = model.shown();
        assert_eq!(
            shown[0].when,
            "Added 2 hours ago as a new game. Not saved here yet."
        );
        assert_eq!(shown[1].player, "GOLD  \u{b7}  Route 29");
        assert_eq!(shown[1].team, "Shiny Cyndaquil Lv 8");
        assert_eq!(shown[1].when, "Saved 3 hours ago");
        assert_eq!(shown[3].title, "broken");
        assert_eq!(shown[3].note, "Cannot be opened: Unsupported ROM");
        model.copies_shown = true;
        assert_eq!(names(&model)[0], "games/copy");
    }

    #[test]
    fn a_game_added_with_a_save_shows_what_the_save_holds() {
        let mut added = view("added", 1);
        added.imported = Some(revision(0, 1));
        let entry = entry(&added, now());
        assert_eq!(entry.team, "Shiny Cyndaquil Lv 8");
        assert_eq!(
            entry.when,
            "Added 1 hour ago with your save. Not saved here yet."
        );
        assert_eq!(entry.kind, Kind::Ready);
    }

    #[test]
    fn level_goal_uses_the_displayed_session_and_drops_stale_actions() {
        let mut model = listed();
        assert!(model.party_goal(2, "status", 0).is_none());
        assert!(model.party_goal(1, "start", 10).is_none());
        let Job::Goal(path, request) = model.party_goal(1, "status", 0).unwrap() else {
            panic!()
        };
        assert_eq!(path, PathBuf::from("games/saved"));
        assert_eq!(request.action, "status");
        assert!(model.open(1).is_none());
        let mut changed = view("saved", 90);
        changed.revisions = vec![revision(3, 0)];
        changed.revisions[0].party[0].level = 11;
        model.apply(Event::Goal(Box::new(changed), Err("locked".into())), now());
        assert!(model.at(1).unwrap().team.contains("Lv 11"));
        assert!(model.goal.is_none());
        assert!(model.notice.as_ref().unwrap().0.contains("locked"));
        assert!(model.open(1).is_some());
    }

    fn budget_page(id: &str, more: bool) -> session::allowance::Page {
        session::allowance::Page {
            schema_version: 1,
            session_id: "saved".into(),
            game_id: "crystal-en-1.1".into(),
            entries: vec![session::allowance::Entry {
                checkpoint: id.into(),
                ledger: "private-digest".into(),
                limit: 500,
                charged: 30,
                remaining: 470,
            }],
            next_after: more.then(|| id.into()),
            authorizes_input: false,
        }
    }

    #[test]
    fn shared_budgets_load_per_game_and_follow_the_last_receipt() {
        let mut model = listed();
        let path = PathBuf::from("games/saved");
        assert!(model.budget_step(2, 0).is_none());
        assert_eq!(
            model.budget_step(1, 0),
            Some(Job::Budgets(path.clone(), None))
        );
        assert!(model.budget_step(1, 0).is_none());
        let finish = |model: &mut Model, page| {
            model.apply(Event::Budgets(path.clone(), page), now());
        };
        finish(&mut model, Ok(budget_page("one", true)));
        let view = model.balances.as_ref().unwrap();
        assert!(!view.back() && view.forward());
        assert!(view.text().contains("470 left of 500"));
        assert!(view.text().contains("30 charged"));
        assert!(!view.text().contains("private-digest"));
        assert!(model.budget_step(0, 1).is_none());
        assert_eq!(
            model.budget_step(1, 1),
            Some(Job::Budgets(path.clone(), Some("one".into())))
        );
        finish(&mut model, Ok(budget_page("two", false)));
        let view = model.balances.as_ref().unwrap();
        assert!(view.back() && !view.forward());
        assert!(view.text().contains("two"));
        assert!(model.budget_step(1, -1).is_none());
        assert!(model.balances.as_ref().unwrap().text().contains("one"));
        assert!(model.budget_step(1, 1).is_none());
        assert!(model.balances.as_ref().unwrap().text().contains("two"));
        assert!(model.budget_step(1, 0).is_some());
        finish(&mut model, Err("private path".into()));
        let view = model.balances.as_ref().unwrap();
        assert!(view.text().contains("unavailable") && !view.forward());
        assert!(!view.text().contains("private"));
    }

    #[test]
    fn changed_or_out_of_order_budgets_clear_the_entire_view() {
        for broken in 0..6 {
            let mut model = listed();
            let path = PathBuf::from("games/saved");
            model.budget_step(1, 0).unwrap();
            model.apply(
                Event::Budgets(path.clone(), Ok(budget_page("one", true))),
                now(),
            );
            model.budget_step(1, 1).unwrap();
            let mut bad = budget_page("two", false);
            match broken {
                0 => bad.session_id = "another".into(),
                1 => bad.game_id = "another".into(),
                2 => bad.entries[0].checkpoint = "one".into(),
                3 => bad.entries[0].remaining = 499,
                4 => bad.entries.clear(),
                _ => bad.next_after = Some("unknown".into()),
            }
            model.apply(Event::Budgets(path, Ok(bad)), now());
            let view = model.balances.unwrap();
            assert!(view.text().contains("unavailable") && !view.back() && !view.forward());
        }
    }

    fn history_page(session: &str, events: &[usize], next_before: Option<usize>) -> goals::History {
        goals::History {
            schema_version: 1,
            session_id: session.into(),
            game_id: Game::Crystal.id().into(),
            events: 3,
            authorizes_input: false,
            next_before,
            entries: events
                .iter()
                .map(|&event| {
                    let level = if event == 1 { 8 } else { 11 };
                    let target = if event == 1 { 10 } else { 14 };
                    goals::HistoryEntry {
                        event,
                        job: 1,
                        action: ["start", "retarget", "pause"][event - 1].into(),
                        state: if event == 3 {
                            goals::State::Paused
                        } else {
                            goals::State::Active
                        },
                        revision: if event == 1 { 1 } else { 2 },
                        previous_revision: [None, Some(1), Some(2)][event - 1],
                        previous_target: [None, Some(10), Some(14)][event - 1],
                        party: vec![goals::Member {
                            slot: 1,
                            species_index: 155,
                            level,
                            egg: false,
                        }],
                        progress: goals::Progress {
                            target,
                            eligible: 1,
                            eggs: 0,
                            at_goal: 0,
                            remaining_levels: u16::from(target - level),
                            meets_now: false,
                            pending_slots: vec![1],
                            slot_changes: vec![],
                        },
                    }
                })
                .collect(),
        }
    }

    #[test]
    fn history_pages_keep_their_place_and_never_authorize_goal_actions() {
        let mut model = listed();
        let path = PathBuf::from("games/saved");
        model.history = Some(GoalHistory {
            directory: path.clone(),
            session_id: "saved".into(),
            game_id: Game::Crystal.id().into(),
            lines: Vec::new(),
            cursor: 0,
            before: None,
        });
        model.apply(
            Event::History(path.clone(), Ok(history_page("saved", &[3, 2], Some(2)))),
            now(),
        );
        assert!(model.party_goal(1, "cancel", 0).is_none());
        assert!(model.party_goal(1, "earlier", 0).is_none());
        let line = model.history.as_ref().unwrap().text().to_owned();
        assert!(line.starts_with("Target changed"));
        assert!(line.contains("Lv. 10 to 14") && line.contains("Save 1 to 2"));
        assert_eq!(
            model.party_goal(1, "earlier", 0),
            Some(Job::History(path.clone(), Some(2)))
        );
        assert!(model.party_goal(1, "later", 0).is_none());
        model.apply(
            Event::History(path.clone(), Ok(history_page("saved", &[1], None))),
            now(),
        );
        assert!(!model.history.as_ref().unwrap().earlier());
        assert!(model.party_goal(1, "later", 0).is_none());
        assert_eq!(model.history.as_ref().unwrap().text(), line);
        model.apply(
            Event::History(path, Ok(history_page("other", &[1], None))),
            now(),
        );
        assert!(model.history.is_none());
        assert!(model.goal.is_none());
    }

    #[test]
    fn party_target_changes_require_an_eligible_goal_and_a_different_valid_level() {
        let mut model = listed();
        let current = goals::Observation {
            revision: 3,
            save_sha256: "sample".into(),
            party: vec![goals::Member {
                slot: 1,
                species_index: 155,
                level: 8,
                egg: false,
            }],
        };
        let state = goals::State::Paused;
        let report = goals::Report {
            schema_version: 1,
            session_id: "saved".into(),
            game_id: Game::Crystal.id().into(),
            state,
            token: "paused".into(),
            last: Some(goals::Receipt {
                job: 1,
                target: 10,
                state,
                observed: current.clone(),
                request: goals::Request {
                    action: "pause".into(),
                    expect: Some("earlier".into()),
                    level: None,
                },
            }),
            current,
            changed_since_receipt: false,
            next: &["resume", "retarget", "cancel"],
            events: 2,
            authorizes_input: false,
        };
        model.goal = Some(("games/saved".into(), Box::new(report)));
        assert!(model.party_goal(0, "retarget", 20).is_none());
        assert!(model.party_goal(1, "pause", 0).is_none());
        for target in [0, 10, 101] {
            assert!(model.party_goal(1, "retarget", target).is_none());
        }
        let Job::Goal(path, request) = model.party_goal(1, "retarget", 100).unwrap() else {
            panic!()
        };
        assert_eq!(path, PathBuf::from("games/saved"));
        assert_eq!(request.expect.as_deref(), Some("paused"));
        assert_eq!(request.level, Some(100));
        assert!(model.party_goal(1, "resume", 0).is_none());
    }

    #[test]
    fn only_a_game_that_opens_is_opened_and_one_job_runs_at_a_time() {
        let mut model = listed();
        // The last two wait for a recovery, or cannot be opened.
        assert_eq!(model.open(2), None);
        assert_eq!(model.open(3), None);
        assert_eq!(model.open(9), None);
        assert_eq!(model.open(-1), None);
        assert_eq!(model.open(1), Some(Job::CanOpen("games/saved".into())));
        assert_eq!(model.open(0), None, "another job is running");
        model.rom = "x.gb".into();
        assert_eq!(model.check(), None);
        assert_eq!(model.chosen, None, "not before the check");
        // Another program owns it: say so, stay here, and list again.
        let refused = Event::CanOpen("games/saved".into(), Err("in use".into()));
        assert_eq!(model.apply(refused, now()), [Job::List]);
        assert_eq!(model.notice, Some(("in use".into(), true)));
        assert_eq!(model.chosen, None);
        model.open(1).unwrap();
        model.apply(Event::CanOpen("games/saved".into(), Ok(())), now());
        assert_eq!(model.chosen, Some("games/saved".into()));
    }

    #[test]
    fn a_recovery_is_explained_and_accepted_only_after_its_review() {
        let mut model = listed();
        let torn = model.shown()[2].clone();
        assert!(torn.note.contains("saved revision 2 does not read back"));
        assert!(torn.note.contains("never finished"));
        assert!(torn.note.contains("continue from saved revision 1"));
        assert_eq!(model.accept(2), None, "not reviewed yet");
        model.reviewing = Some(torn.directory.clone());
        assert_eq!(model.accept(1), None, "another card");
        let Some(Job::Accept(directory, entries)) = model.accept(2) else {
            panic!("no job");
        };
        assert_eq!(directory, torn.directory);
        assert_eq!(entries, [".pending-7", "revision-00000000000000000002"]);
        assert_eq!(model.apply(Event::Accepted(Ok(1)), now()), [Job::List]);
        assert_eq!(model.reviewing, None);
        assert!(model.notice.unwrap().0.contains("saved revision 1"));
    }

    #[test]
    fn files_are_added_only_after_they_are_identified() {
        let mut model = listed();
        assert_eq!(model.add(true), None);
        assert_eq!(model.check(), None);
        assert!(!model.problem.is_empty());
        model.rom = "/games/crystal.gbc".into();
        let job = model.check().unwrap();
        assert_eq!(job, Job::Check("/games/crystal.gbc".into(), None));
        assert!(model.problem.is_empty());
        let checked = Checked {
            rom: "/games/crystal.gbc".into(),
            save: None,
            title: "Crystal".into(),
            save_line: String::new(),
            abilities: Vec::new(),
        };
        model.apply(Event::Checked(Ok(checked.clone())), now());
        // Another path is another game: the earlier answer is dropped.
        model.edited();
        assert_eq!(model.add(true), None);
        model.apply(Event::Checked(Ok(checked)), now());
        assert!(matches!(model.add(false), Some(Job::Add(_, false))));
        let failed = Event::Added {
            play: true,
            result: Err("disk full".into()),
        };
        assert!(model.apply(failed, now()).is_empty());
        assert_eq!(model.problem, "Nothing was added: disk full");
        assert_eq!(model.chosen, None);
        let added = Event::Added {
            play: false,
            result: Ok("games/next".into()),
        };
        assert_eq!(model.apply(added, now()), [Job::List]);
        assert_eq!((model.chosen, model.rom.as_str()), (None, ""));
    }

    #[test]
    fn a_cartridge_is_shown_before_a_game_is_made_from_it() {
        let mut model = listed();
        assert_eq!(model.read_cartridge(), None, "no reader");
        model.apply(Event::Reader(Ok(())), now());
        assert_eq!(model.read_cartridge(), Some(Job::ReadCartridge));
        // Looking for a reader again does not end the read.
        model.apply(Event::Reader(Ok(())), now());
        assert!(model.busy.is_some());
        let files = ("games/c/game.gb".into(), "games/c/save.sav".into());
        let jobs = model.apply(Event::Read(Ok(files)), now());
        assert_eq!(
            jobs,
            [Job::Check(
                "games/c/game.gb".into(),
                Some("games/c/save.sav".into())
            )]
        );
        assert!(model.busy.is_some() && model.chosen.is_none());
        let mut cartridge = Cartridge {
            platform: "gba",
            rom_size: 1 << 24,
            save_size: 1 << 17,
            nintendo_logo: true,
            key: String::new(),
            save_chip: None,
        };
        assert!(cartridge_refusal(&cartridge).is_ok());
        // Another save chip, then Game Boy sizes.
        cartridge.save_size = 1 << 13;
        let refused = cartridge_refusal(&cartridge).unwrap_err().to_string();
        assert!(refused.contains("16384 KiB of game and 8 KiB"), "{refused}");
        for (rom_size, save_size, supported) in [
            (1 << 20, 1 << 15, true),
            (1 << 21, 1 << 15, true),
            (1 << 19, 1 << 13, false),
            (1 << 24, 1 << 17, false),
        ] {
            cartridge.platform = "gb";
            (cartridge.rom_size, cartridge.save_size) = (rom_size, save_size);
            assert_eq!(cartridge_refusal(&cartridge).is_ok(), supported);
        }
    }

    #[test]
    fn paths_are_read_as_people_paste_them() {
        let home = Path::new("/home/me");
        let read = |text: &str| typed_path(text, Some(home)).map(|path| path.display().to_string());
        assert_eq!(read("   "), None);
        assert_eq!(read("\"\""), None);
        assert_eq!(read(" /a/b c.gb\n").as_deref(), Some("/a/b c.gb"));
        assert_eq!(read("'/a/b.gb'").as_deref(), Some("/a/b.gb"));
        assert_eq!(
            read("file:///a/b%20c%C3%A9.gb").as_deref(),
            Some("/a/b c\u{e9}.gb")
        );
        assert_eq!(read("file:///C:/a.gb").as_deref(), Some("C:/a.gb"));
        assert_eq!(read("/a/100%.gb").as_deref(), Some("/a/100%.gb"));
        assert_eq!(unescape("/a/%zz%4"), "/a/%zz%4");
        #[cfg(unix)]
        assert_eq!(read("~/x.gb").as_deref(), Some("/home/me/x.gb"));
    }

    #[test]
    fn appearance_resolves_system_at_launch_and_respects_a_named_theme() {
        let mut settings = Preferences::default();
        assert_eq!(saved_theme(&settings, true), ThemeKind::System(true));
        settings.theme = "Sea glass".into();
        assert_eq!(saved_theme(&settings, true), ThemeKind::SeaGlass);
        settings.theme = "Unknown".into();
        assert_eq!(saved_theme(&settings, false), ThemeKind::System(false));
    }

    #[test]
    fn switching_folders_is_exclusive_and_rejects_stale_work() {
        let mut model = listed();
        let target = "another".to_owned();
        model.loading = true;
        assert_eq!(model.use_folder(target.clone()), None);
        model.loading = false;
        model.reviewing = Some("games/torn".into());
        assert_eq!(model.use_folder(target.clone()), None);
        assert!(!model.folder_problem.is_empty());
        model.reviewing = None;
        model.open(0).unwrap();
        assert_eq!(model.use_folder(target.clone()), None);
        let opened = Event::CanOpen("games/new".into(), Ok(()));
        model.apply(opened, now());
        assert_eq!(model.use_folder(target.clone()), None);

        let mut model = listed();
        model.rom = "old.gb".into();
        model.save = "old.sav".into();
        model.checked = Some(Checked {
            rom: model.rom.clone().into(),
            save: Some(model.save.clone().into()),
            title: "Crystal".into(),
            save_line: String::new(),
            abilities: Vec::new(),
        });
        model.copies_shown = true;
        let previous = model.generation;
        let stale = Event::CanOpen("games/new".into(), Ok(()));
        model.use_folder(target.clone()).unwrap();
        assert!(model.changing_folder);
        assert_eq!(model.open(0), None);
        assert_eq!(model.add(true), None);
        assert_eq!(model.use_folder(target.clone()), None);
        assert!(!model.current(previous, &stale));
        assert!(model.current(previous, &Event::Reader(Ok(()))));
        let mut other = library(vec![view("other", 10)]);
        other.root = target;
        other.sessions[0].directory = "another/other".into();
        let event = Event::Folder(Ok(other));
        assert!(model.current(previous, &event));
        model.apply(event, now());
        assert!(!model.current(previous, &stale));
        assert!(!model.current(previous, &Event::Listed(Ok(library(vec![])))));
        assert_eq!(model.root, Path::new("another"));
        assert_eq!(names(&model), ["another/other"]);
        assert!(model.idle() && !model.changing_folder && !model.copies_shown);
        assert!(model.rom.is_empty() && model.save.is_empty() && model.checked.is_none());
        assert_eq!(model.open(0), Some(Job::CanOpen("another/other".into())));
    }

    #[test]
    fn folder_changes_preserve_the_library_on_failure_and_create_only_the_leaf() {
        let parent = std::env::temp_dir().join(format!("pokebrute-library-{}", std::process::id()));
        std::fs::create_dir(&parent).unwrap();
        let file = parent.join("original.gb");
        std::fs::write(&file, b"original").unwrap();
        let mut model = listed();
        model.rom = file.display().to_string();
        let original = names(&model);
        for path in [
            PathBuf::from("relative"),
            file.clone(),
            parent.join("missing/leaf"),
        ] {
            let job = model.use_folder(path.display().to_string()).unwrap();
            model.apply(work(job, &model.root), now());
            assert!(model.idle() && !model.changing_folder);
            assert!(!model.folder_problem.is_empty());
            assert_eq!(model.root, Path::new("games"));
            assert_eq!(names(&model), original);
            assert_eq!(model.rom, file.display().to_string());
        }
        assert!(!parent.join("missing").exists());
        let leaf = parent.join("New library");
        for path in [&leaf, &parent] {
            let job = model.use_folder(path.display().to_string()).unwrap();
            model.apply(work(job, &model.root), now());
            assert!(model.folder_problem.is_empty());
            assert_eq!(&model.root, path);
            assert!(model.entries.is_empty());
        }
        assert_eq!(std::fs::read(file).unwrap(), b"original");
        std::fs::remove_dir(&leaf).unwrap();
        std::fs::remove_dir_all(&parent).unwrap();
    }

    #[test]
    fn nothing_is_created_by_a_check_that_fails_or_by_listing() {
        let root = std::env::temp_dir().join(format!("pokebrute-start-{}", std::process::id()));
        assert!(!root.exists());
        let Event::Listed(Ok(library)) = work(Job::List, &root) else {
            panic!("the default folder may not exist yet");
        };
        assert!(library.sessions.is_empty() && !root.exists());
        std::fs::create_dir_all(&root).unwrap();
        let rom = root.join("other.gb");
        std::fs::write(&rom, [0u8; 512]).unwrap();
        let Event::Checked(Err(error)) = work(Job::Check(rom, None), &root) else {
            panic!("not a supported game");
        };
        assert!(error.starts_with("Unsupported ROM"), "{error}");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn lets_play_goal_value_and_tools_menu_work_without_window() {
        let mut model = Model::new(Path::new("/tmp"));
        assert!(!model.tools_open);
        assert_eq!(model.lets_play_goal, 0);
        assert_eq!(model.lets_play_value, 0);

        model.tools_open = true;
        model.handle_open_tool("starter-search", false);
        assert!(model.tools_notice.contains("Find a starter"));
        model.handle_open_tool("export", false);
        assert!(model.tools_notice.contains("Export saved progress"));
        model.handle_open_tool("wild-hunt", false);
        assert!(model.tools_notice.contains("CLI"));
        model.handle_open_tool("export", true);
        assert!(model.tools_notice.contains("セーブを書き出す"));
        model.handle_open_tool("library", true);
        assert!(model.tools_notice.contains("閲覧専用"));
        assert!(model.close_tools());
        assert!(!model.tools_open);
        assert!(!model.close_tools());
    }

    #[test]
    fn menu_requires_focus_release_and_a_single_button() {
        use super::super::gamepad::*;
        let mut armed = false;
        for (keys, focused, want) in [
            (A, true, None),
            (0, true, None),
            (A, true, Some(0)),
            (A, true, None),
            (0, true, None),
            (B, false, None),
            (B, true, None),
            (0, true, None),
            (A | DOWN, true, None),
            (0, true, None),
            (DOWN, true, Some(1)),
        ] {
            assert_eq!(menu_step(keys, &mut armed, focused), want);
        }
    }

    #[test]
    #[ignore = "Writes offscreen Let's Play start screen PNG/PPM for visual inspection"]
    fn render_lets_play_start_offscreen() {
        use slint::platform::{
            Platform, WindowAdapter,
            software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType},
        };
        struct Offscreen(Rc<MinimalSoftwareWindow>);
        impl Platform for Offscreen {
            fn create_window_adapter(
                &self,
            ) -> std::result::Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(self.0.clone())
            }
        }
        let (width, height) = (1120u32, 700u32);
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Offscreen(window.clone()))).unwrap();
        let app = StartWindow::new().unwrap();
        window
            .window()
            .set_size(slint::PhysicalSize::new(width, height));
        app.show().unwrap();
        let mut model = Model::new(Path::new("games"));
        let games = [
            Game::Crystal,
            Game::Yellow,
            Game::Red,
            Game::Blue,
            Game::LeafGreen,
            Game::Emerald,
        ];
        let sessions = games
            .into_iter()
            .enumerate()
            .map(|(i, g)| {
                let mut entry = view(g.id(), i as u64 + 1);
                entry.game_id = Some(g.id().into());
                entry.game = Some(g.name().into());
                entry.capabilities = g.capabilities().to_vec();
                if g == Game::Crystal {
                    let mut latest = revision(1, 1);
                    latest.player = None;
                    entry.revisions = vec![latest];
                }
                entry
            })
            .collect();
        model.apply(Event::Listed(Ok(library(sessions))), now());
        model.reader = Err("No reader connected".into());
        model.theme = ThemeKind::IrisDark;
        app.set_guide_visible(true);
        app.set_buddy_name("Brute".into());
        app.set_name_input(app.get_buddy_name());
        app.set_still_portraits(true);
        super::super::portraits(
            app.global::<super::super::view::Cast>(),
            &Preferences::default(),
        )
        .unwrap();
        app.set_reactions(ModelRc::new(VecModel::from(
            super::super::acting::NAMES
                .map(slint::SharedString::from)
                .to_vec(),
        )));
        let shown = Rc::new(VecModel::default());
        app.set_games(ModelRc::from(Rc::clone(&shown)));
        theme::apply_start(&app, model.theme);
        render(&app, &model, &shown);

        use slint::platform::{PointerEventButton, WindowEvent};
        let click = |x, y| {
            let position = slint::LogicalPosition::new(x, y);
            let button = PointerEventButton::Left;
            for event in [
                WindowEvent::PointerMoved { position },
                WindowEvent::PointerPressed { position, button },
                WindowEvent::PointerReleased { position, button },
            ] {
                window.window().dispatch_event(event);
            }
        };
        let save = |out: &std::path::Path| {
            let slint::PhysicalSize { width, height } = window.window().size();
            slint::platform::update_timers_and_animations();
            std::thread::sleep(std::time::Duration::from_millis(400));
            slint::platform::update_timers_and_animations();
            let mut buf = vec![PremultipliedRgbaColor::default(); (width * height) as usize];
            window.draw_if_needed(|renderer| {
                renderer.render(&mut buf, width as usize);
            });
            let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
            ppm.reserve((width * height * 3) as usize);
            for px in buf {
                ppm.extend_from_slice(&[px.red, px.green, px.blue]);
            }
            std::fs::write(out, ppm).unwrap();
        };
        let out = std::env::var_os("POKEBRUTE_START_PREVIEW")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(".local/renders/lets-play-start-preview.ppm"));
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        save(&out.with_extension("menu.ppm"));
        for (w, h, layout, hint) in [
            (1280, 800, "deck", "A Select   B Back"),
            (1280, 720, "hd", "Cross Select   Circle Back"),
            (1920, 1080, "tv", "A Select   B Back"),
        ] {
            window.window().set_size(slint::PhysicalSize::new(w, h));
            app.set_pad_count(1);
            app.set_pad_hint(hint.into());
            app.set_pad_aux(if layout == "hd" { "Create" } else { "View" }.into());
            save(&out.with_extension(format!("{layout}-home.ppm")));
            app.invoke_navigate(1);
            app.invoke_navigate(0);
            assert!(app.get_settings_open() && app.get_section() == 1);
            save(&out.with_extension(format!("{layout}-watch.ppm")));
            app.invoke_navigate(0);
            assert!(app.get_watch_library() && !app.get_settings_open());
            assert!(app.get_first_crystal() >= 0);
            assert_eq!(app.get_selected_game(), app.get_first_crystal());
            assert!(!app.get_import_visible());
            save(&out.with_extension(format!("{layout}-pick.ppm")));
            app.invoke_navigate(5);
            assert!(app.get_import_visible());
            save(&out.with_extension(format!("{layout}-add.ppm")));
            app.invoke_navigate(2);
            assert!(!app.get_import_visible());
            assert_eq!(app.get_selected_game(), app.get_first_crystal());
            app.invoke_navigate(2);
            assert!(app.get_menu_open() && !app.get_watch_library());
            app.invoke_navigate(-1);
            assert_eq!(app.get_cursor(), 0);
        }
        app.set_pad_count(0);
        window
            .window()
            .set_size(slint::PhysicalSize::new(width, height));
        app.invoke_navigate(5);
        assert!(app.get_japanese() && app.get_menu_open());
        assert!(current_preferences(&app, &model).japanese);
        assert_eq!(app.get_cursor(), 0);
        save(&out.with_extension("menu-ja.ppm"));
        app.set_saving_preferences(true);
        app.invoke_navigate(5);
        assert!(app.get_japanese());
        app.set_saving_preferences(false);
        app.invoke_navigate(5);
        assert!(!app.get_japanese());
        for (style, palette, suffix) in [
            (1, ThemeKind::Nes, "eight.ppm"),
            (2, ThemeKind::Snes, "modern.ppm"),
        ] {
            app.set_art_style(style);
            theme::apply_start(&app, palette);
            save(&out.with_extension(suffix));
            assert_eq!(app.get_theme_name().as_str(), palette.name());
            assert_eq!(app.get_art_style(), style);
        }
        app.set_art_style(0);
        theme::apply_start(&app, model.theme);
        assert!(app.get_menu_open());
        app.invoke_navigate(-1);
        assert_eq!(app.get_cursor(), 4);
        app.invoke_navigate(1);
        app.invoke_navigate(0);
        assert!(!app.get_menu_open());
        save(&out);
        app.set_japanese(true);
        save(&out.with_extension("library-ja.ppm"));
        app.set_japanese(false);
        theme::apply_start(&app, ThemeKind::IrisLight);
        save(&out.with_extension("light.ppm"));
        theme::apply_start(&app, model.theme);
        let budget = Rc::new(RefCell::new(None));
        let intent = Rc::clone(&budget);
        app.on_budget_action(move |row, step| {
            *intent.borrow_mut() = Some((row, step));
        });
        app.invoke_navigate(3);
        save(&out.with_extension("stats.ppm"));
        assert_eq!(budget.take(), Some((0, 0)));
        for (step, key) in [(0, "before-starter"), (1, "second-choice")] {
            let Some(Job::Budgets(path, _)) = model.budget_step(0, step) else {
                panic!("expected a new budget page");
            };
            let mut page = budget_page(key, step == 0);
            page.session_id = Game::Crystal.id().into();
            page.game_id = page.session_id.clone();
            model.apply(Event::Budgets(path, Ok(page)), now());
            render(&app, &model, &shown);
            assert!(app.get_budget_text().contains(key));
            assert!(!app.get_budget_text().contains("private-digest"));
            if step == 0 {
                save(&out.with_extension("budgets.ppm"));
                app.invoke_navigate(3);
                assert_eq!(budget.take(), Some((0, 1)));
            }
        }
        app.invoke_navigate(-3);
        assert_eq!(budget.take(), Some((0, -1)));
        assert!(model.budget_step(0, -1).is_none());
        render(&app, &model, &shown);
        assert!(app.get_budget_text().contains("before-starter"));
        assert!(app.get_budget_text_ja().contains("before-starter"));
        assert!(app.get_budget_text_ja().contains("残り"));
        app.invoke_navigate(-3);
        assert!(budget.take().is_none());
        app.on_budget_action(|_, _| {});
        app.invoke_navigate(2);
        app.invoke_navigate(1);
        app.invoke_navigate(0);
        save(&out.with_extension("watch.ppm"));
        app.invoke_navigate(0);
        save(&out.with_extension("return.ppm"));
        let clicked = Rc::new(RefCell::new(None));
        let received = Rc::clone(&clicked);
        app.on_goal_action(move |index, action, level| {
            *received.borrow_mut() = Some((index, action.to_string(), level));
        });
        app.invoke_navigate(3);
        app.invoke_navigate(1);
        app.invoke_navigate(-3);
        assert_eq!(clicked.take(), Some((1, "status".into(), 0)));
        app.invoke_navigate(-1);
        app.invoke_navigate(-3);
        assert_eq!(clicked.take(), Some((0, "status".into(), 0)));
        click(554., 227.);
        assert_eq!(clicked.take(), Some((0, "status".into(), 0)));
        let mut observed = view(Game::Crystal.id(), 1);
        let mut saved = revision(1, 1);
        saved.player = None;
        saved.save_sha256 = Some("sample".into());
        observed.revisions = vec![saved];
        model.apply(
            Event::Goal(
                Box::new(observed.clone()),
                Ok(Box::new(goals::Report {
                    schema_version: 1,
                    session_id: Game::Crystal.id().into(),
                    game_id: Game::Crystal.id().into(),
                    state: goals::State::Idle,
                    token: "demo".into(),
                    current: goals::Observation {
                        revision: 1,
                        save_sha256: "sample".into(),
                        party: vec![goals::Member {
                            slot: 1,
                            species_index: 155,
                            level: 8,
                            egg: false,
                        }],
                    },
                    changed_since_receipt: false,
                    last: None,
                    next: &["start"],
                    events: 0,
                    authorizes_input: false,
                })),
            ),
            now(),
        );
        render(&app, &model, &shown);
        save(&out.with_extension("goal.ppm"));
        app.invoke_navigate(3);
        assert_eq!(app.get_goal_target(), 11);
        app.invoke_navigate(0);
        assert_eq!(app.get_goal_pending(), "start");
        app.invoke_navigate(0);
        assert_eq!(clicked.take(), None);
        app.invoke_navigate(0);
        app.invoke_navigate(3);
        app.invoke_navigate(0);
        assert_eq!(clicked.take(), Some((0, "start".into(), 11)));
        let Job::Goal(_, request) = model.party_goal(0, "start", 10).unwrap() else {
            panic!()
        };
        assert_eq!(request.expect.as_deref(), Some("demo"));
        assert_eq!(request.level, Some(10));
        let (_, mut stale) = model.goal.take().unwrap();
        stale.state = goals::State::Active;
        stale.events = 1;
        stale.next = &["check", "pause", "cancel"];
        stale.last = Some(goals::Receipt {
            job: 1,
            target: 10,
            state: stale.state,
            observed: stale.current.clone(),
            request,
        });
        assert!(goal_text(&stale).contains("2 levels left"));
        let old = observed.clone();
        model.apply(Event::Goal(Box::new(old), Ok(stale)), now());
        render(&app, &model, &shown);
        save(&out.with_extension("progress.ppm"));
        app.invoke_navigate(1);
        app.invoke_navigate(0);
        assert_eq!(app.get_goal_pending(), "pause");
        save(&out.with_extension("confirm.ppm"));
        app.invoke_navigate(3);
        app.invoke_navigate(0);
        assert_eq!(clicked.take(), Some((0, "pause".into(), 0)));
        app.invoke_navigate(-1);
        app.invoke_navigate(-1);
        app.invoke_navigate(-1);
        app.invoke_navigate(0);
        assert_eq!(app.get_goal_pending(), "cancel");
        app.invoke_navigate(2);
        assert_eq!(clicked.take(), None);
        app.invoke_navigate(2);
        assert_eq!(clicked.take(), Some((0, "close".into(), 0)));
        let paused = &mut model.goal.as_mut().unwrap().1;
        paused.state = goals::State::Paused;
        paused.next = &["resume", "retarget", "cancel"];
        paused.last.as_mut().unwrap().state = paused.state;
        render(&app, &model, &shown);
        assert_eq!(app.get_goal_cursor(), 0);
        app.invoke_navigate(0);
        assert_eq!(app.get_goal_pending(), "resume");
        app.invoke_navigate(3);
        app.invoke_navigate(0);
        assert_eq!(clicked.take(), Some((0, "resume".into(), 0)));
        app.invoke_navigate(1);
        assert_eq!(app.get_goal_target(), 10);
        app.invoke_navigate(3);
        app.invoke_navigate(0);
        assert_eq!(app.get_goal_pending(), "retarget");
        app.invoke_navigate(3);
        app.invoke_navigate(0);
        assert_eq!(clicked.take(), Some((0, "retarget".into(), 11)));
        app.invoke_navigate(-1);
        app.invoke_navigate(-1);
        app.invoke_navigate(0);
        assert_eq!(clicked.take(), Some((0, "history".into(), 0)));
        let current = model.goal.as_ref().unwrap().1.current.clone();
        let Some(Job::History(path, None)) = model.party_goal(0, "history", 0) else {
            panic!()
        };
        assert!(model.goal.is_none());
        model.apply(
            Event::History(path, Ok(history_page(Game::Crystal.id(), &[3, 2, 1], None))),
            now(),
        );
        assert!(model.party_goal(0, "resume", 0).is_none());
        render(&app, &model, &shown);
        app.invoke_navigate(3);
        assert!(clicked.take().is_none());
        app.invoke_navigate(-3);
        assert_eq!(clicked.take(), Some((0, "earlier".into(), 0)));
        assert!(model.party_goal(0, "earlier", 0).is_none());
        render(&app, &model, &shown);
        save(&out.with_extension("history.ppm"));
        app.invoke_navigate(3);
        assert_eq!(clicked.take(), Some((0, "later".into(), 0)));
        app.invoke_navigate(2);
        assert_eq!(clicked.take(), Some((0, "status".into(), 0)));
        let Some(Job::Goal(_, back)) = model.party_goal(0, "status", 0) else {
            panic!()
        };
        assert_eq!(back.expect, None);
        let stale = Box::new(goals::Report {
            schema_version: 1,
            session_id: Game::Crystal.id().into(),
            game_id: Game::Crystal.id().into(),
            state: goals::State::Idle,
            token: "demo".into(),
            current,
            changed_since_receipt: false,
            last: None,
            next: &["start"],
            events: 0,
            authorizes_input: false,
        });
        observed.revisions[0].sequence += 1;
        model.apply(Event::Goal(Box::new(observed), Ok(stale)), now());
        assert!(model.party_goal(0, "start", 10).is_none());
        assert!(model.notice.as_ref().unwrap().0.contains("Game changed"));
        model.notice = None;
        render(&app, &model, &shown);
        app.set_notebook_open(true);
        save(&out.with_extension("first-visit.ppm"));
        // Mix earned and open milestones across rows, with an odd count in
        // each filter. Only the synthetic notebook uses these revisions.
        let mut sample = view("sample", 3);
        sample.game_id = Some(Game::Crystal.id().into());
        sample.revisions = vec![revision(1, 2), revision(2, 1)];
        sample.revisions[0].save_sha256 = Some("sample-one".into());
        sample.revisions[1].save_sha256 = Some("sample-two".into());
        let mut karp = sample.revisions[1].party[0].clone();
        karp.dex = 129;
        karp.species = "Magikarp".into();
        karp.level = 25;
        karp.shiny = Some(false);
        sample.revisions[1].party.push(karp);
        let original = std::mem::replace(
            &mut model.notebook,
            pokebrute::session::notebook::collect(&library(vec![sample])),
        );
        render(&app, &model, &shown);
        save(&out.with_extension("achievements.ppm"));
        app.invoke_navigate(0);
        assert!(app.get_japanese());
        save(&out.with_extension("achievements-ja.ppm"));
        app.invoke_navigate(0);
        assert!(!app.get_japanese());
        let total = app.get_filtered_milestones().row_count();
        app.invoke_navigate(1);
        assert!(app.get_notebook_y() < 0.);
        app.invoke_navigate(3);
        assert_eq!(app.get_filter_index(), 1);
        assert_eq!(app.get_notebook_y(), 0.);
        let open = app.get_filtered_milestones();
        assert!(open.iter().all(|row| !row.earned));
        save(&out.with_extension("open.ppm"));
        app.invoke_navigate(3);
        let earned = app.get_filtered_milestones();
        assert_eq!(earned.row_count(), 5);
        assert!(earned.iter().all(|row| row.earned));
        assert_eq!(earned.row_count() + open.row_count(), total);
        save(&out.with_extension("earned.ppm"));
        app.invoke_navigate(3);
        assert_eq!(app.get_filter_index(), 0);
        window.window().set_size(slint::PhysicalSize::new(760, 480));
        save(&out.with_extension("compact.ppm"));
        app.invoke_navigate(1);
        assert!(app.get_notebook_y() < 0.);
        window
            .window()
            .set_size(slint::PhysicalSize::new(width, height));
        app.set_notebook_open(false);
        model.notebook = original;
        render(&app, &model, &shown);
        click(1076., 40.);
        save(&out.with_extension("settings.ppm"));
        app.invoke_navigate(5);
        assert!(app.get_japanese());
        assert_eq!(app.get_folder_cursor(), 0);
        save(&out.with_extension("settings-ja.ppm"));
        app.invoke_navigate(5);
        assert!(!app.get_japanese());
        let selected = Rc::new(std::cell::Cell::new(-1));
        let sink = selected.clone();
        app.on_browse(move |kind, _, _| sink.set(kind));
        app.invoke_navigate(0);
        assert_eq!(selected.get(), 2);
        app.invoke_navigate(3);
        assert_eq!(app.get_folder_cursor(), 2);
        app.invoke_navigate(0);
        assert_eq!(selected.get(), 3);
        app.invoke_navigate(3);
        assert_eq!(app.get_folder_cursor(), 3);
        app.invoke_navigate(3);
        assert_eq!(app.get_folder_cursor(), 0);
        click(432., 154.);
        assert_eq!(app.get_section(), 1);
        save(&out.with_extension("play.ppm"));
        app.set_japanese(true);
        save(&out.with_extension("play-ja.ppm"));
        app.set_japanese(false);
        click(562., 154.);
        assert_eq!(app.get_section(), 2);
        save(&out.with_extension("appearance.ppm"));
        app.invoke_navigate(0);
        assert_eq!(app.get_look_page(), 1);
        app.invoke_navigate(1);
        app.invoke_navigate(0);
        assert_eq!(app.get_art_style(), 1);
        app.invoke_navigate(2);
        app.invoke_navigate(3);
        app.invoke_navigate(0);
        assert_eq!(app.get_look_page(), 2);
        save(&out.with_extension("families.ppm"));
        app.invoke_navigate(1);
        app.invoke_navigate(1);
        app.invoke_navigate(0);
        assert_eq!(app.get_family(), 2);
        assert_eq!(app.get_look_page(), 4);
        save(&out.with_extension("wada.ppm"));
        app.invoke_navigate(2);
        assert_eq!(app.get_look_page(), 2);
        app.invoke_navigate(2);
        assert_eq!(app.get_look_page(), 0);
        app.set_art_style(0);
        app.invoke_navigate(3);
        app.invoke_navigate(0);
        assert_eq!(app.get_look_page(), 3);
        assert_eq!(app.get_avatar(), 0);
        save(&out.with_extension("crew.ppm"));
        click(399., 485.);
        assert_eq!(app.get_avatar(), 1, "pointer chooses the owl");
        click(290., 485.);
        assert_eq!(app.get_avatar(), 0);
        assert_eq!(app.get_look_cursor(), 0);
        for avatar in 1..6 {
            app.invoke_navigate(3);
            assert_eq!(app.get_look_cursor(), avatar);
            assert_eq!(
                app.get_avatar(),
                avatar - 1,
                "preview cannot change the selection"
            );
            app.invoke_navigate(0);
            assert_eq!(app.get_avatar(), avatar);
            save(&out.with_extension(format!("crew-{avatar}.ppm")));
        }
        assert_eq!(app.get_buddy_name().as_str(), "Mob");
        app.set_japanese(true);
        save(&out.with_extension("crew-ja.ppm"));
        window.window().set_size(slint::PhysicalSize::new(760, 480));
        save(&out.with_extension("crew-compact-ja.ppm"));
        window
            .window()
            .set_size(slint::PhysicalSize::new(width, height));
        app.set_japanese(false);
        app.set_name_input("Scout".into());
        app.invoke_edit_name("Scout".into());
        app.invoke_navigate(2);
        assert_eq!(app.get_buddy_name().as_str(), "Scout");
        app.invoke_navigate(0);
        assert_eq!(app.get_look_page(), 3);
        app.invoke_navigate(-3);
        app.invoke_navigate(0);
        assert_eq!(app.get_name_input().as_str(), "Scout");
        app.invoke_navigate(3);
        app.invoke_navigate(3);
        app.invoke_navigate(0);
        assert!(!app.get_guide_visible());
        app.invoke_navigate(3);
        app.invoke_navigate(0);
        assert_eq!(app.get_avatar(), 0);
        assert_eq!(app.get_name_input().as_str(), "Brute");
        assert!(app.get_guide_visible());
        app.invoke_navigate(2);
        assert_eq!(app.get_look_page(), 0);
        click(693., 154.);
        assert_eq!(app.get_section(), 3);
        save(&out.with_extension("reactions.ppm"));
        let replay = app.get_replay();
        app.invoke_navigate(-3);
        app.invoke_navigate(-3);
        assert_eq!(
            app.get_preview_index(),
            super::super::acting::NAMES.len() as i32 - 1
        );
        app.invoke_navigate(3);
        assert_eq!(app.get_preview_index(), 0);
        app.invoke_navigate(0);
        assert_eq!(app.get_replay(), replay, "still portraits stay still");
        app.invoke_navigate(5);
        assert!(!app.get_still_portraits());
        app.invoke_navigate(0);
        assert_eq!(app.get_replay(), replay + 1);
        app.invoke_navigate(5);
        assert!(app.get_still_portraits());
        app.set_profiles(ModelRc::new(VecModel::from(
            super::super::gamepad::PROFILES
                .map(slint::SharedString::from)
                .to_vec(),
        )));
        click(834., 154.);
        assert_eq!(app.get_section(), 4);
        app.invoke_navigate(-3);
        assert_eq!(app.get_pad_profile(), 6);
        app.invoke_navigate(3);
        assert_eq!(app.get_pad_profile(), 0);
        app.invoke_navigate(0);
        assert!(app.get_testing_pad());
        app.invoke_navigate(3);
        assert_eq!(app.get_pad_profile(), 0);
        app.set_pad_keys(65);
        app.set_pad_count(1);
        save(&out.with_extension("controls.ppm"));
        app.set_japanese(true);
        save(&out.with_extension("controls-ja.ppm"));
        app.set_japanese(false);
        app.invoke_navigate(2);
        assert!(!app.get_testing_pad());
        app.set_browser_kind(0);
        app.set_browser_dir("Games".into());
        app.set_browser_rows(ModelRc::new(VecModel::from(vec![
            super::super::view::BrowserRow {
                folder: false,
                name: "Sample.gbc".into(),
                path: "Games/Sample.gbc".into(),
            },
        ])));
        save(&out.with_extension("browse.ppm"));
        app.set_japanese(true);
        save(&out.with_extension("browse-ja.ppm"));
        app.set_japanese(false);
        click(560., 152.);
        assert_eq!(app.get_rom_path().as_str(), "Games/Sample.gbc");
        assert_eq!(app.get_browser_kind(), -1);
        app.set_browser_kind(1);
        app.set_browser_rows(ModelRc::new(VecModel::from(
            ["First.sav", "Next.sav"]
                .map(|file| super::super::view::BrowserRow {
                    folder: false,
                    name: file.into(),
                    path: file.into(),
                })
                .to_vec(),
        )));
        app.invoke_navigate(1);
        app.invoke_navigate(0);
        assert_eq!(app.get_save_path().as_str(), "Next.sav");
        assert_eq!(app.get_browser_kind(), -1);
        let model = Rc::new(RefCell::new(model));
        let (sender, _events) = channel();
        connect(&app, &model, &shown, &sender);
        app.set_section(2);
        slint::platform::update_timers_and_animations();
        app.set_family(3);
        app.set_slot(1);
        app.set_look_page(5);
        app.invoke_copy_palette();
        let original = model.borrow().palettes;
        app.set_draft_bg("#121122".into());
        app.set_draft_panel("#201933".into());
        app.set_draft_text("#121122".into());
        app.set_draft_accent("#FFBBDD".into());
        app.invoke_apply_palette(1);
        assert!(!app.get_draft_error().is_empty());
        assert_eq!(original, model.borrow().palettes);
        save(&out.with_extension("custom.ppm"));
        assert_eq!(app.get_look_page(), 5);
        app.set_draft_text("#FFFFEE".into());
        app.invoke_apply_palette(1);
        assert!(app.get_draft_error().is_empty());
        let prefs = current_preferences(&app, &model.borrow());
        assert_eq!(prefs.theme, "Custom 2");
        assert_ne!(original[1], prefs.palettes[1]);
        assert_eq!(original[0], prefs.palettes[0]);
        app.invoke_select_theme(0);
        app.invoke_select_theme(13);
        assert_eq!(
            model.borrow().theme,
            ThemeKind::Personal(1, prefs.palettes[1])
        );
    }
}
