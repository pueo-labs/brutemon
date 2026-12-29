//! Exercise all occupied reserve slots on a private healed C23 checkpoint.
use pokebrute::{
    client::Client, game::methods::species_name, observation::Observation, routine::WorkerDriver,
    runner, session,
};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const EXE: &str = env!("CARGO_BIN_EXE_pokebrute");

fn read(path: &Path, id: &str, backend: &Path) -> Observation {
    let mut c = Client::spawn_headless(Path::new(EXE), path, backend).unwrap();
    let mut d = WorkerDriver::start(&mut c).unwrap();
    d.restore(id).unwrap();
    let o = runner::observe_checkpoint(&mut d).unwrap();
    c.stop().unwrap();
    o
}

#[test]
#[ignore = "Requires POKEBRUTE_C23_SESSION, POKEBRUTE_C23_CHECKPOINT, POKEBRUTE_BACKEND and a healed team without eggs"]
fn rotate_every_reserve_and_restore_order() {
    let temp = env::temp_dir().join(format!("pokebrute-rotation-{}", std::process::id()));
    fs::create_dir(&temp).unwrap();
    let root = Scratch(temp);
    let backend = PathBuf::from(env::var_os("POKEBRUTE_BACKEND").unwrap());
    let (source, id) = session::branch(
        Path::new(&env::var_os("POKEBRUTE_C23_SESSION").unwrap()),
        &env::var("POKEBRUTE_C23_CHECKPOINT").unwrap(),
        &root.0,
    )
    .unwrap();
    let before = read(&source, &id, &backend);
    let team = before.party.as_ref().unwrap();
    assert!(team.len() >= 2);
    let snapshot =
        || ["working.sav", "session.json"].map(|name| fs::read(source.join(name)).unwrap());
    let original = snapshot();
    let run = |path: &Path, cp: &str, slot: usize, name: &str| {
        Command::new(EXE)
            .args(["rotate-lead", "--session"])
            .arg(path)
            .args([
                "--checkpoint",
                cp,
                "--slot",
                &slot.to_string(),
                "--species",
                name,
                "--backend",
            ])
            .arg(&backend)
            .output()
            .unwrap()
    };
    let swap = |path: &Path, cp: &str, slot: usize, species: u8| {
        let out = run(path, cp, slot, species_name(species));
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let result: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(result["reopened"], true);
        let branch = PathBuf::from(result["session"].as_str().unwrap());
        assert_ne!(branch, path);
        let id = result["checkpoint"].as_str().unwrap().to_owned();
        let observed = read(&branch, &id, &backend);
        (branch, id, observed)
    };
    let wrong = run(&source, &id, 2, "wrong");
    assert!(
        !wrong.status.success()
            && String::from_utf8_lossy(&wrong.stderr).contains("species mismatch")
    );
    assert_eq!(original, snapshot());
    let compare = |expected: &Observation, observed: &Observation| {
        assert_eq!(expected.party, observed.party);
        assert_eq!(expected.pockets, observed.pockets);
        assert_eq!(expected.location, observed.location);
        assert_eq!(expected.player, observed.player);
        assert_eq!(expected.story_facts, observed.story_facts);
        assert_eq!(expected.travel, observed.travel);
    };
    for i in 1..team.len() {
        let (path, cp, after) = swap(&source, &id, i + 1, team[i].species_index);
        let mut expected = before.clone();
        expected.party.as_mut().unwrap().swap(0, i);
        compare(&expected, &after);
        let (_, _, restored) = swap(&path, &cp, i + 1, team[0].species_index);
        compare(&before, &restored);
        assert_eq!(original, snapshot());
    }
    compare(&before, &read(&source, &id, &backend));
}
