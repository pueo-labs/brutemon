//! One replaceable sample per observed worker. Rendering, serialization
//! and a slow reader never run on the worker or under a UI lock.
use super::{Cursor, Kind, Packet, Policy, Result, World};
use crate::{
    game::{self, Game},
    protocol::{Command, Reply},
    routine::WorkerDriver,
};
use std::{
    path::Path,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const PERIOD: Duration = Duration::from_millis(200);
const REFRESH: Duration = Duration::from_secs(5);

pub(super) fn new_id() -> Result<String> {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let identity = (
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed),
    );
    Ok(game::sha256(format!("{identity:?}").as_bytes())[..32].to_owned())
}

struct Sample {
    cursor: Cursor,
    memory: Vec<u8>,
    rebase: bool,
}

#[derive(Default)]
struct Pending {
    latest: Option<Sample>,
    closed: bool,
}

impl Pending {
    // Replacing the last sample must not hide a failed observation or
    // controller handoff. The next readable sample replaces the full view.
    fn replace(&mut self, mut sample: Sample) {
        sample.rebase |= self.latest.as_ref().is_some_and(|old| old.rebase);
        self.latest = Some(sample);
    }
}

type Slot = Arc<(Mutex<Pending>, Condvar)>;

pub(crate) struct Feed {
    slot: Slot,
    done: mpsc::Receiver<()>,
    stream_id: String,
    last: Option<Cursor>,
    // A single observed frame after a gap only primes the worker's pair.
    primed: bool,
}

impl Feed {
    pub(crate) fn open(
        session: &Path,
        sink: impl FnMut(&Packet) -> std::io::Result<()> + Send + 'static,
    ) -> Result<Self> {
        let path = session.join("game.gb");
        if !std::fs::symlink_metadata(&path)?.file_type().is_file() {
            return Err("A regular session ROM is required to observe play".into());
        }
        let rom = game::read_bounded(&path, game::MAX_ROM_SIZE, "ROM")?;
        let game = Game::identify(&rom)?;
        Self::spawn(game, rom, sink)
    }

    fn spawn(
        game: Game,
        rom: Vec<u8>,
        sink: impl FnMut(&Packet) -> std::io::Result<()> + Send + 'static,
    ) -> Result<Self> {
        let stream_id = new_id()?;
        let slot = Arc::new((Mutex::new(Pending::default()), Condvar::new()));
        let source = Arc::clone(&slot);
        let (finished, done) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("world-view".into())
            .spawn(move || {
                serve(source, game, &rom, sink);
                let _ = finished.send(());
            })?;
        Ok(Self {
            slot,
            done,
            stream_id,
            last: None,
            primed: false,
        })
    }

    pub(crate) fn observe(&mut self, command: &Command, reply: &Reply) {
        let header = &reply.header;
        if matches!(command, Command::Stop) {
            self.close();
            return;
        }
        let interrupted = header.error.is_some()
            || header.save_error.is_some()
            || header.recovery.is_some()
            || matches!(
                command,
                Command::Control { .. } | Command::Restore { .. } | Command::Rewind { .. }
            );
        let mut reset = interrupted;
        if interrupted {
            self.primed = false;
        } else if let Command::Run {
            segments, observe, ..
        } = command
        {
            let priming = !self.primed && Command::schedule_frames(segments).ok() == Some(1);
            reset = *observe && reply.memory.is_empty() && !priming;
            self.primed = *observe;
        }
        if !reset
            && reply.memory.is_empty()
            && self.last.as_ref().is_none_or(|prior| {
                prior.game_id == header.game_id
                    && prior.epoch == header.epoch
                    && prior.owner == header.owner
                    && prior.revision == header.revision
            })
        {
            return;
        }
        let cursor = Cursor {
            stream_id: self.stream_id.clone(),
            game_id: header.game_id.clone(),
            sequence: 1,
            epoch: header.epoch,
            revision: header.revision,
            owner: header.owner,
            frame: header.frame,
            policy: Policy::MemoryAssisted,
        };
        self.last = Some(cursor.clone());
        let sample = Sample {
            cursor,
            rebase: reset || reply.memory.is_empty(),
            memory: if reset { vec![] } else { reply.memory.clone() },
        };
        let mut pending = self.slot.0.lock().unwrap();
        if !pending.closed {
            pending.replace(sample);
            self.slot.1.notify_one();
        }
    }

    pub(crate) fn close(&self) {
        self.slot.0.lock().unwrap().closed = true;
        self.slot.1.notify_one();
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.close();
        // Give a fast reader the last sample. A disconnected or stalled
        // reader must never prevent worker shutdown or save publication.
        let _ = self.done.recv_timeout(Duration::from_millis(250));
    }
}

fn next(slot: &Slot, last: Option<Instant>) -> Option<Sample> {
    let (pending, wake) = &**slot;
    let mut pending = pending.lock().unwrap();
    loop {
        if pending.closed {
            return pending.latest.take();
        }
        if pending.latest.is_none() {
            pending = wake.wait(pending).unwrap();
        } else if let Some(left) = last.and_then(|time| PERIOD.checked_sub(time.elapsed())) {
            pending = wake.wait_timeout(pending, left).unwrap().0;
        } else {
            return pending.latest.take();
        }
    }
}

fn serve(slot: Slot, game: Game, rom: &[u8], mut sink: impl FnMut(&Packet) -> std::io::Result<()>) {
    let mut previous: Option<World> = None;
    let mut last: Option<Cursor> = None;
    let mut sampled = None;
    let mut refreshed = Instant::now();
    while let Some(Sample {
        mut cursor,
        memory,
        rebase,
    }) = next(&slot, sampled)
    {
        // Cap decoding too, even when a motionless scene produces no delta.
        sampled = Some(Instant::now());
        if cursor.game_id != game.id() {
            break;
        }
        if let Some(prior) = &last {
            cursor.sequence = prior.sequence + 1;
        }
        let world = if game.gen3() {
            super::advance::project(game, &memory)
                .and_then(|sections| World::checked(cursor.clone(), sections))
        } else {
            WorkerDriver::decode_samples(game, cursor.frame, &memory, Some(rom))
                .and_then(|obs| World::capture(cursor.clone(), &obs))
        };
        let packet = match world {
            Ok(world) => {
                let base = previous
                    .as_ref()
                    .filter(|_| !rebase && refreshed.elapsed() < REFRESH);
                let Some(packet) = Packet::between(base, &world) else {
                    continue;
                };
                if packet.kind == Kind::Snapshot {
                    refreshed = Instant::now();
                }
                previous = Some(world);
                packet
            }
            Err(_) => {
                if previous.take().is_none() {
                    continue;
                }
                Packet::new(cursor.clone(), Kind::Reset)
            }
        };
        if sink(&packet).is_err() {
            return;
        }
        last = Some(cursor);
    }
    if let Some(mut cursor) = last {
        cursor.sequence += 1;
        let _ = sink(&Packet::new(cursor, Kind::Closed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::Owner;

    fn disconnected_feed() -> (Feed, Reply) {
        let feed = Feed {
            slot: Arc::new((Mutex::new(Pending::default()), Condvar::new())),
            done: mpsc::sync_channel(1).1,
            stream_id: "local".into(),
            last: None,
            primed: false,
        };
        let reply = Reply {
            header: serde_json::from_value(serde_json::json!({
                "protocol": crate::protocol::VERSION, "game_id": Game::Crystal.id(),
                "frame": 1, "epoch": 1, "owner": Owner::Agent, "title_byte": 0,
                "pixel_bytes": 0, "memory_bytes": 2, "audio_frames": 0, "revision": 1
            }))
            .unwrap(),
            pixels: vec![],
            memory: vec![1, 2],
            audio: vec![],
        };
        (feed, reply)
    }

    fn run(frames: u16, observe: bool) -> Command {
        Command::Run {
            segments: vec![crate::protocol::Segment { keys: 0, frames }],
            epoch: 1,
            owner: Owner::Agent,
            video: true,
            observe,
        }
    }

    #[test]
    fn one_speed_desktop_priming_keeps_the_previous_world() {
        let (mut feed, mut reply) = disconnected_feed();
        for tick in 0..62 {
            let phase = tick % 30;
            reply.header.frame = tick + 1;
            reply.memory = if phase == 1 { vec![1, 2] } else { vec![] };
            reply.header.memory_bytes = reply.memory.len();
            feed.observe(&run(1, phase < 2), &reply);
            let sample = feed.slot.0.lock().unwrap().latest.take();
            if phase == 1 {
                assert!(!sample.unwrap().rebase);
            } else {
                assert!(sample.is_none(), "unexpected record at tick {tick}");
            }
        }
        // A third adjacent request must already have a pair.
        reply.header.frame += 1;
        reply.header.memory_bytes = 0;
        reply.memory.clear();
        feed.observe(&run(1, true), &reply);
        assert!(feed.slot.0.lock().unwrap().latest.take().unwrap().rebase);
    }

    #[test]
    fn an_unexpected_missing_sample_invalidates_even_an_unchanged_owner() {
        let (mut feed, mut reply) = disconnected_feed();
        feed.observe(&run(1, true), &reply);
        assert!(!feed.slot.0.lock().unwrap().latest.take().unwrap().rebase);
        reply.header.frame += 1;
        reply.header.memory_bytes = 0;
        reply.memory.clear();
        feed.observe(&run(1, false), &reply);
        assert!(feed.slot.0.lock().unwrap().latest.is_none());
        reply.header.frame += 1;
        feed.observe(&run(2, true), &reply);
        let reset = feed.slot.0.lock().unwrap().latest.take().unwrap();
        assert!(reset.rebase);
        assert_eq!(reset.cursor.frame, 3);
        assert!(reset.memory.is_empty());
    }

    #[test]
    fn a_coalesced_reset_still_invalidates_the_base() {
        let sample = |frame, rebase| Sample {
            cursor: Cursor {
                stream_id: "local".into(),
                game_id: Game::Crystal.id().into(),
                sequence: 1,
                epoch: 1,
                revision: 0,
                owner: Owner::Agent,
                frame,
                policy: Policy::MemoryAssisted,
            },
            memory: Vec::new(),
            rebase,
        };
        let mut pending = Pending::default();
        pending.replace(sample(1, true));
        pending.replace(sample(3, false));
        pending.replace(sample(5, false));
        let latest = pending.latest.take().unwrap();
        assert_eq!(latest.cursor.frame, 5);
        assert!(latest.rebase);
        pending.replace(sample(7, false));
        assert!(!pending.latest.unwrap().rebase);
    }
}
