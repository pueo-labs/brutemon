//! Paired replay of the Typhlosion wait-14 exception to the aggregate
//! Victory Road trend. All play is on private copies.
use pokebrute::{
    Result,
    client::Client,
    game::Game,
    observation::{BattleKind, Observation},
    preparation::Planner,
    protocol::Segment,
    routine::{Driver, WorkerDriver},
    runner::{HallVerification, continue_shrine, run_campaign},
    search::SearchDriver,
    session,
};
use std::{cell::OnceCell, env, fs, path::PathBuf};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct Trace {
    keys: Vec<u16>,
    choice: OnceCell<(u8, Observation)>,
}

struct Observed<'a, 'b> {
    inner: WorkerDriver<'a>,
    trace: &'b mut Trace,
}

impl Driver for Observed<'_, '_> {
    fn run(&mut self, segments: &[Segment]) -> Result<Observation> {
        let observed = self.inner.run(segments)?;
        for s in segments {
            self.trace
                .keys
                .extend(std::iter::repeat_n(s.keys, usize::from(s.frames)));
        }
        Ok(observed)
    }
    fn frames(&self) -> u64 {
        self.inner.frames()
    }
    fn sampled(&self) -> &[u8] {
        self.inner.sampled()
    }
    fn wild_flee_threshold(&self, obs: &Observation) -> u8 {
        let threshold = self.inner.wild_flee_threshold(obs);
        // This callback runs after the shiny and unread encounter checks.
        // Only the [40%, 100%) interval separates the two decisions.
        if let Some(b) = &obs.battle
            && b.kind == BattleKind::Wild
            && obs
                .location
                .as_ref()
                .is_some_and(|l| (l.map_group, l.map_id) == (Some(3), 91))
            && b.player.hp < b.player.max_hp
            && u32::from(b.player.hp) * 100 >= u32::from(b.player.max_hp) * 40
        {
            self.trace.choice.get_or_init(|| (threshold, obs.clone()));
        }
        threshold
    }
}

impl SearchDriver for Observed<'_, '_> {
    fn game(&self) -> Game {
        self.inner.game
    }
    fn checkpoint(&mut self, label: &str) -> Result<String> {
        self.inner.checkpoint(label)
    }
    fn restore(&mut self, id: &str) -> Result<()> {
        self.inner.restore(id)
    }
    fn mark(&mut self) -> Result<()> {
        self.inner.mark()
    }
    fn rewind(&mut self) -> Result<()> {
        self.inner.rewind()
    }
    fn idle(&mut self, n: u64) -> Result<()> {
        self.inner.idle(n)
    }
    fn memory(&self) -> &[u8] {
        self.inner.memory()
    }
    fn alive(&mut self) -> bool {
        self.inner.alive()
    }
}

struct Fixture {
    root: Scratch,
    exe: PathBuf,
    rom: PathBuf,
    save: PathBuf,
    backend: PathBuf,
    planner: Planner,
}

impl Fixture {
    fn run(&self, conserve: bool) -> Result<Trace> {
        let source = session::prepare(&self.rom, Some(&self.save), &self.root.0)?;
        let mut worker = Client::spawn_headless(&self.exe, &source, &self.backend)?;
        let mut trace = Trace::default();
        let mut driver = Observed {
            inner: WorkerDriver::start(&mut worker)?,
            trace: &mut trace,
        };
        if conserve {
            driver.inner.conserve_victory_road()?;
        }
        continue_shrine(&mut driver, 8000)?;
        let start = driver.run(&[Segment {
            keys: 0,
            frames: 14,
        }])?;
        assert_eq!(start.party.as_ref().unwrap()[0].species_index, 157);
        let (_, report) = run_campaign(&mut driver, &self.planner, "C23", 350_000, |_, _| Ok(()))?;
        assert_eq!(report.completed, ["C23"]);
        let checkpoint = driver.checkpoint("indigo")?;
        let road_frames = driver.frames();
        worker.stop()?;
        let road = report.victory_road.ok_or("Missing Victory Road evidence")?;
        assert!(!road.interrupted);
        let legs = road.legs.as_ref().expect("continuous approach");
        let start = road.route_26_rest.as_ref().expect("rest house");
        let end = road.healed_indigo.as_ref().expect("healed at Indigo");
        let mut frames = 0;
        let mut hp = i32::from(start.hp);
        let mut pp = start.moves.pp.map(i16::from);
        for leg in [&legs.route_26, &legs.cave, &legs.rival, &legs.to_indigo] {
            let leg = leg.as_ref().expect("all four stretches observed");
            frames += leg.frames;
            let lead = leg.lead.as_ref().expect("same unambiguous lead");
            hp += lead.hp_delta;
            let changes = lead.moves.as_ref().expect("stable moves");
            assert_eq!(changes.len(), 4);
            for (i, change) in changes.iter().enumerate() {
                assert_eq!(change.id, start.moves.ids[i]);
                let before = pp[i];
                pp[i] += change.pp_delta;
                assert_eq!(change.depleted, before > 0 && pp[i] == 0);
            }
        }
        assert_eq!(frames, end.frame - start.frame);
        assert_eq!(hp, i32::from(end.hp));
        assert_eq!(pp, end.moves.pp.map(i16::from));
        assert_eq!(trace.keys.len() as u64, road_frames);
        eprintln!(
            "wait=14 conserve={conserve} road_frames={road_frames} road={}",
            serde_json::to_string(&road)?
        );

        // The original trials reopened C23 before playing the League.
        let (branch, id) = session::branch(&source, &checkpoint, &self.root.0)?;
        let mut worker = Client::spawn_headless(&self.exe, &branch, &self.backend)?;
        let mut driver = WorkerDriver::start(&mut worker)?;
        driver.restore(&id)?;
        let mut before = None;
        let mut published = None;
        let outcome = run_campaign(&mut driver, &self.planner, "C25", 600_000, |d, id| {
            match id {
                "C24" => before = Some(d.flush()?),
                "C25" => published = Some(d.flush()?),
                _ => panic!("Unexpected League milestone {id}"),
            }
            Ok(())
        });
        eprintln!(
            "wait=14 conserve={conserve} league_frames={}",
            driver.frames()
        );
        worker.stop()?;
        match outcome {
            Ok((hall, report)) => {
                assert_eq!(report.completed, ["C24", "C25"]);
                HallVerification::default().verify(
                    &session::Session::open(&branch)?,
                    before.unwrap(),
                    published.unwrap(),
                    &hall,
                    &self.exe,
                    &self.backend,
                )?;
                eprintln!("wait=14 conserve={conserve} verified Hall");
            }
            // Preserve the measured failure as evidence. A later policy may
            // improve to a verified win, but never accept an unrelated error.
            Err(e)
                if conserve
                    && e.to_string()
                        .contains("Lead fainted against beat_champion_lance") =>
            {
                eprintln!("wait=14 conserve=true stopped={e}");
            }
            Err(e) => return Err(e),
        }
        Ok(trace)
    }
}

#[test]
#[ignore = "Requires private Typhlosion C22 save, Crystal ROM and native bridge"]
fn typhlosion_wait_14_compares_both_road_policies() -> Result<()> {
    let get = |name| PathBuf::from(env::var_os(name).expect(name));
    let rom = get("POKEBRUTE_CRYSTAL_ROM");
    let save = get("POKEBRUTE_C22_SAVE");
    let original = fs::read(&save)?;
    let root = env::temp_dir().join(format!("pokebrute-road-{}", std::process::id()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(&root)?;
    }
    #[cfg(not(unix))]
    fs::create_dir(&root)?;
    let root = Scratch(root);
    let exe = root.0.join(format!("campaign{}", env::consts::EXE_SUFFIX));
    fs::copy(env!("CARGO_BIN_EXE_pokebrute"), &exe)?;
    let fixture = Fixture {
        root,
        exe,
        planner: Planner::from_rom(&fs::read(&rom)?)?,
        rom,
        save,
        backend: get("POKEBRUTE_BACKEND"),
    };
    let regular = fixture.run(false)?;
    let conserve = fixture.run(true)?;
    assert!(original == fs::read(&fixture.save)?);
    let (low, a) = regular.choice.get().expect("default choice");
    let (high, b) = conserve.choice.get().expect("conserve choice");
    assert_eq!((*low, *high), (40, 100));
    assert!(a == b, "Different state at first policy choice");
    let first = regular
        .keys
        .iter()
        .zip(&conserve.keys)
        .position(|(l, r)| l != r)
        .expect("input divergence");
    assert!(first as u64 >= a.frame);
    let battle = a.battle.as_ref().unwrap();
    let p = &battle.player;
    let items = a.pockets.as_ref().and_then(|bag| bag.items.as_ref());
    eprintln!(
        "decision_frame={} default=fight conserve=try_run foe={:?} level={} hp={}/{} moves={:?} items={items:?} first_different_input_frame={} buttons={}/{}",
        a.frame,
        battle.opponent.species,
        p.level,
        p.hp,
        p.max_hp,
        p.moves,
        first + 1,
        regular.keys[first],
        conserve.keys[first]
    );
    Ok(())
}

/// The same shrine source must survive both the direct and recovery branches.
/// This is the C22 Fire fixture used by the wait-14 comparison, without a wait.
#[test]
#[ignore = "Requires private Typhlosion C22 save, Crystal ROM and bridge"]
fn gate_detour_rejoins_the_route_and_preserves_the_first_rest() -> Result<()> {
    use std::process::Command;
    let get = |key| PathBuf::from(env::var_os(key).unwrap());
    let root = env::temp_dir().join(format!("brutemon-gate-{}", std::process::id()));
    fs::create_dir(&root)?;
    let root = Scratch(root);
    let save = get("POKEBRUTE_C22_SAVE");
    let original = fs::read(&save)?;
    let source = session::prepare(&get("POKEBRUTE_CRYSTAL_ROM"), Some(&save), &root.0)?;
    let snapshot = || fs::read(source.join("working.sav"));
    let before = snapshot()?;
    let run = |rest: bool| -> Result<serde_json::Value> {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_brutemon"));
        cmd.args(["campaign", "--session"])
            .arg(&source)
            .args([
                "--saved",
                "--until",
                "C23",
                "--conserve-road",
                "--budget",
                "350000",
                "--backend",
            ])
            .arg(get("POKEBRUTE_BACKEND"));
        if rest {
            cmd.arg("--rest-road");
        }
        let out = cmd.output()?;
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let result: serde_json::Value = serde_json::from_slice(&out.stdout)?;
        assert_eq!(result["rest_road"], rest);
        assert_eq!(result["conserve_road"], true);
        let road = &result["report"]["victory_road"];
        assert_eq!(road["interrupted"], false);
        let readiness = &road["rival_readiness"];
        assert!(readiness["frame"].is_u64());
        assert_eq!(readiness["frame"], road["before_rival"]["frame"]);
        assert_eq!(readiness["hp"], road["before_rival"]["hp"]);
        assert_eq!(readiness["starter_scenarios"].as_array().unwrap().len(), 3);
        assert!(road["healed_indigo"]["frame"].is_u64());
        assert!(snapshot()? == before && fs::read(&save)? == original);
        Ok(road.clone())
    };
    let direct = run(false)?;
    let recovery = run(true)?;
    for key in ["route_26_rest", "gate_arrival"] {
        assert_eq!(direct[key], recovery[key]);
    }
    assert!(direct["second_rest"].is_null() && direct["gate_return"].is_null());
    assert!(direct["legs"]["rest_detour"].is_null());
    let frame = |key: &str| recovery[key]["frame"].as_u64().unwrap();
    assert!(frame("route_26_rest") < frame("gate_arrival"));
    assert!(frame("gate_arrival") < frame("second_rest"));
    assert!(frame("second_rest") < frame("gate_return"));
    assert!(frame("gate_return") < frame("entrance"));
    assert_eq!(
        recovery["legs"]["rest_detour"]["frames"],
        frame("gate_return") - frame("gate_arrival")
    );
    assert_eq!(
        recovery["legs"]["route_26"]["frames"],
        frame("entrance") - frame("route_26_rest")
    );
    assert_eq!(
        recovery["second_rest"]["hp"],
        recovery["second_rest"]["max_hp"]
    );
    Ok(())
}
