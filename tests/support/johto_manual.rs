// Disposable pilot only. Exercise the real native clock, control epochs and
// disk revisions without granting authority to the app, MCP or an agent.
use super::*;
use pokebrute::{
    control::{Control, Owner},
    game::gold_silver::{Area, Edition, Reader, Scene, Time, View},
    protocol::GB_KEY_MASK,
};

const A: u16 = 1;
const B: u16 = 2;
const START: u16 = 8;
const RIGHT: u16 = 16;
const LEFT: u16 = 32;
const UP: u16 = 64;
const DOWN: u16 = 128;

struct Manual {
    core: Runtime,
    control: Control,
    latest: Option<[Snapshot; 2]>,
}

impl Manual {
    fn open(rom: &[u8], record: Option<&ClockRecord>) -> Result<Self> {
        let blank = Platform::GameBoy.blank_save();
        let save = if let Some(rec) = record {
            Reader::new(rom, rec.sram())?;
            rec.sram()
        } else {
            Edition::identify(rom)?;
            &blank
        };
        let core = Runtime::open_with_clock(
            &variable("POKEBRUTE_BACKEND")?,
            Platform::GameBoy,
            rom,
            save,
            false,
            true,
            record,
        )?;
        Ok(Self {
            core,
            control: Control::default(),
            latest: None,
        })
    }

    fn input(&mut self, epoch: u64, keys: &[u16]) -> Result<()> {
        if !self.control.accepts(Owner::Manual, epoch)
            || !(2..=120).contains(&keys.len())
            || keys.iter().any(|k| {
                k & !GB_KEY_MASK != 0
                    || k & (UP | DOWN) == UP | DOWN
                    || k & (LEFT | RIGHT) == LEFT | RIGHT
            })
        {
            return Err("Stale, paused or invalid manual input".into());
        }
        self.latest = None;
        let (first, last) = keys.split_at(keys.len() - 1);
        self.core.run(first, false)?;
        let before = Snapshot::new(self.core.read_memory()?)?;
        let video = self.core.run(last, true)?.ok_or("Missing frame")?;
        assert_eq!(video.len(), Platform::GameBoy.frame_bytes());
        self.latest = Some([before, Snapshot::new(self.core.read_memory()?)?]);
        Ok(())
    }

    fn play(&mut self, epoch: u64, mut keys: &[u16]) -> Result<()> {
        while keys.len() > 120 {
            let (head, rest) = keys.split_at(100);
            self.input(epoch, head)?;
            keys = rest;
        }
        self.input(epoch, keys)
    }

    fn press(&mut self, epoch: u64, key: u16, count: usize, period: usize) -> Result<()> {
        let mut keys = vec![0; count * period];
        for tap in keys.chunks_exact_mut(period) {
            tap[..4].fill(key);
        }
        self.play(epoch, &keys)
    }

    fn pair(&self) -> &[Snapshot; 2] {
        self.latest.as_ref().unwrap()
    }

    fn view(&self, reader: &Reader<'_>) -> View {
        reader
            .observe(self.pair())
            .expect("Expected a fresh qualified pair")
    }

    fn pause_and_resume(&mut self, old: u64) -> Result<u64> {
        let (state, record) = self.core.capture_state()?;
        let record = record.unwrap();
        self.control.transition(Owner::Paused);
        self.latest = None;
        assert!(self.input(old, &[A; 20]).is_err());
        let epoch = self.control.transition(Owner::Manual);
        assert!(self.input(old, &[A; 20]).is_err());
        for bad in [
            &[UP | DOWN; 4][..],
            &[RIGHT | LEFT; 4],
            &[256; 4],
            &[A; 121],
            &[],
        ] {
            assert!(self.input(epoch, bad).is_err());
        }
        let (unchanged, now) = self.core.capture_state()?;
        let now = now.unwrap();
        assert!(state == unchanged && record.meta == now.meta && record.sram() == now.sram());
        Ok(epoch)
    }

    fn save(
        &mut self,
        epoch: u64,
        rom: &[u8],
        party: bool,
        reader: Option<&Reader<'_>>,
    ) -> Result<ClockRecord> {
        self.press(epoch, START, 1, if party { 80 } else { 60 })?;
        self.press(epoch, DOWN, if party { 4 } else { 2 }, 20)?;
        if let Some(reader) = reader {
            assert_eq!(self.view(reader).scene, Scene::SaveSelected);
        }
        self.press(epoch, A, 1, 120)?;
        if reader.is_some() {
            // Sample a real partial SRAM update after 16 A presses and the
            // first four frames of the next press. Never publish that image.
            let prior = self.core.save()?;
            self.press(epoch, A, 16, 20)?;
            self.input(epoch, &[A; 4])?;
            let partial = self.core.save()?;
            assert!(prior != partial);
            assert!(Reader::new(rom, &partial).is_err());
            self.play(epoch, &[0; 16])?;
            self.press(epoch, A, 25, 20)?;
        } else {
            self.press(epoch, A, 24, 20)?;
        }
        self.play(epoch, &[0; 240])?;
        let record = self.core.capture_state()?.1.unwrap();
        live_weekday(self.pair(), record.sram(), false)?;
        Ok(record)
    }
}

fn field(game: &Manual, reader: &Reader<'_>, area: Area) -> Time {
    let v = game.view(reader);
    assert_eq!(v.progress.area, area);
    let Scene::Field(time) = v.scene else {
        panic!("Expected field")
    };
    time
}

fn reopen(rom: &[u8], record: &ClockRecord) -> Result<(Manual, u64)> {
    let mut game = Manual::open(rom, Some(record))?;
    let epoch = game.control.transition(Owner::Manual);
    game.play(epoch, &[0; 300])?;
    game.press(epoch, A, 40, 20)?;
    game.press(epoch, B, 12, 20)?;
    let reader = Reader::new(rom, record.sram())?;
    assert_eq!(game.view(&reader).progress, reader.saved());
    Ok((game, epoch))
}

fn route29(game: &mut Manual, epoch: u64, reader: &Reader<'_>) -> Result<()> {
    use Area::*;
    let walk = |game: &mut Manual, key, n, idle| -> Result<()> {
        game.play(epoch, &vec![key; n])?;
        game.play(epoch, &vec![0; idle])
    };
    walk(game, RIGHT, 70, 24)?;
    walk(game, UP, 65, 140)?;
    assert!(reader.observe(game.pair()).is_none(), "scripted arrival");
    walk(game, DOWN, 95, 60)?;
    game.press(epoch, A, 95, 20)?;
    game.press(epoch, B, 30, 20)?;
    field(game, reader, Home);
    for (key, n, idle) in [
        (LEFT, 52, 28),
        (DOWN, 94, 38),
        (RIGHT, 36, 24),
        (DOWN, 100, 140),
        (LEFT, 18, 24),
        (DOWN, 25, 140),
    ] {
        walk(game, key, n, idle)?;
    }
    field(game, reader, NewBark);
    walk(game, LEFT, 118, 24)?;
    walk(game, UP, 70, 150)?;
    assert!(reader.observe(game.pair()).is_none(), "lab script");
    game.press(epoch, A, 65, 20)?;
    game.press(epoch, B, 10, 20)?;
    walk(game, DOWN, 38, 22)?;
    walk(game, RIGHT, 36, 24)?;
    walk(game, UP, 4, 24)?;
    field(game, reader, Lab);
    assert!(game.view(reader).progress.starter.is_none());
    for (button, n) in [(A, 22), (B, 75), (A, 50), (B, 10)] {
        game.press(epoch, button, n, 20)?;
    }
    let initial = game.view(reader).progress.starter.unwrap();
    assert_eq!(
        (
            initial.species,
            initial.level,
            initial.experience,
            initial.tackle_pp
        ),
        (155, 5, 135, 35)
    );
    assert_eq!(initial.hp, initial.max_hp);
    walk(game, DOWN, 112, 90)?;
    assert!(reader.observe(game.pair()).is_none(), "gift dialogue");
    game.press(epoch, B, 35, 20)?;
    walk(game, DOWN, 90, 100)?;
    field(game, reader, NewBark);
    assert_eq!(game.view(reader).progress.potions, 1);
    for (key, n, idle) in [
        (LEFT, 132, 35),
        (DOWN, 62, 24),
        (LEFT, 220, 22),
        (LEFT, 126, 160),
        (DOWN, 116, 80),
    ] {
        walk(game, key, n, idle)?;
    }
    field(game, reader, Route29);
    walk(game, LEFT, 175, 300)?;
    assert!(
        reader.observe(game.pair()).is_none(),
        "wild battle introduction"
    );
    game.press(epoch, A, 12, 20)?;
    let Scene::WildFight { species, level } = game.view(reader).scene else {
        panic!("Expected Fight")
    };
    let fight = game.pair()[1].clone();
    let epoch = game.pause_and_resume(epoch)?;
    assert!(game.latest.is_none());
    game.press(epoch, A, 1, 20)?;
    assert!(
        reader.observe(&[fight, game.pair()[0].clone()]).is_none(),
        "mixed battle menus"
    );
    assert_eq!(
        game.view(reader).scene,
        Scene::WildTackle { species, level }
    );
    for _ in 0..131 {
        game.press(epoch, A, 1, 20)?;
        if game.pair()[1].byte(0xd116) == 0 {
            break;
        }
    }
    game.press(epoch, B, 36, 20)?;
    field(game, reader, Route29);
    let later = game.view(reader).progress.starter.unwrap();
    assert!(
        later.experience > initial.experience
            && later.hp < initial.hp
            && later.tackle_pp < initial.tackle_pp
    );
    Ok(())
}

fn probe_manual(id: &str, midnight: bool) -> Result<()> {
    let rom = game_path(id)?;
    assert!(Game::identify(&rom).is_err());
    let root = env::temp_dir().join(format!("pb-manual-{}-{id}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root)?;
    let scratch = Scratch(root);
    let first = scratch.0.join("first");
    let second = scratch.0.join("second");
    let mut game = Manual::open(&rom, None)?;
    assert!(game.input(0, &[A; 4]).is_err());
    let epoch = game.control.transition(Owner::Manual);
    game.play(epoch, &[0; 300])?;
    if midnight {
        // Set the initial clock in the game menu. No emulator time adjustment.
        game.press(epoch, A, 28, 20)?;
        game.play(epoch, &[0; 80])?;
        game.press(epoch, DOWN, 11, 20)?;
        game.press(epoch, A, 6, 20)?;
        game.play(epoch, &[0; 80])?;
        game.press(epoch, DOWN, 2, 20)?;
        game.press(epoch, A, 230, 20)?;
    } else {
        game.press(epoch, A, 260, 20)?;
    }
    game.press(epoch, B, 15, 20)?;
    let one = game.save(epoch, &rom, false, None)?;
    let initial = Reader::new(&rom, one.sram())?;
    field(&game, &initial, Area::Bedroom);
    assert!(initial.saved().starter.is_none());
    drop(game);
    let head = publish(&first, &one, None)?;
    let cold = read(&first, &head, one.total, None)?;
    let (mut game, epoch) = reopen(&rom, &cold)?;
    let reader = Reader::new(&rom, cold.sram())?;
    let before = field(&game, &reader, Area::Bedroom);
    let epoch = game.pause_and_resume(epoch)?;
    if midnight {
        assert_eq!(
            before,
            Time {
                day: 0,
                hour: 23,
                minute: 59
            }
        );
        game.play(epoch, &[0; 1600])?;
        assert_eq!(
            field(&game, &reader, Area::Bedroom),
            Time {
                day: 1,
                hour: 0,
                minute: 0
            }
        );
    } else {
        route29(&mut game, epoch, &reader)?;
    }
    let progress = game.view(&reader).progress;
    let epoch = game.control.epoch();
    let two = game.save(epoch, &rom, !midnight, Some(&reader))?;
    let next = Reader::new(&rom, two.sram())?;
    assert_eq!(next.saved(), progress);
    assert_eq!(game.view(&next).progress, progress);
    assert!(
        reader.observe(game.pair()).is_none(),
        "obsolete save binding"
    );
    assert!(seconds(two.sram(), false) > seconds(one.sram(), false));
    drop(game);
    let newer = publish(&second, &two, Some(head.clone()))?;
    let latest = read(&second, &newer, two.total, Some(&head))?;
    let (mut game, _) = reopen(&rom, &latest)?;
    if midnight {
        assert_eq!(
            field(&game, &next, Area::Bedroom),
            Time {
                day: 1,
                hour: 0,
                minute: 1
            }
        );
    } else {
        field(&game, &next, Area::Route29);
    }
    assert!(read(&first, &head, one.total, None)?.sram() == one.sram());
    eprintln!(
        "{id} rollover={midnight} first={} second={} resumed={} progress={progress:?}",
        one.total,
        two.total,
        game.core.capture_state()?.1.unwrap().total
    );
    Ok(())
}

#[test]
#[ignore = "Requires trusted clock bridge and exact private English Gold and Silver ROMs"]
fn paired_manual_continue() -> Result<()> {
    let _exclusive = NATIVE.lock().unwrap();
    for id in ["gold-en", "silver-en"] {
        for midnight in [false, true] {
            probe_manual(id, midnight)?;
        }
    }
    Ok(())
}
