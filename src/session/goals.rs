//! One saved-party objective per session. Never drives a game or publishes a save.
use super::{Manifest, Session, durable, no_link, observation_manifest, require_session};
use crate::{Result, game};
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::Path};

const FILE: &str = "party-goals.json";
const LIMIT: usize = 2 * 1024 * 1024;
const EVENTS: usize = 1024;
pub const ACTIONS: &[&str] = &[
    "status", "history", "start", "retarget", "check", "pause", "resume", "cancel",
];
pub const MAX_BEFORE: usize = EVENTS;
const PAGE: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub action: String,
    pub level: Option<u8>,
    pub expect: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub slot: usize,
    pub species_index: u16,
    pub level: u8,
    pub egg: bool,
}

impl Member {
    // Match the party records accepted by the corresponding save readers.
    fn valid(&self, game: game::Game) -> bool {
        use game::Game::*;
        (1..=100).contains(&self.level)
            && match game {
                Red | Blue | Yellow => !self.egg && (1..=190).contains(&self.species_index),
                Crystal => (1..=251).contains(&self.species_index),
                LeafGreen | Emerald => matches!(self.species_index, 1..=251 | 277..=411),
            }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub revision: u64,
    pub save_sha256: String,
    pub party: Vec<Member>,
}

impl Observation {
    fn read(game: game::Game, revision: u64, bytes: &[u8]) -> Result<Self> {
        if game::gen3::damaged_slot(game, bytes) {
            return Err("Cannot confirm the newest party with a damaged save slot".into());
        }
        let mut party = Vec::new();
        if bytes != game.blank_save() {
            let summary = game.inspect_save(bytes)?;
            let mut add = |species_index, level, egg| {
                party.push(Member {
                    slot: party.len() + 1,
                    species_index,
                    level,
                    egg,
                });
            };
            if let Some(members) = summary.gen3_party {
                for m in members {
                    add(m.species_index, m.level, m.egg);
                }
            } else {
                for m in summary.party {
                    add(m.species_index.into(), m.level, m.egg);
                }
            }
        }
        Ok(Self {
            revision,
            save_sha256: game::sha256(bytes),
            party,
        })
    }

    fn follows(&self, prior: &Self) -> bool {
        self.revision > prior.revision || self == prior
    }

    fn meets(&self, target: u8) -> bool {
        self.party.iter().any(|m| !m.egg) && self.party.iter().all(|m| m.egg || m.level >= target)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Idle,
    Active,
    Paused,
    Complete,
    Cancelled,
}

impl State {
    fn actions(self, count: usize) -> &'static [&'static str] {
        // Keep the last slot available for cancellation.
        if count >= EVENTS - 1 {
            return if count < EVENTS && matches!(self, Self::Paused | Self::Active) {
                &["cancel"]
            } else {
                &[]
            };
        }
        match self {
            Self::Idle | Self::Complete | Self::Cancelled => &["start"],
            Self::Active if count < EVENTS - 2 => &["check", "pause", "retarget", "cancel"],
            Self::Paused if count < EVENTS - 2 => &["resume", "retarget", "cancel"],
            Self::Active => &["check", "pause", "cancel"],
            Self::Paused => &["resume", "cancel"],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub job: usize,
    pub target: u8,
    pub state: State,
    pub observed: Observation,
    pub request: Request,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    schema_version: u8,
    session_id: String,
    game_id: String,
    rom_sha256: String,
    events: Vec<Receipt>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    journal: Journal,
    digest: String,
}

// The journal and stale-choice tokens need the exact observed bytes. Keep
// their serialization separate from the public report and receipt views.
mod visible {
    use super::{Member, Observation, Receipt};
    use serde::{Serialize, Serializer};
    use serde_json::{Value, json};

    fn member(m: &Member) -> Value {
        if m.egg {
            json!({"slot":m.slot,"egg":true})
        } else {
            json!({"slot":m.slot,"egg":false,"species_index":m.species_index,"level":m.level})
        }
    }

    fn observed(o: &Observation) -> Value {
        json!({"revision":o.revision, "save_sha256":o.save_sha256,
            "party":o.party.iter().map(member).collect::<Vec<_>>()})
    }

    pub fn observation<S: Serializer>(o: &Observation, s: S) -> Result<S::Ok, S::Error> {
        observed(o).serialize(s)
    }

    pub fn last<S: Serializer>(receipt: &Option<Receipt>, s: S) -> Result<S::Ok, S::Error> {
        receipt
            .as_ref()
            .map(|r| {
                json!({
                    "job":r.job,"target":r.target,"state":r.state,
                    "observed":observed(&r.observed),"request":r.request
                })
            })
            .serialize(s)
    }

    pub fn party<S: Serializer>(members: &[Member], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(members.iter().map(member))
    }

    pub fn slot<S: Serializer>(m: &Option<Member>, s: S) -> Result<S::Ok, S::Error> {
        m.as_ref().map(member).serialize(s)
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Report {
    pub schema_version: u8,
    pub session_id: String,
    pub game_id: String,
    pub state: State,
    pub token: String,
    #[serde(serialize_with = "visible::observation")]
    pub current: Observation,
    pub changed_since_receipt: bool,
    #[serde(serialize_with = "visible::last")]
    pub last: Option<Receipt>,
    pub next: &'static [&'static str],
    pub events: usize,
    pub authorizes_input: bool,
}

/// A slot comparison never establishes the identity of an individual.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SlotChange {
    pub slot: usize,
    #[serde(serialize_with = "visible::slot")]
    pub before: Option<Member>,
    #[serde(serialize_with = "visible::slot")]
    pub after: Option<Member>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub target: u8,
    pub eligible: usize,
    pub eggs: usize,
    pub at_goal: usize,
    pub remaining_levels: u16,
    pub meets_now: bool,
    /// Lowest saved level first, then slot. These are hints, never input.
    pub pending_slots: Vec<usize>,
    pub slot_changes: Vec<SlotChange>,
}

impl Report {
    pub fn progress(&self) -> Option<Progress> {
        let last = self.last.as_ref()?;
        Some(Progress::between(
            &last.observed,
            &self.current,
            last.target,
        ))
    }
}

impl Progress {
    fn between(baseline: &Observation, current: &Observation, target: u8) -> Self {
        let party = &current.party;
        let prior = &baseline.party;
        let eligible = party.iter().filter(|m| !m.egg).count();
        let mut pending: Vec<_> = party
            .iter()
            .filter(|m| !m.egg && m.level < target)
            .collect();
        pending.sort_unstable_by_key(|m| (m.level, m.slot));
        let slot_changes = (0..prior.len().max(party.len()))
            .filter(|&i| match (prior.get(i), party.get(i)) {
                (Some(a), Some(b)) if a.egg && b.egg => false,
                (a, b) => a != b,
            })
            .map(|i| SlotChange {
                slot: i + 1,
                before: prior.get(i).cloned(),
                after: party.get(i).cloned(),
            })
            .collect();
        Self {
            target,
            eligible,
            eggs: party.len() - eligible,
            at_goal: eligible - pending.len(),
            remaining_levels: pending.iter().map(|m| u16::from(target - m.level)).sum(),
            meets_now: current.meets(target),
            pending_slots: pending.iter().map(|m| m.slot).collect(),
            slot_changes,
        }
    }
}

/// Appending receipts cannot shift older pages. No mutation token is exposed.
#[derive(Debug, Serialize)]
pub struct History {
    pub schema_version: u8,
    pub session_id: String,
    pub game_id: String,
    pub events: usize,
    pub entries: Vec<HistoryEntry>,
    pub next_before: Option<usize>,
    pub authorizes_input: bool,
}

#[derive(Debug, Serialize)]
pub struct HistoryEntry {
    pub event: usize,
    pub job: usize,
    pub action: String,
    pub state: State,
    pub revision: u64,
    pub previous_revision: Option<u64>,
    #[serde(serialize_with = "visible::party")]
    pub party: Vec<Member>,
    pub previous_target: Option<u8>,
    pub progress: Progress,
}

pub fn history(directory: &Path, before: Option<usize>) -> Result<History> {
    let session = Session::open(directory)?;
    let (journal, _) = verified_snapshot(&session)?;
    journal.page(before)
}

#[derive(Debug, Serialize)]
pub struct Latest {
    pub schema_version: u8,
    pub session_id: String,
    pub game_id: String,
    pub events: usize,
    pub state: State,
    pub last: Option<HistoryEntry>,
    pub authorizes_input: bool,
}

/// Read the last published receipt while the writer may still be playing.
/// Progress compares receipts within this job, never live or unreviewed saves.
/// A missing journal means no recorded goal. No action or retry token is exposed.
pub fn latest(directory: &Path) -> Result<Latest> {
    let directory = require_session(directory)?;
    let manifest = observation_manifest(&directory)?;
    let journal = Journal::open(&manifest, &directory.join(FILE))?;
    let after = observation_manifest(&directory)?;
    if after.session_id != manifest.session_id || after.game_id != manifest.game_id {
        return Err("Session changed while reading party goal receipts".into());
    }
    let last = journal.page(None)?.entries.into_iter().next();
    Ok(Latest {
        schema_version: 1,
        session_id: journal.session_id,
        game_id: journal.game_id,
        events: journal.events.len(),
        state: last.as_ref().map_or(State::Idle, |r| r.state),
        last,
        authorizes_input: false,
    })
}

impl Journal {
    fn page(&self, before: Option<usize>) -> Result<History> {
        let count = self.events.len();
        let end = match before {
            None => count,
            Some(n) if (2..=count).contains(&n) => n - 1,
            Some(_) => return Err("Use the next_before event from a previous history page".into()),
        };
        let start = end.saturating_sub(PAGE);
        let entries = (start..end)
            .rev()
            .map(|i| {
                let r = &self.events[i];
                let prior = self.events[..i].last().filter(|p| p.job == r.job);
                HistoryEntry {
                    event: i + 1,
                    job: r.job,
                    action: r.request.action.clone(),
                    state: r.state,
                    revision: r.observed.revision,
                    previous_revision: prior.map(|p| p.observed.revision),
                    party: r.observed.party.clone(),
                    previous_target: prior.map(|p| p.target),
                    progress: Progress::between(
                        prior.map_or(&r.observed, |p| &p.observed),
                        &r.observed,
                        r.target,
                    ),
                }
            })
            .collect();
        Ok(History {
            schema_version: 1,
            session_id: self.session_id.clone(),
            game_id: self.game_id.clone(),
            events: count,
            entries,
            next_before: (start > 0).then_some(start + 1),
            authorizes_input: false,
        })
    }
}

fn digest(value: &impl Serialize) -> Result<String> {
    Ok(game::sha256(&serde_json::to_vec(value)?))
}

impl Journal {
    fn open(manifest: &Manifest, path: &Path) -> Result<Self> {
        let game = super::manifest_game(manifest)?;
        no_link(path)?;
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Ok(Self {
                    schema_version: 1,
                    session_id: manifest.session_id.clone(),
                    game_id: manifest.game_id.clone(),
                    rom_sha256: manifest.rom_sha256.clone(),
                    events: vec![],
                });
            }
            Err(e) => return Err(e.into()),
            Ok(m) if !m.is_file() => return Err("Expected a regular party goal journal".into()),
            Ok(_) => {}
        }
        let stored: Stored = game::read_json(path, LIMIT, "party goal journal")?;
        let mut j = stored.journal;
        if j.schema_version != 1
            || j.session_id != manifest.session_id
            || j.game_id != manifest.game_id
            || j.rom_sha256 != manifest.rom_sha256
            || j.events.is_empty()
            || j.events.len() > EVENTS
            || digest(&j)? != stored.digest
        {
            return Err("Invalid or mismatched party goal journal".into());
        }
        j.verify_history(game)?;
        Ok(j)
    }
    // Replay the original optimistic tokens in linear time. Hash each
    // serialized event once and close a clone of the prefix at each boundary.
    fn verify_history(&mut self, game: game::Game) -> Result<()> {
        use sha2::{Digest, Sha256};
        let events = std::mem::take(&mut self.events);
        let empty = serde_json::to_vec(self)?;
        self.events = events;
        let prefix = empty
            .strip_suffix(b"]}")
            .ok_or("Unexpected journal encoding")?;
        let mut hash = Sha256::new_with_prefix(prefix);
        for (i, event) in self.events.iter().enumerate() {
            let view = &event.observed;
            let previous = &self.events[..i];
            let prior_digest = game::digest_hex(hash.clone().chain_update(b"]}").finalize().into());
            let expected = digest(&(&prior_digest, view))?;
            if event.request.expect.as_ref() != Some(&expected)
                || view.save_sha256.len() != 64
                || !view.save_sha256.bytes().all(|b| b.is_ascii_hexdigit())
                || view.party.len() > 6
                || view
                    .party
                    .iter()
                    .enumerate()
                    .any(|(n, m)| m.slot != n + 1 || !m.valid(game))
                || previous.last().is_some_and(|p| !view.follows(&p.observed))
                || transition(previous, &event.request, view)? != *event
            {
                return Err("Inconsistent party goal receipt".into());
            }
            if i > 0 {
                hash.update(b",");
            }
            hash.update(serde_json::to_vec(event)?);
        }
        Ok(())
    }
}

fn transition(events: &[Receipt], request: &Request, current: &Observation) -> Result<Receipt> {
    let last = events.last();
    let action = request.action.as_str();
    if !last
        .map_or(State::Idle, |r| r.state)
        .actions(events.len())
        .contains(&action)
    {
        return Err("Unavailable goal action. Read status first".into());
    }
    let (job, target) = match (action, request.level, last) {
        ("start", Some(n @ 1..=100), _) => (events.len() + 1, n),
        ("start", _, _) => return Err("Start needs a level from 1 to 100".into()),
        ("retarget", Some(n @ 1..=100), Some(r)) if n != r.target => (r.job, n),
        ("retarget", _, _) => return Err("Choose a different target from 1 to 100".into()),
        (_, None, Some(r)) => (r.job, r.target),
        _ => return Err("Only start and retarget take a level".into()),
    };
    let state = match action {
        "retarget" => last.ok_or("No active goal")?.state,
        "pause" => State::Paused,
        "cancel" => State::Cancelled,
        _ if current.meets(target) => State::Complete,
        _ => State::Active,
    };
    Ok(Receipt {
        job,
        target,
        state,
        observed: current.clone(),
        request: request.clone(),
    })
}

pub fn run(directory: &Path, request: Request) -> Result<Report> {
    apply(&Session::open(directory)?, request)
}

fn verified_snapshot(session: &Session) -> Result<(Journal, Observation)> {
    if session.recovery().is_some() {
        return Err("Review recovery before using party goals".into());
    }
    let path = session.directory.join(FILE);
    let journal = Journal::open(&session.manifest, &path)?;
    let current = Observation::read(session.game, session.revision(), session.newest_save())?;
    if journal
        .events
        .last()
        .is_some_and(|r| !current.follows(&r.observed))
    {
        return Err("The latest save conflicts with the recorded party goal revision".into());
    }
    Ok((journal, current))
}

/// A hypothetical change. Never expose a future token or a receipt.
#[derive(Debug, Serialize)]
pub struct Preview {
    pub schema_version: u8,
    pub session_id: String,
    pub game_id: String,
    pub action: String,
    pub revision: u64,
    pub job: usize,
    pub from_state: State,
    pub proposed_state: State,
    pub previous_target: Option<u8>,
    pub progress: Progress,
    pub events_before: usize,
    pub remaining_receipts_after: usize,
    pub authorizes_input: bool,
    pub preview: bool,
}

pub fn preview(directory: &Path, request: Request) -> Result<Preview> {
    preview_locked(&Session::open(directory)?, request)
}

fn preview_locked(session: &Session, request: Request) -> Result<Preview> {
    let (journal, current) = verified_snapshot(session)?;
    let prior = journal.events.last().cloned();
    let events_before = journal.events.len();
    let (report, bytes) = evaluate(journal, current, request)?;
    if bytes.is_none() {
        return Err("Preview requires a new change. Read current status first".into());
    }
    let last = report.last.ok_or("Missing proposed receipt")?;
    let baseline = prior.as_ref().filter(|r| r.job == last.job);
    Ok(Preview {
        schema_version: 1,
        session_id: report.session_id,
        game_id: report.game_id,
        action: last.request.action,
        revision: report.current.revision,
        job: last.job,
        from_state: prior.as_ref().map_or(State::Idle, |r| r.state),
        proposed_state: last.state,
        previous_target: baseline.map(|r| r.target),
        progress: Progress::between(
            baseline.map_or(&report.current, |r| &r.observed),
            &report.current,
            last.target,
        ),
        events_before,
        remaining_receipts_after: EVENTS - report.events,
        authorizes_input: false,
        preview: true,
    })
}

fn apply(session: &Session, request: Request) -> Result<Report> {
    let path = session.directory.join(FILE);
    let (journal, current) = verified_snapshot(session)?;
    let (report, bytes) = evaluate(journal, current, request)?;
    if let Some(bytes) = bytes {
        durable::replace(&path, &bytes)?;
    }
    Ok(report)
}

fn evaluate(
    mut journal: Journal,
    current: Observation,
    request: Request,
) -> Result<(Report, Option<Vec<u8>>)> {
    let mut hash = digest(&journal)?;
    let mut token = digest(&(&hash, &current))?;
    let duplicate = journal
        .events
        .last()
        .is_some_and(|r| r.request == request && r.observed == current);
    let mut publish = false;
    if request.action == "status" {
        if request.level.is_some() || request.expect.is_some() {
            return Err("Status takes neither level nor expect".into());
        }
    } else if !duplicate {
        if request.expect.as_ref() != Some(&token) {
            return Err(
                "Missing or stale goal token. Read status and review the current save".into(),
            );
        }
        if journal.events.len() >= EVENTS {
            return Err("Party goal journal full".into());
        }
        let event = transition(&journal.events, &request, &current)?;
        journal.events.push(event);
        hash = digest(&journal)?;
        token = digest(&(&hash, &current))?;
        publish = true;
    }
    let last = journal.events.last().cloned();
    let state = last.as_ref().map_or(State::Idle, |r| r.state);
    let report = Report {
        schema_version: 1,
        session_id: journal.session_id.clone(),
        game_id: journal.game_id.clone(),
        state,
        token,
        changed_since_receipt: last.as_ref().is_some_and(|r| r.observed != current),
        current,
        last,
        next: state.actions(journal.events.len()),
        events: journal.events.len(),
        authorizes_input: false,
    };
    if publish {
        let bytes = serde_json::to_vec(&Stored {
            journal,
            digest: hash,
        })?;
        if bytes.len() > LIMIT {
            return Err("Party goal journal too large".into());
        }
        return Ok((report, Some(bytes)));
    }
    Ok((report, None))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{crystal_save, crystal_session};
    use super::*;

    fn request(action: &str, prior: Option<&Report>, level: Option<u8>) -> Request {
        Request {
            action: action.into(),
            expect: prior.map(|r| r.token.clone()),
            level,
        }
    }

    fn prepared(scratch: &crate::testkit::Scratch) -> std::path::PathBuf {
        let rom = scratch.0.join("game.gb");
        fs::write(&rom, game::tests::SYNTHETIC_CRYSTAL).unwrap();
        super::super::prepare(&rom, None, &scratch.0.join("sessions")).unwrap()
    }

    #[test]
    fn unhatched_contents_stay_in_the_journal_and_out_of_public_comparisons() {
        use serde_json::json;
        let scratch = crate::testkit::Scratch::new("private-eggs");
        let dir = prepared(&scratch);
        let session = Session::open(&dir).unwrap();
        let idle = apply(&session, request("status", None, None)).unwrap();
        let mut report = apply(&session, request("start", Some(&idle), Some(20))).unwrap();
        let hidden = Member {
            slot: 1,
            species_index: 155,
            level: 18,
            egg: true,
        };
        let shown = Member {
            slot: 1,
            species_index: 158,
            level: 5,
            egg: false,
        };
        report.current.party = vec![hidden.clone()];
        let r = report.last.as_mut().unwrap();
        r.observed.party = vec![hidden.clone()];
        let private = json!(r);
        assert_eq!(private["observed"]["party"][0]["species_index"], 155);
        assert_eq!(private["observed"]["party"][0]["level"], 18);
        let egg = json!({"slot":1,"egg":true});
        let public = json!(report);
        assert_eq!(public["current"]["party"][0], egg);
        assert_eq!(public["last"]["observed"]["party"][0], egg);
        let mut old = report.current.clone();
        old.party[0].species_index = 152;
        assert!(
            Progress::between(&old, &report.current, 20)
                .slot_changes
                .is_empty()
        );
        old.party[0] = shown.clone();
        let changed = Progress::between(&old, &report.current, 20);
        assert_eq!(json!(changed)["slot_changes"][0]["before"], json!(shown));
        assert_eq!(json!(changed)["slot_changes"][0]["after"], egg);
        let history = HistoryEntry {
            event: 1,
            job: 1,
            action: "check".into(),
            state: State::Active,
            revision: 2,
            previous_revision: Some(1),
            party: vec![hidden],
            previous_target: Some(20),
            progress: changed,
        };
        assert_eq!(json!(history)["party"][0], egg);
        let hatched = Progress::between(&report.current, &old, 20);
        assert_eq!(json!(hatched)["slot_changes"][0]["before"], egg);
        assert_eq!(json!(hatched)["slot_changes"][0]["after"], json!(shown));
    }

    #[test]
    fn latest_only_shows_recorded_party_even_under_the_writer_lock() {
        let scratch = crate::testkit::Scratch::new("goal-observer");
        let dir = prepared(&scratch);
        let read = || latest(&dir).unwrap();
        let empty = read();
        assert!(empty.last.is_none());
        assert_eq!(empty.state, State::Idle);
        assert!(!dir.join("writer.lock").exists());
        assert!(!dir.join(FILE).exists());
        let mut s = Session::open(&dir).unwrap();
        s.persist(&crystal_save(&[(152, [1, 2])])).unwrap();
        let idle = apply(&s, request("status", None, None)).unwrap();
        let active = apply(&s, request("start", Some(&idle), Some(10))).unwrap();
        let before = fs::read(dir.join(FILE)).unwrap();
        s.persist(&crystal_save(&[(155, [3, 4]), (158, [1, 2])]))
            .unwrap();
        let view = read();
        assert_eq!(view.events, 1);
        assert!(!view.authorizes_input);
        let json = serde_json::to_string(&view).unwrap();
        for private in [
            "token",
            "expect",
            "save_sha256",
            "next",
            "current",
            &active.token,
        ] {
            assert!(!json.contains(private));
        }
        let first = view.last.unwrap();
        assert_eq!(first.revision, active.current.revision);
        assert!(first.revision < s.revision());
        assert_eq!(first.party, active.current.party);
        assert_eq!(first.progress.remaining_levels, 7);
        assert_eq!(fs::read(dir.join(FILE)).unwrap(), before);
        let status = apply(&s, request("status", None, None)).unwrap();
        apply(&s, request("pause", Some(&status), None)).unwrap();
        let latest = read().last.unwrap();
        assert_eq!(latest.job, first.job);
        assert_eq!(latest.state, State::Paused);
        assert_eq!(latest.previous_revision, Some(first.revision));
        assert_eq!(latest.progress.slot_changes.len(), 2);
        assert_eq!(latest.progress.remaining_levels, 14);
        assert_eq!(latest.party, status.current.party);
    }

    #[test]
    fn latest_rejects_foreign_damaged_or_oversized_journals() {
        let scratch = crate::testkit::Scratch::new("goal-untrusted");
        let dir = prepared(&scratch);
        let path = dir.join(FILE);
        let mut s = Session::open(&dir).unwrap();
        s.persist(&crystal_save(&[(152, [1, 2])])).unwrap();
        let idle = apply(&s, request("status", None, None)).unwrap();
        apply(&s, request("start", Some(&idle), Some(10))).unwrap();
        let other = prepared(&scratch);
        fs::copy(&path, other.join(FILE)).unwrap();
        assert!(latest(&other).is_err());
        assert!(!other.join("writer.lock").exists());

        // Even with a rebuilt token and envelope an impossible party fails.
        let mut stored: Stored = game::read_json(&path, LIMIT, "test").unwrap();
        let mut event = stored.journal.events.pop().unwrap();
        event.observed.party[0].species_index = 252;
        event.request.expect =
            Some(digest(&(digest(&stored.journal).unwrap(), &event.observed)).unwrap());
        stored.journal.events.push(event);
        stored.digest = digest(&stored.journal).unwrap();
        fs::write(&path, serde_json::to_vec(&stored).unwrap()).unwrap();
        assert!(latest(&dir).is_err());
        fs::write(&path, "{").unwrap();
        assert!(latest(&dir).is_err());
        fs::File::create(&path)
            .unwrap()
            .set_len((LIMIT + 1) as u64)
            .unwrap();
        assert!(latest(&dir).unwrap_err().to_string().contains("exceeds"));
        #[cfg(unix)]
        {
            fs::remove_file(&path).unwrap();
            std::os::unix::fs::symlink(other.join(FILE), &path).unwrap();
            assert!(latest(&dir).is_err());
        }
    }

    #[test]
    fn handback_requires_a_new_observation_and_completion_is_idempotent() {
        let save = crystal_save(&[(152, [1, 2])]);
        let mut s = crystal_session("goal-change", &save);
        let status = || request("status", None, None);
        let idle = apply(&s, status()).unwrap();
        assert!(!s.directory.join(FILE).exists());
        for level in [None, Some(0), Some(101)] {
            assert!(apply(&s, request("start", Some(&idle), level)).is_err());
        }
        let start = request("start", Some(&idle), Some(10));
        let active = apply(&s, start.clone()).unwrap();
        assert_eq!(active.state, State::Active);
        assert_eq!(active, apply(&s, start).unwrap());
        assert!(!active.authorizes_input);
        let paused = apply(&s, request("pause", Some(&active), None)).unwrap();
        assert!(apply(&s, request("check", Some(&paused), None)).is_err());
        let changed = crystal_save(&[(155, [1, 2]), (158, [3, 4])]);
        s.persist(&changed).unwrap();
        assert!(apply(&s, request("resume", Some(&paused), None)).is_err());
        let latest = apply(&s, status()).unwrap();
        assert!(latest.changed_since_receipt);
        assert_eq!(latest.current.party.len(), 2);
        let progress = latest.progress().unwrap();
        assert_eq!(progress.pending_slots, [1, 2]);
        assert_eq!(progress.slot_changes.len(), 2);
        assert_eq!(
            progress.slot_changes[0]
                .before
                .as_ref()
                .unwrap()
                .species_index,
            152
        );
        assert!(progress.slot_changes[1].before.is_none());
        assert_eq!(progress.at_goal, 0);
        assert!(!progress.meets_now);
        let resumed = apply(&s, request("resume", Some(&latest), None)).unwrap();
        assert_eq!(resumed.last.as_ref().unwrap().job, 1);
        assert!(resumed.progress().unwrap().slot_changes.is_empty());
        let cancelled = apply(&s, request("cancel", Some(&resumed), None)).unwrap();
        let again = request("start", Some(&cancelled), Some(3));
        let done = apply(&s, again.clone()).unwrap();
        assert_eq!(done.state, State::Complete);
        assert_eq!(done.events, 5);
        let history = verified_snapshot(&s).unwrap().0.page(None).unwrap();
        assert_eq!(history.entries[0].previous_target, None);
        let entry = &history.entries[2];
        assert_eq!(entry.previous_revision, Some(0));
        assert_eq!(entry.revision, 1);
        assert_eq!(entry.party, latest.current.party);
        assert_eq!(entry.progress.slot_changes, progress.slot_changes);
        let path = s.directory.join(FILE);
        let bytes = fs::read(&path).unwrap();
        assert_eq!(apply(&s, again).unwrap(), done);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(s.newest_save(), changed);
        assert_eq!(s.revision(), 1);
        fs::write(&path, b"{}").unwrap();
        assert!(apply(&s, status()).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{}");
        let path = s.directory.clone();
        drop(s);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn damaged_second_slot_blocks_scoring_a_readable_older_party() {
        use game::gen3::tests::{record, write_slot};
        for game in [game::Game::LeafGreen, game::Game::Emerald] {
            let mut save = game.blank_save();
            write_slot(game, &mut save, 7, &[record(4, 1, 2, 3)]);
            assert!(Observation::read(game, 1, &save).is_ok());
            write_slot(game, &mut save, 8, &[record(5, 1, 2, 3)]);
            save[0] ^= 1;
            assert!(game.inspect_save(&save).is_ok());
            assert!(Observation::read(game, 2, &save).is_err());
        }
    }

    #[test]
    fn recomputing_outer_digest_cannot_hide_a_stale_request() {
        let s = crystal_session("goal-chain", &crystal_save(&[(152, [3, 4])]));
        let status = request("status", None, None);
        let idle = apply(&s, status.clone()).unwrap();
        assert!(idle.progress().is_none());
        let active = apply(&s, request("start", Some(&idle), Some(20))).unwrap();
        apply(&s, request("pause", Some(&active), None)).unwrap();
        let path = s.directory.join(FILE);
        let mut stored: Stored = game::read_json(&path, LIMIT, "test").unwrap();
        stored.journal.events[1].request.expect = Some(idle.token);
        stored.digest = digest(&stored.journal).unwrap();
        fs::write(&path, serde_json::to_vec(&stored).unwrap()).unwrap();
        assert!(apply(&s, status).is_err());
        let dir = s.directory.clone();
        drop(s);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn retarget_keeps_job_and_requires_explicit_completion() {
        let s = crystal_session("retarget", &crystal_save(&[(152, [1, 2])]));
        let idle = apply(&s, request("status", None, None)).unwrap();
        let active = apply(&s, request("start", Some(&idle), Some(90))).unwrap();
        for level in [None, Some(0), Some(90), Some(101)] {
            assert!(apply(&s, request("retarget", Some(&active), level)).is_err());
        }
        let lower = request("retarget", Some(&active), Some(1));
        let changed = apply(&s, lower.clone()).unwrap();
        assert_eq!(changed, apply(&s, lower.clone()).unwrap());
        assert!(changed.progress().unwrap().meets_now);
        assert_eq!(changed.state, State::Active);
        let paused = apply(&s, request("pause", Some(&changed), None)).unwrap();
        assert!(apply(&s, lower).is_err());
        let raised = apply(&s, request("retarget", Some(&paused), Some(3))).unwrap();
        assert_eq!(raised.state, State::Paused);
        assert_eq!(raised.last.as_ref().unwrap().job, 1);
        let done = apply(&s, request("resume", Some(&raised), None)).unwrap();
        assert_eq!(done.state, State::Complete);
        assert!(apply(&s, request("retarget", Some(&done), Some(99))).is_err());
        let page = verified_snapshot(&s).unwrap().0.page(None).unwrap();
        let path = s.directory.clone();
        drop(s);
        assert_eq!(page.entries[1].previous_target, Some(1));
        assert_eq!(page.entries[3].previous_target, Some(90));
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn previews_preserve_receipts_and_reject_stale_changes() {
        let mut s = crystal_session("goal-preview", &crystal_save(&[(152, [1, 2])]));
        let status = || request("status", None, None);
        assert!(preview_locked(&s, status()).is_err());
        let idle = apply(&s, status()).unwrap();
        let start = request("start", Some(&idle), Some(30));
        let proposed = preview_locked(&s, start.clone()).unwrap();
        assert_eq!(proposed.proposed_state, State::Active);
        assert_eq!(proposed.remaining_receipts_after, EVENTS - 1);
        assert!(!s.directory.join(FILE).exists());
        let active = apply(&s, start.clone()).unwrap();
        assert!(preview_locked(&s, start).is_err());
        let pause = request("pause", Some(&active), None);
        assert_eq!(
            preview_locked(&s, pause.clone()).unwrap().proposed_state,
            State::Paused
        );
        assert_eq!(apply(&s, status()).unwrap(), active);
        s.persist(&crystal_save(&[(155, [1, 2])])).unwrap();
        assert!(preview_locked(&s, pause.clone()).is_err());
        assert!(apply(&s, pause).is_err());
        let fresh = apply(&s, status()).unwrap();
        let bytes = fs::read(s.directory.join(FILE)).unwrap();
        for action in ["pause", "cancel", "check", "retarget"] {
            let req = request(action, Some(&fresh), (action == "retarget").then_some(1));
            let preview = preview_locked(&s, req).unwrap();
            assert_eq!(preview.progress.slot_changes.len(), 1);
            assert_eq!(preview.previous_target, Some(30));
            assert_eq!(preview.events_before, 1);
            assert!(!preview.authorizes_input);
            assert!(
                !serde_json::to_string(&preview)
                    .unwrap()
                    .contains(&fresh.token)
            );
            if action == "retarget" {
                assert!(preview.progress.meets_now);
                assert_eq!(preview.proposed_state, State::Active);
            }
        }
        assert_eq!(fs::read(s.directory.join(FILE)).unwrap(), bytes);
        let paused = apply(&s, request("pause", Some(&fresh), None)).unwrap();
        let resume = request("resume", Some(&paused), None);
        let preview = preview_locked(&s, resume.clone()).unwrap();
        assert_eq!(preview.proposed_state, apply(&s, resume).unwrap().state);
        let path = s.directory.clone();
        drop(s);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn history_page_stays_stable_after_an_append() {
        let s = crystal_session("pages", &crystal_save(&[(152, [1, 2])]));
        let page = |before| verified_snapshot(&s).unwrap().0.page(before);
        assert!(page(None).unwrap().entries.is_empty());
        assert!(!s.directory.join(FILE).exists());
        let idle = apply(&s, request("status", None, None)).unwrap();
        let mut report = apply(&s, request("start", Some(&idle), Some(90))).unwrap();
        for _ in 1..12 {
            report = apply(&s, request("check", Some(&report), None)).unwrap();
        }
        for invalid in [0, 1, 13, usize::MAX] {
            assert!(page(Some(invalid)).is_err());
        }
        let recent = page(None).unwrap();
        assert_eq!(recent.entries.len(), 10);
        assert_eq!(recent.entries[0].event, 12);
        assert_eq!(recent.next_before, Some(3));
        apply(&s, request("pause", Some(&report), None)).unwrap();
        let older = page(recent.next_before).unwrap();
        assert_eq!(older.entries.len(), 2);
        assert_eq!(older.entries[0].event, 2);
        assert_eq!(older.entries[1].event, 1);
        assert!(older.next_before.is_none());
        let path = s.directory.clone();
        drop(s);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn journal_reserves_cancellation() {
        assert!(!State::Paused.actions(EVENTS - 2).contains(&"retarget"));
        assert_eq!(State::Active.actions(EVENTS - 1), ["cancel"]);
        assert!(State::Complete.actions(EVENTS - 1).is_empty());
        assert!(State::Cancelled.actions(EVENTS).is_empty());
    }

    #[test]
    fn empty_and_egg_only_parties_do_not_complete() {
        let mut seen = Observation {
            revision: 0,
            save_sha256: String::new(),
            party: vec![],
        };
        assert!(!seen.meets(1));
        let initial = seen.clone();
        assert!(seen.follows(&initial));
        seen.party.push(Member {
            slot: 1,
            species_index: 1,
            level: 5,
            egg: true,
        });
        assert!(!seen.meets(1));
        seen.party.push(Member {
            slot: 2,
            species_index: 2,
            level: 10,
            egg: false,
        });
        assert!(!seen.follows(&initial));
        seen.revision = 1;
        assert!(seen.follows(&initial));
        assert!(!initial.follows(&seen));
        assert!(seen.meets(10));
        assert!(!seen.meets(11));
    }

    #[cfg(unix)]
    #[test]
    fn failed_publication_retains_the_prior_receipt_and_links_are_refused() {
        let s = crystal_session("goal-full", &crystal_save(&[(152, [3, 4])]));
        let status = request("status", None, None);
        let idle = apply(&s, status.clone()).unwrap();
        let active = apply(&s, request("start", Some(&idle), Some(20))).unwrap();
        let pause = request("pause", Some(&active), None);
        durable::record::refuse(Some(FILE));
        let result = apply(&s, pause.clone());
        durable::record::refuse(None);
        assert!(result.is_err());
        assert_eq!(apply(&s, status.clone()).unwrap(), active);
        assert_eq!(apply(&s, pause).unwrap().events, 2);
        let path = s.directory.join(FILE);
        let other = s.directory.join("other");
        fs::rename(&path, &other).unwrap();
        std::os::unix::fs::symlink(&other, &path).unwrap();
        assert!(apply(&s, status).is_err());
        let dir = s.directory.clone();
        drop(s);
        fs::remove_dir_all(dir).unwrap();
    }
}
