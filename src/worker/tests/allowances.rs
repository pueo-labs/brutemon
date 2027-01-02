use super::*;
use pokebrute::{
    ledger::Ledger,
    protocol::{StarterAllowance, StarterTarget, read_reply},
    search::{Admission, BASE_LABEL},
};

fn setup(worker: &mut Worker<MockRuntime>) -> StarterAllowance {
    fs::write(
        worker.session.directory.join("session.json"),
        serde_json::to_vec(&worker.session.manifest).unwrap(),
    )
    .unwrap();
    fs::write(
        worker.session.directory.join("game.gb"),
        &worker.session.rom,
    )
    .unwrap();
    fs::write(
        worker.session.directory.join("working.sav"),
        &worker.session.save,
    )
    .unwrap();
    worker.control.transition(Owner::Agent);
    worker.runtime.state_bytes[..4].copy_from_slice(&Platform::GameBoy.state_magic().to_le_bytes());
    let bridge = Bridge {
        engine: worker.runtime.engine.clone(),
        abi: ABI_VERSION,
        sha256: game::sha256(b"fixture"),
    };
    let mut out = Outcome::default();
    worker
        .handle(
            Command::Checkpoint {
                label: BASE_LABEL.into(),
                epoch: worker.control.epoch(),
                owner: Owner::Agent,
            },
            &mut out,
        )
        .unwrap();
    let key = bridge.key(
        worker.session.game,
        game::sha256(&worker.runtime.save_bytes),
        Some(game::sha256(&worker.runtime.state_bytes)),
        "starter".into(),
    );
    let file = worker.session.directory.join("fixture");
    fs::write(&file, b"fixture").unwrap();
    worker.bridge = Some((file, bridge));
    StarterAllowance {
        checkpoint: out.checkpoint.unwrap(),
        key,
        limit: 5,
        attempts: 3,
        workers: 4,
        target: StarterTarget::Perfect,
        expect: None,
    }
}

fn ask(
    worker: &mut Worker<MockRuntime>,
    request: &StarterAllowance,
) -> Result<Box<allowance::Quote>> {
    let command = Command::StarterAllowance {
        epoch: worker.control.epoch(),
        request: Box::new(request.clone()),
    };
    let mut line = serde_json::to_vec(&command).unwrap();
    line.push(b'\n');
    let mut bytes = Vec::new();
    serve_lines(worker, line.as_slice(), &mut bytes).unwrap();
    let header = read_reply(&mut bytes.as_slice()).unwrap().header;
    assert!(header.save_error.is_none());
    if let Some(message) = header.error {
        assert!(header.allowance.is_none());
        return Err(message.into());
    }
    let quote = header.allowance.unwrap();
    assert!(request.matches(&quote));
    Ok(quote)
}

fn approval(worker: &mut Worker<MockRuntime>, request: &StarterAllowance) -> StarterAllowance {
    let preview = ask(worker, request).unwrap();
    assert!(preview.preview && preview.token.is_some());
    StarterAllowance {
        expect: preview.token,
        ..request.clone()
    }
}

#[test]
fn only_the_fresh_worker_ticket_reserves_one_shared_batch() {
    let (mut worker, dir) = new_mock_worker(true);
    let request = setup(&mut worker);
    let confirm = approval(&mut worker, &request);
    let cli = |expect| allowance::Request {
        checkpoint: &request.checkpoint,
        key: &request.key,
        limit: request.limit,
        attempts: request.attempts,
        workers: request.workers,
        admission: Admission::Measured,
        target: "perfect",
        expect,
    };
    // Neither direction can reuse an approval from the other interface.
    assert!(allowance::review(&worker.session, cli(confirm.expect.as_deref())).is_err());
    let mut old = confirm.clone();
    old.expect = allowance::review(&worker.session, cli(None)).unwrap().token;
    assert!(ask(&mut worker, &old).is_err());
    assert!(ask(&mut worker, &confirm).is_err());
    let next = approval(&mut worker, &request);
    assert_ne!(confirm.expect, next.expect);
    let charged = ask(&mut worker, &next).unwrap();
    assert_eq!(
        (charged.batch, charged.worker_limit, charged.remaining_after),
        (3, 3, 2)
    );
    assert!(!charged.preview && charged.token.is_none());
    assert!(ask(&mut worker, &next).is_err());
    let last = approval(&mut worker, &request);
    let charged = ask(&mut worker, &last).unwrap();
    assert_eq!(
        (charged.batch, charged.worker_limit, charged.remaining_after),
        (2, 2, 0)
    );
    let empty = ask(&mut worker, &request).unwrap();
    assert!(empty.preview && empty.token.is_none() && empty.charged_before == 5);
    assert_eq!(worker.session.revision(), 0);
    assert_eq!(worker.frame, 0);
    drop(worker);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn movement_handoff_and_even_failed_requests_consume_the_preview() {
    let (mut worker, dir) = new_mock_worker(true);
    let request = setup(&mut worker);
    for command in [
        Command::Step {
            frames: 1,
            keys: 0,
            epoch: 3,
            owner: Owner::Agent,
        },
        Command::Control {
            owner: Owner::Agent,
        },
        Command::Control {
            owner: Owner::Manual,
        },
    ] {
        let confirm = approval(&mut worker, &request);
        worker.handle(command, &mut Outcome::default()).unwrap();
        assert!(ask(&mut worker, &confirm).is_err());
    }
    assert!(ask(&mut worker, &request).is_err());
    worker.control.transition(Owner::Agent);
    let confirm = approval(&mut worker, &request);
    let replacement = approval(&mut worker, &request);
    assert!(ask(&mut worker, &confirm).is_err());
    assert!(ask(&mut worker, &replacement).is_err());
    let confirm = approval(&mut worker, &request);
    let bridge = worker.bridge;
    let mut restarted = Worker::new(worker.session, worker.runtime, true);
    restarted.bridge = bridge;
    restarted.control.transition(Owner::Agent);
    assert!(ask(&mut restarted, &confirm).is_err());
    assert_eq!(ask(&mut restarted, &request).unwrap().charged_before, 0);
    let confirm = approval(&mut restarted, &request);
    restarted
        .handle(
            Command::Step {
                frames: 1,
                keys: 0,
                epoch: 1,
                owner: Owner::Agent,
            },
            &mut Outcome::default(),
        )
        .unwrap();
    assert_eq!(restarted.frame, 1);
    assert!(ask(&mut restarted, &confirm).is_err());
    assert!(ask(&mut restarted, &request).is_err());
    drop(restarted);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn changed_settings_or_history_block_the_charge() {
    let (mut worker, dir) = new_mock_worker(true);
    let request = setup(&mut worker);
    for field in 0..9 {
        let mut confirm = approval(&mut worker, &request);
        match field {
            0 => confirm.limit += 1,
            1 => confirm.attempts += 1,
            2 => confirm.workers += 1,
            3 => confirm.target = StarterTarget::Best,
            4 => confirm.checkpoint.push('1'),
            5 => confirm.key.method.push('x'),
            6 => confirm.key.bridge_sha256 = game::sha256(b"other"),
            7 => confirm.key.bridge_abi += 1,
            _ => {
                let mut ledger = Ledger::<game::Dvs>::open(&dir, &request.key).unwrap();
                ledger.add(vec![(0, None)]);
                ledger.finish("another batch", None);
            }
        }
        assert!(ask(&mut worker, &confirm).is_err());
    }
    assert_eq!(ask(&mut worker, &request).unwrap().charged_before, 0);
    let stale = approval(&mut worker, &request);
    fs::write(dir.join("fixture"), b"another bridge").unwrap();
    assert!(ask(&mut worker, &stale).is_err());
    fs::write(dir.join("fixture"), b"fixture").unwrap();
    let stale = approval(&mut worker, &request);
    let mut changed = serde_json::to_value(&worker.session.manifest).unwrap();
    changed["session_id"] = "another".into();
    fs::write(
        dir.join("session.json"),
        serde_json::to_vec(&changed).unwrap(),
    )
    .unwrap();
    assert!(ask(&mut worker, &stale).is_err());
    fs::write(
        dir.join("session.json"),
        serde_json::to_vec(&worker.session.manifest).unwrap(),
    )
    .unwrap();
    assert_eq!(ask(&mut worker, &request).unwrap().charged_before, 0);
    worker.video = false;
    assert!(ask(&mut worker, &request).is_err());
    worker.video = true;
    worker.runtime.state_bytes[42] ^= 1;
    assert!(ask(&mut worker, &request).is_err());
    worker.runtime.state_bytes[42] ^= 1;
    worker.runtime.save_bytes[0] ^= 1;
    assert!(ask(&mut worker, &request).is_err());
    drop(worker);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn lost_or_corrupt_inputs_never_replace_a_balance() {
    let (mut worker, dir) = new_mock_worker(true);
    let request = setup(&mut worker);
    let confirm = approval(&mut worker, &request);
    assert_eq!(ask(&mut worker, &confirm).unwrap().batch, 3);
    let balance = dir.join(format!("starter-allowance-{}.json", request.checkpoint));
    let charged = fs::read(&balance).unwrap();
    for file in [
        dir.join("working.sav"),
        dir.join("game.gb"),
        balance.clone(),
    ] {
        let stale = approval(&mut worker, &request);
        let original = fs::read(&file).unwrap();
        fs::write(&file, b"broken").unwrap();
        assert!(ask(&mut worker, &stale).is_err());
        assert!(ask(&mut worker, &request).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"broken");
        fs::write(&file, &original).unwrap();
        let stale = approval(&mut worker, &request);
        fs::remove_file(&file).unwrap();
        assert!(ask(&mut worker, &stale).is_err());
        assert!(!file.exists());
        fs::write(&file, original).unwrap();
        assert_eq!(fs::read(&balance).unwrap(), charged);
    }
    drop(worker);
    fs::remove_dir_all(dir).unwrap();
}
