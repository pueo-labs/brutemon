//! Two independent private sessions receive the same commands. Only the second
//! has a world listener. Never print private observations or checkpoint bytes.
use pokebrute::{
    Result,
    client::Client,
    control::Owner,
    game::{
        Game, emerald_live::decode_emerald_snapshot, leafgreen_live::decode_leafgreen_snapshot,
    },
    observation::{Observation, Policy, Scene},
    protocol::Segment,
    routine::{self, Driver, START, WorkerDriver},
    session,
    world_state::{Cache, Kind, MAX_BYTES, Packet, World},
};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

#[path = "support/scratch.rs"]
mod scratch;

const LABEL: &str = "private-stream-anchor";
const WAIT: Duration = Duration::from_secs(60);
const SAMPLE: [Segment; 1] = [Segment { keys: 0, frames: 4 }];

fn backend() -> PathBuf {
    env::var_os("POKEBRUTE_BACKEND")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let directory = if cfg!(windows) {
                "build/native/Release"
            } else {
                "build/native"
            };
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(directory)
                .join(format!(
                    "{}pokebrute_runtime{}",
                    env::consts::DLL_PREFIX,
                    env::consts::DLL_SUFFIX
                ))
        })
}

struct Pair<'a> {
    control: WorkerDriver<'a>,
    watched: WorkerDriver<'a>,
    saved_slots: usize,
}

impl Driver for Pair<'_> {
    fn run(&mut self, segments: &[Segment]) -> Result<Observation> {
        let control = self.control.run(segments)?;
        let watched = self.watched.run(segments)?;
        assert_eq!(control.frame, watched.frame);
        assert!(control == watched, "observations diverged");
        self.compare();
        Ok(watched)
    }

    fn frames(&self) -> u64 {
        self.watched.frames()
    }
}

impl Pair<'_> {
    fn compare(&self) {
        assert_eq!(self.control.frames(), self.watched.frames());
        assert_eq!(self.control.epoch, self.watched.epoch);
        assert!(
            self.control.memory() == self.watched.memory(),
            "worker memory diverged"
        );
    }

    fn play(&mut self, segments: &[Segment]) -> Result<()> {
        self.control.play(segments)?;
        self.watched.play(segments)?;
        self.compare();
        Ok(())
    }

    fn compare_checkpoints(&mut self) -> Result<(String, String)> {
        let a = self.control.checkpoint(LABEL)?;
        let b = self.watched.checkpoint(LABEL)?;
        for file in ["state.bin", "save.sav"] {
            let read = |client: &Client, id: &str| {
                fs::read(client.session().join("checkpoints").join(id).join(file))
            };
            let expected = read(self.control.client, &a)?;
            assert!(!expected.is_empty());
            assert!(
                expected == read(self.watched.client, &b)?,
                "telemetry changed {file}"
            );
        }
        Ok((a, b))
    }

    fn continue_gba(&mut self) -> Result<()> {
        let leaf = self.watched.game == Game::LeafGreen;
        let (limit, accept) = if leaf { (80, 20) } else { (60, 25) };
        for step in 0..limit {
            let keys = if step < accept { 1 } else { 2 };
            self.play(&[
                Segment { keys, frames: 4 },
                Segment {
                    keys: 0,
                    frames: 24,
                },
            ])?;
            let bytes = self.watched.memory();
            let ready = if leaf {
                decode_leafgreen_snapshot(bytes)
                    .is_some_and(|s| s.control && s.in_overworld && s.place.is_some())
            } else {
                decode_emerald_snapshot(bytes)
                    .is_some_and(|s| s.control && s.in_overworld && s.place.is_some())
            };
            if ready {
                return Ok(());
            }
        }
        Err("GBA progress fixture did not reach free control".into())
    }
}

struct Reader {
    packets: mpsc::Receiver<Packet>,
    cache: Cache,
    release: mpsc::Sender<()>,
}

impl Reader {
    fn attach(client: &mut Client) -> Result<Self> {
        let (send, packets) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let mut reset = false;
        client.watch_world(move |packet| {
            send.send(packet.clone())
                .map_err(|_| io::ErrorKind::BrokenPipe)?;
            // Stall at the first post-restore view. Shutdown and saving must not
            // require another callback or acknowledgement from the observer.
            if reset && packet.kind == Kind::Snapshot {
                wait.recv_timeout(WAIT)
                    .map_err(|_| io::ErrorKind::TimedOut)?;
                reset = false;
            }
            if packet.kind == Kind::Reset {
                reset = true;
            }
            Ok(())
        })?;
        Ok(Self {
            packets,
            cache: Cache::default(),
            release,
        })
    }

    fn receive(&mut self, game: Game, epoch: u64) -> Result<Packet> {
        let packet = self.packets.recv_timeout(WAIT)?;
        assert_eq!(packet.cursor.game_id, game.id());
        assert_eq!(packet.cursor.epoch, epoch);
        assert_eq!(packet.cursor.owner, Owner::Agent);
        assert_eq!(packet.cursor.policy, Policy::MemoryAssisted);
        assert!(!packet.authorizes_input);
        let text = serde_json::to_string(&packet)?;
        assert!(text.len() <= MAX_BYTES);
        for key in [
            LABEL,
            "trainer_id",
            "nickname",
            "screen_text",
            "cursor_line",
            "state.bin",
            "save.sav",
            "progress.sav",
            "sha256",
            "brutemon-test-",
        ] {
            assert!(!text.contains(key), "private data in world stream");
        }
        self.cache.apply(text.as_bytes())?;
        Ok(packet)
    }

    fn view(&mut self, driver: &WorkerDriver<'_>, frame: u64) -> Result<Kind> {
        let packet = self.receive(driver.game, driver.epoch)?;
        assert_eq!(packet.cursor.frame, frame);
        assert_eq!(Some(packet.cursor.revision), driver.client.revision());
        assert!(self.cache.latest().is_some());
        Ok(packet.kind)
    }
}

fn verify_gba(view: &World, driver: &WorkerDriver<'_>) {
    let sections = &view.sections;
    let inventory = &sections["inventory"];
    let (place, money, party) = if driver.game == Game::LeafGreen {
        let live = decode_leafgreen_snapshot(driver.memory()).unwrap();
        let bag = live.bag.expect("fixture with full-width inventory");
        assert!(
            bag.key_items
                .iter()
                .chain(&bag.tm_hms)
                .any(|item| item.item_id > 255)
        );
        let keys: Vec<_> = bag.key_items.iter().map(|s| s.item_id).collect();
        assert!(inventory["key_items"] == serde_json::json!(keys));
        assert_eq!(
            inventory["tm_hms"].as_array().unwrap().len(),
            bag.tm_hms.len()
        );
        for (index, machine) in bag.tm_hms.iter().enumerate() {
            assert_eq!(inventory["tm_hms"][index]["item"], machine.item_id);
            assert_eq!(inventory["tm_hms"][index]["count"], machine.quantity);
        }
        (live.place, live.money, live.party)
    } else {
        let live = decode_emerald_snapshot(driver.memory()).unwrap();
        // This fixture has an inconsistent bag key. No fabricated empty pockets.
        assert!(live.bag.is_none());
        for pocket in ["items", "balls", "key_items", "tm_hms", "berries"] {
            assert!(inventory[pocket].is_null());
        }
        (live.place, live.money, live.party)
    };
    let loc = place.unwrap();
    assert_eq!(sections["map"]["group"], loc.map.0);
    assert_eq!(sections["map"]["id"], loc.map.1);
    assert_eq!(sections["position"]["x"], loc.x);
    assert_eq!(sections["position"]["y"], loc.y);
    // A stable but out-of-range decrypted amount is still unread.
    assert!(inventory["money"] == serde_json::json!(money.filter(|&m| m <= 999_999)));
    assert_eq!(sections["scene"]["accepts_movement"], true);
    if let Some(party) = party {
        assert_eq!(sections["roster"].as_array().unwrap().len(), party.len());
        for (index, detail) in party.iter().enumerate() {
            let member = &sections["roster"][index];
            if detail.member.egg {
                assert_eq!(member, &serde_json::json!({"egg":true}));
                continue;
            }
            assert_eq!(member["species_index"], detail.member.species_index);
            assert!(member["moves"] == serde_json::json!(detail.moves));
            assert_eq!(member["held_item"], detail.held_item);
        }
    }
}

fn overworld(pair: &mut Pair<'_>, reader: &mut Reader, frame: u64) -> Result<()> {
    let obs = if pair.watched.game.gen3() {
        pair.play(&SAMPLE)?;
        None
    } else {
        Some(pair.run(&SAMPLE)?)
    };
    assert_eq!(reader.view(&pair.watched, frame)?, Kind::Snapshot);
    let view = reader.cache.latest().unwrap();
    let sections = &view.sections;
    assert_eq!(sections["scene"]["kind"], "overworld");
    assert_eq!(sections["battle"]["active"], false);
    assert!(sections["player"]["badges"].is_object());
    if pair.watched.game == Game::Crystal {
        let clock = obs
            .as_ref()
            .unwrap()
            .game_clock
            .expect("paired Crystal clock");
        let calendar = &sections["calendar"];
        assert_eq!(calendar["hour"], clock.hour);
        assert_eq!(calendar["minute"], clock.minute);
        assert_eq!(calendar["weekday"], serde_json::json!(clock.weekday));
        assert!(calendar["event_availability"].is_null());
    } else {
        assert!(sections["calendar"].is_null());
    }
    if let Some(obs) = obs {
        assert_eq!(obs.scene, Scene::Overworld);
        assert!(
            *view == World::capture(view.cursor.clone(), &obs)?,
            "observation and listener differ"
        );
        let loc = obs.location.as_ref().unwrap();
        assert_eq!(sections["map"]["id"], loc.map_id);
        assert!(sections["map"]["name"].is_string());
        assert_eq!(sections["position"]["x"], loc.x);
        assert_eq!(sections["position"]["y"], loc.y);
        let player = obs.player.as_ref().unwrap();
        assert!(sections["inventory"]["money"] == player.money);
        if !player.name.is_empty() {
            let quoted = serde_json::to_string(&player.name)?;
            assert!(
                !serde_json::to_string(sections)?.contains(&quoted),
                "private trainer label escaped"
            );
        }
        assert_eq!(sections["navigation"].as_array().unwrap().len(), 9);
        let count = obs.party.as_ref().unwrap().len();
        // Crystal's pre-starter progress save legitimately has no members.
        // The listener must show an empty array, never an unread party.
        assert_eq!(count, pair.saved_slots);
        assert_eq!(sections["roster"].as_array().unwrap().len(), count);
        assert_eq!(sections["party_status"].as_array().unwrap().len(), count);
    } else {
        verify_gba(view, &pair.watched);
    }
    Ok(())
}

fn compare(game: Game, rom: &Path, save: &Path) -> Result<()> {
    let scratch = scratch::Scratch::new();
    let spawn = || {
        let dir = session::prepare(rom, Some(save), &scratch.0)?;
        Client::spawn_headless(Path::new(env!("CARGO_BIN_EXE_pokebrute")), &dir, &backend())
    };
    let mut baseline = spawn()?;
    let mut watched = spawn()?;
    let source = fs::read(save)?;
    let summary = game.inspect_save(pokebrute::game::cartridge_sram(&source)?)?;
    let mut pair = Pair {
        control: WorkerDriver::start(&mut baseline)?,
        watched: WorkerDriver::start(&mut watched)?,
        saved_slots: summary
            .gen3_party
            .as_ref()
            .map_or(summary.party.len(), Vec::len),
    };
    assert_eq!(pair.control.game, game);
    assert_eq!(pair.watched.game, game);
    if game.gen3() {
        pair.continue_gba()?;
    } else {
        let ready = routine::continue_saved_game(&mut pair, 8000)?;
        assert_eq!(ready.scene, Scene::Overworld);
        assert_eq!(ready.frame, pair.frames());
    }

    // Attach at free control. The next eight frames have no paired sample.
    let mut reader = Reader::attach(pair.watched.client)?;
    pair.control.idle(8)?;
    pair.watched.idle(8)?;
    let anchor = pair.frames() + 4;
    overworld(&mut pair, &mut reader, anchor)?;
    let (a, b) = pair.compare_checkpoints()?;
    let old_epoch = pair.watched.epoch;
    if game.gen3() {
        pair.control.idle(20)?;
        pair.watched.idle(20)?;
    } else {
        let menu = pair.run(&[
            Segment {
                keys: u16::from(START),
                frames: 6,
            },
            Segment {
                keys: 0,
                frames: 60,
            },
        ])?;
        assert_ne!(menu.scene, Scene::Overworld);
        // A slow filesystem can span the periodic full-refresh interval.
        let kind = reader.view(&pair.watched, menu.frame)?;
        assert!(matches!(kind, Kind::Delta | Kind::Snapshot));
        let view = reader.cache.latest().unwrap();
        assert!(*view == World::capture(view.cursor.clone(), &menu)?);
        assert!(view.sections["navigation"].is_null());
        let cursor = menu.menu.expect("visible Start cursor");
        assert_eq!(
            view.sections["scene"]["menu"],
            serde_json::json!({
                "current_item":cursor.current_item, "max_item":(game != Game::Crystal).then_some(cursor.max_item), "evidence":"cursor_only",
            })
        );
        eprintln!("{}: {kind:?} after Start, {:?}", game.id(), menu.scene);
    }
    pair.control.restore(&a)?;
    pair.watched.restore(&b)?;
    let epoch = pair.watched.epoch;
    assert!(epoch > old_epoch);
    let reset = reader.receive(game, epoch)?;
    assert_eq!(reset.kind, Kind::Reset);
    assert_eq!(reset.cursor.frame, anchor);
    assert!(reader.cache.latest().is_none());
    overworld(&mut pair, &mut reader, anchor + 4)?;

    // All three existing observations can proceed while the reader is stalled.
    for _ in 0..3 {
        pair.play(&SAMPLE)?;
    }
    pair.compare_checkpoints()?;
    let frames = pair.frames();
    pair.control.client.stop()?;
    pair.watched.client.stop()?;
    reader.release.send(())?;
    // The one replaceable slot may deliver its latest sample before close.
    let last = reader.receive(game, epoch)?;
    if last.kind != Kind::Closed {
        assert_eq!(last.cursor.frame, anchor + 16);
        assert_eq!(reader.receive(game, epoch)?.kind, Kind::Closed);
    }
    assert!(reader.cache.latest().is_none());
    eprintln!(
        "{}: {frames} scheduled frames, checkpoint and save equality verified",
        game.id()
    );
    Ok(())
}

fn fixture(game: Game, directory: &str, rom: &str) -> Result<()> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(".local/fixtures")
        .join(directory);
    let fixture = |kind: &str, name: &str| {
        env::var_os(format!(
            "POKEBRUTE_{}_{kind}",
            directory.to_ascii_uppercase()
        ))
        .map(PathBuf::from)
        .unwrap_or_else(|| source.join(name))
    };
    let save = fixture("SAVE", "progress.sav");
    let original = fs::read(&save)?;
    compare(game, &fixture("ROM", rom), &save)?;
    assert!(fs::read(&save)? == original, "source save changed");
    Ok(())
}

#[test]
#[ignore = "Requires private Red, Blue, Yellow and Crystal progress fixtures and the trusted bridge"]
fn world_subscription_does_not_drive_or_change_the_game() -> Result<()> {
    fixture(Game::Crystal, "crystal", "crystal.gbc")?;
    fixture(Game::Red, "red", "red.gb")?;
    fixture(Game::Blue, "blue", "blue.gb")?;
    fixture(Game::Yellow, "yellow", "yellow.gb")
}

#[test]
#[ignore = "Requires private LeafGreen 1.0 and Emerald progress fixtures and the trusted bridge"]
fn gba_subscription_keeps_wide_ids_and_fails_closed_on_unread_bags() -> Result<()> {
    fixture(Game::LeafGreen, "leafgreen", "leafgreen.gba")?;
    fixture(Game::Emerald, "emerald", "emerald.gba")
}
