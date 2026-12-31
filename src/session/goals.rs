//! One saved-party objective per session. Never drives a game or publishes a save.
use super::{Session, durable, no_link};
use crate::{Result, game};
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::Path};

const FILE: &str = "party-goals.json";
const LIMIT: usize = 2 * 1024 * 1024;
const EVENTS: usize = 1024;
pub const ACTIONS: &[&str] = &["status", "start", "check", "pause", "resume", "cancel"];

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

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Report {
    pub schema_version: u8,
    pub session_id: String,
    pub game_id: String,
    pub state: State,
    pub token: String,
    pub current: Observation,
    pub changed_since_receipt: bool,
    pub last: Option<Receipt>,
    pub next: &'static [&'static str],
    pub events: usize,
    pub authorizes_input: bool,
}

/// A slot comparison never establishes the identity of an individual.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SlotChange {
    pub slot: usize,
    pub before: Option<Member>,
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
        let party = &self.current.party;
        let prior = &last.observed.party;
        let eligible = party.iter().filter(|m| !m.egg).count();
        let mut pending: Vec<_> = party
            .iter()
            .filter(|m| !m.egg && m.level < last.target)
            .collect();
        pending.sort_unstable_by_key(|m| (m.level, m.slot));
        let slot_changes = (0..prior.len().max(party.len()))
            .filter(|&i| prior.get(i) != party.get(i))
            .map(|i| SlotChange {
                slot: i + 1,
                before: prior.get(i).cloned(),
                after: party.get(i).cloned(),
            })
            .collect();
        Some(Progress {
            target: last.target,
            eligible,
            eggs: party.len() - eligible,
            at_goal: eligible - pending.len(),
            remaining_levels: pending
                .iter()
                .map(|m| u16::from(last.target - m.level))
                .sum(),
            meets_now: self.current.meets(last.target),
            pending_slots: pending.iter().map(|m| m.slot).collect(),
            slot_changes,
        })
    }
}

fn digest(value: &impl Serialize) -> Result<String> {
    Ok(game::sha256(&serde_json::to_vec(value)?))
}

impl Journal {
    fn open(session: &Session, path: &Path) -> Result<Self> {
        no_link(path)?;
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Ok(Self {
                    schema_version: 1,
                    session_id: session.manifest.session_id.clone(),
                    game_id: session.game.id().into(),
                    rom_sha256: session.manifest.rom_sha256.clone(),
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
            || j.session_id != session.manifest.session_id
            || j.game_id != session.game.id()
            || j.rom_sha256 != session.manifest.rom_sha256
            || j.events.is_empty()
            || j.events.len() > EVENTS
            || digest(&j)? != stored.digest
        {
            return Err("Invalid or mismatched party goal journal".into());
        }
        j.verify_history()?;
        Ok(j)
    }
    // Replay the original optimistic tokens in linear time. Hash each
    // serialized event once and close a clone of the prefix at each boundary.
    fn verify_history(&mut self) -> Result<()> {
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
                    .any(|(n, m)| m.slot != n + 1 || (!m.egg && !(1..=100).contains(&m.level)))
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
        (_, None, Some(r)) => (r.job, r.target),
        _ => return Err("Only start takes a level".into()),
    };
    let state = match action {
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

fn apply(session: &Session, request: Request) -> Result<Report> {
    if session.recovery().is_some() {
        return Err("Review recovery before using party goals".into());
    }
    let path = session.directory.join(FILE);
    let mut journal = Journal::open(session, &path)?;
    let current = Observation::read(session.game, session.revision(), session.newest_save())?;
    if journal
        .events
        .last()
        .is_some_and(|r| !current.follows(&r.observed))
    {
        return Err("The latest save conflicts with the recorded party goal revision".into());
    }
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
        durable::replace(&path, &bytes)?;
    }
    Ok(report)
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
    fn journal_reserves_cancellation() {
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
