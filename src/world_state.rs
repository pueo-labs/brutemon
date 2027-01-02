//! The co-player's view of facts the worker has already sampled. Receiving
//! an update never grants input. Decisions must reconstruct a fresh local view.
use crate::{
    Result,
    control::Owner,
    game::Game,
    observation::{Observation, Policy, SCHEMA_VERSION as OBSERVATION_SCHEMA},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

mod advance;
pub mod calendar;
pub mod decisions;
mod feed;
mod sections;
mod validation;
pub(crate) use feed::Feed;

pub const MAX_BYTES: usize = 16 * 1024;
pub const SCHEMA_VERSION: u8 = 2;
pub const PREFIX: &str = "@world ";
/// Five seconds between normal replacement views, plus one second for
/// transport. Process heartbeats and diagnostic lines never extend this.
pub const MAX_AGE: Duration = Duration::from_secs(6);
pub const INVALIDATED: &str = "@world-invalid";
type Sections = BTreeMap<String, Value>;

/// An opaque ID for a single worker lifetime keeps the session path and
/// persistent player identifiers out of the stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cursor {
    pub stream_id: String,
    pub game_id: String,
    pub sequence: u64,
    pub epoch: u64,
    pub revision: u64,
    pub owner: Owner,
    pub frame: u64,
    pub policy: Policy,
}

/// A separate, lossless sequence for decisions local to the worker's
/// supervisor. Never derive this from the rate-limited display stream.
pub(crate) struct Turns {
    id: String,
    count: u64,
    pub current: Option<Cursor>,
}

impl Turns {
    pub(crate) fn new() -> Result<Self> {
        Ok(Self {
            id: feed::new_id()?,
            count: 0,
            current: None,
        })
    }

    pub(crate) fn update(&mut self, reply: Option<&crate::protocol::Reply>) {
        self.current = None;
        let Some(reply) = reply else { return };
        let h = &reply.header;
        if h.error.is_some()
            || h.save_error.is_some()
            || h.recovery.is_some()
            || h.owner == Owner::Paused
            || reply.memory.is_empty()
        {
            return;
        }
        let Some(sequence) = self.count.checked_add(1) else {
            return;
        };
        self.count = sequence;
        self.current = Some(Cursor {
            stream_id: self.id.clone(),
            game_id: h.game_id.clone(),
            sequence,
            owner: h.owner,
            epoch: h.epoch,
            frame: h.frame,
            revision: h.revision,
            policy: Policy::MemoryAssisted,
        });
    }
}

impl Cursor {
    fn validate(&self) -> Result<()> {
        if !(1..=64).contains(&self.stream_id.len())
            || !self
                .stream_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            || self.sequence == 0
            || Game::from_id(&self.game_id).is_none()
        {
            return Err("Unsupported world identity".into());
        }
        Ok(())
    }

    fn follows(&self, prior: &Self) -> bool {
        self.stream_id == prior.stream_id
            && self.game_id == prior.game_id
            && self.policy == prior.policy
            && self.epoch == prior.epoch
            && self.owner == prior.owner
            && self.revision >= prior.revision
            && self.frame > prior.frame
            && prior.sequence.checked_add(1) == Some(self.sequence)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct World {
    pub cursor: Cursor,
    pub sections: Sections,
}

impl World {
    pub fn capture(cursor: Cursor, observation: &Observation) -> Result<Self> {
        if Game::from_id(&cursor.game_id).is_none_or(|g| g.gen3())
            || observation.schema_version != OBSERVATION_SCHEMA
            || observation.game_id != cursor.game_id
            || observation.frame != cursor.frame
            || observation.policy != cursor.policy
        {
            return Err("Observation does not match the current world cursor".into());
        }
        Self::checked(cursor, sections::project(observation)?)
    }

    fn checked(cursor: Cursor, sections: Sections) -> Result<Self> {
        cursor.validate()?;
        if cursor.owner == Owner::Paused {
            return Err("Paused world has no live observation".into());
        }
        if !complete(&sections) || serde_json::to_vec(&sections)?.len() > MAX_BYTES - 1024 {
            return Err("World projection is incomplete or too large".into());
        }
        Ok(Self { cursor, sections })
    }
}

fn complete(sections: &Sections) -> bool {
    sections.len() == sections::KEYS.len()
        && sections::KEYS.iter().all(|k| sections.contains_key(*k))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Snapshot,
    Delta,
    Reset,
    Closed,
}

/// Replace whole sections, including explicit nulls. Arrays are never
/// patched by position. Deltas refer to the last emitted sequence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Packet {
    pub schema_version: u8,
    pub kind: Kind,
    pub cursor: Cursor,
    pub base_sequence: Option<u64>,
    #[serde(deserialize_with = "read_sections")]
    pub sections: Sections,
    pub authorizes_input: bool,
}

// Section names are replacement instructions. A duplicate could make two
// clients retain different values for the same world sequence.
fn read_sections<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> std::result::Result<Sections, D::Error> {
    use serde::de::{Error, MapAccess, Visitor};
    struct ReadSections;

    impl<'de> Visitor<'de> for ReadSections {
        type Value = Sections;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("distinct world sections")
        }

        fn visit_map<A: MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Sections, A::Error> {
            let mut sections = Sections::new();
            while let Some(key) = map.next_key::<String>()? {
                if !sections::KEYS.contains(&key.as_str()) || sections.contains_key(&key) {
                    return Err(A::Error::custom("Duplicate or unknown world section"));
                }
                sections.insert(key, map.next_value::<validation::WireValue>()?.0);
            }
            Ok(sections)
        }
    }
    input.deserialize_map(ReadSections)
}

impl Packet {
    fn new(cursor: Cursor, kind: Kind) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            kind,
            cursor,
            base_sequence: None,
            sections: Sections::new(),
            authorizes_input: false,
        }
    }

    fn between(old: Option<&World>, new: &World) -> Option<Self> {
        let mut packet = Self::new(new.cursor.clone(), Kind::Snapshot);
        if let Some(old) = old.filter(|old| new.cursor.follows(&old.cursor)) {
            packet.kind = Kind::Delta;
            packet.base_sequence = Some(old.cursor.sequence);
            for (key, value) in &new.sections {
                if old.sections.get(key) != Some(value) {
                    packet.sections.insert(key.clone(), value.clone());
                }
            }
            if packet.sections.is_empty() && old.cursor.revision == new.cursor.revision {
                return None;
            }
        } else {
            packet.sections.clone_from(&new.sections);
        }
        Some(packet)
    }
}

/// One cache per attached worker. Invalid input immediately clears the view.
/// Keep the high-water mark even after a gap. A different stream requires a
/// new cache. This is a display helper, never a source of trusted decisions.
#[derive(Default)]
pub struct Cache {
    latest: Option<World>,
    observed: Option<Instant>,
    high_water: Option<Cursor>,
    closed: bool,
}

impl Cache {
    /// A local receive deadline, independent of emulator or game time.
    pub fn latest(&self) -> Option<&World> {
        self.latest
            .as_ref()
            .filter(|_| self.observed.is_some_and(|at| at.elapsed() < MAX_AGE))
    }

    /// Forget every field without accepting an older sequence again.
    pub fn invalidate(&mut self) {
        self.latest = None;
        self.observed = None;
    }

    /// Consume the JSON bytes after PREFIX. On failure wait for a newer
    /// snapshot before displaying anything else.
    pub fn apply(&mut self, bytes: &[u8]) -> Result<()> {
        self.accept(bytes).map(|_| ())
    }

    /// A relay forwards the parsed value only, never the raw input line.
    pub fn accept(&mut self, bytes: &[u8]) -> Result<Packet> {
        let now = Instant::now();
        let previous = self.latest.take().filter(|_| {
            self.observed
                .take()
                .is_some_and(|at| now.saturating_duration_since(at) < MAX_AGE)
        });
        if self.closed || bytes.len() > MAX_BYTES {
            return Err("World stream is closed or record is oversized".into());
        }
        let packet: Packet = serde_json::from_slice(bytes)?;
        let cursor = packet.cursor.clone();
        cursor.validate()?;
        if packet.schema_version != SCHEMA_VERSION
            || packet.authorizes_input
            || self.high_water.as_ref().is_some_and(|prior| {
                cursor.stream_id != prior.stream_id
                    || cursor.game_id != prior.game_id
                    || cursor.policy != prior.policy
                    || cursor.sequence <= prior.sequence
                    || cursor.epoch < prior.epoch
                    || cursor.epoch == prior.epoch
                        && (cursor.frame < prior.frame
                            || cursor.owner != prior.owner
                            || cursor.revision < prior.revision)
            })
        {
            return Err("Stale or mismatched world stream".into());
        }
        self.high_water = Some(cursor.clone());
        let game = Game::from_id(&cursor.game_id).ok_or("Unknown world game")?;
        validation::validate(game, &packet.sections)?;
        match packet.kind {
            Kind::Snapshot
                if complete(&packet.sections)
                    && packet.base_sequence.is_none()
                    && cursor.owner != Owner::Paused =>
            {
                self.latest = Some(World {
                    cursor,
                    sections: packet.sections.clone(),
                });
            }
            Kind::Delta => {
                let mut world = previous.ok_or("A world snapshot is required")?;
                if !cursor.follows(&world.cursor)
                    || packet.base_sequence != Some(world.cursor.sequence)
                {
                    return Err("World update gap. Wait for a new snapshot".into());
                }
                world.sections.extend(packet.sections.clone());
                world.cursor = cursor;
                if serde_json::to_vec(&world)?.len() > MAX_BYTES {
                    return Err("Updated world exceeds the size limit".into());
                }
                self.latest = Some(world);
            }
            Kind::Reset | Kind::Closed
                if packet.base_sequence.is_none() && packet.sections.is_empty() =>
            {
                self.closed = packet.kind == Kind::Closed;
            }
            _ => return Err("Invalid world record".into()),
        }
        self.observed = self.latest.as_ref().map(|_| now);
        Ok(packet)
    }
}

#[cfg(test)]
mod tests;
