//! An optional fixed number of new starter timings per checkpoint.
//! Reserve the whole batch before starting a worker. Unused slots expire:
//! a lost response cannot tell us which attempts a dead worker started.
use super::{Session, checkpoint, durable, manifest_game, no_link, read_manifest, require_session};
use crate::{Result, game, ledger::Key, search};
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::Path};

#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Balance {
    version: u8,
    session: String,
    checkpoint: String,
    ledger: String,
    limit: u32,
    charged: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    balance: Balance,
    digest: String,
}

#[derive(Serialize, Debug)]
pub struct Quote {
    pub session_id: String,
    pub checkpoint: String,
    pub ledger: String,
    pub history_sha256: Option<String>,
    pub limit: u32,
    pub charged_before: u32,
    pub remaining_before: u32,
    pub batch: u32,
    pub requested_workers: usize,
    pub worker_limit: usize,
    pub admission: search::Admission,
    pub remaining_after: u32,
    pub preview: bool,
    pub target: String,
    pub token: Option<String>,
}

pub struct Request<'a> {
    pub checkpoint: &'a str,
    pub key: &'a Key,
    pub limit: u32,
    pub attempts: u32,
    pub workers: usize,
    pub admission: search::Admission,
    pub target: &'a str,
    /// None only previews. Some must match the exact preview.
    pub expect: Option<&'a str>,
}

pub fn review(session: &Session, request: Request<'_>) -> Result<Quote> {
    let key = request.key;
    let base = session
        .load_checkpoint(request.checkpoint, &key.engine)?
        .receipt;
    let label = if session.game == game::Game::LeafGreen {
        search::leafgreen::BASE_LABEL
    } else {
        search::BASE_LABEL
    };
    if session.recovery().is_some()
        || base.save_revision != session.revision()
        || base.label != label
        || base.rom_sha256 != key.rom_sha256
        || key.state_sha256.as_ref() != Some(&base.state_sha256)
        || key.start_sha256 != base.save_sha256
    {
        return Err("Expected a verified starter checkpoint on the current save".into());
    }
    let path = session
        .directory
        .join(format!("starter-allowance-{}.json", base.id));
    evaluate(&path, &base.session_id, request)
}

fn digest(value: &impl Serialize) -> Result<String> {
    Ok(game::sha256(&serde_json::to_vec(value)?))
}

fn read_balance(path: &Path, session: &str, checkpoint: &str) -> Result<Option<Balance>> {
    no_link(path)?;
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
        Ok(m) if !m.is_file() => return Err("Expected a regular starter allowance file".into()),
        Ok(_) => {}
    }
    let stored: Stored = game::read_json(path, 4096, "starter allowance")?;
    let balance = stored.balance;
    if balance.version != 1
        || balance.session != session
        || balance.checkpoint != checkpoint
        || balance.ledger.len() != 32
        || !balance.ledger.bytes().all(|b| b.is_ascii_hexdigit())
        || !(1..=search::MAX_ATTEMPTS).contains(&balance.limit)
        || !(1..=balance.limit).contains(&balance.charged)
        || stored.digest != digest(&balance)?
    {
        return Err("Invalid starter allowance or mismatched checkpoint or method".into());
    }
    Ok(Some(balance))
}

/// Read the last published balance even while a worker owns the session.
/// A balance says nothing about whether the checkpoint is still playable.
pub fn status(directory: &Path, checkpoint: &str) -> Result<serde_json::Value> {
    if !checkpoint::valid_id(checkpoint) {
        return Err("Invalid checkpoint identifier".into());
    }
    let directory = require_session(directory)?;
    no_link(&directory.join("session.json"))?;
    let manifest = read_manifest(&directory)?;
    manifest_game(&manifest)?;
    let path = directory.join(format!("starter-allowance-{checkpoint}.json"));
    let balance = read_balance(&path, &manifest.session_id, checkpoint)?;
    let limit = balance.as_ref().map(|b| b.limit);
    let charged = balance.as_ref().map_or(0, |b| b.charged);
    Ok(serde_json::json!({
        "schema_version": 1,
        "session_id": manifest.session_id,
        "checkpoint": checkpoint,
        "limit": limit,
        "charged": charged,
        "remaining": limit.map(|n| n - charged),
        "authorizes_input": false,
    }))
}

fn evaluate(path: &Path, session: &str, request: Request<'_>) -> Result<Quote> {
    let Request {
        checkpoint,
        key,
        limit,
        attempts,
        workers,
        admission,
        target,
        expect,
    } = request;
    if !(1..=search::MAX_ATTEMPTS).contains(&limit)
        || !(1..=search::MAX_ATTEMPTS).contains(&attempts)
    {
        return Err("Allowance and attempts must each be 1 to 5000000".into());
    }
    if !(1..=64).contains(&workers) {
        return Err("Expected 1 to 64 starter workers".into());
    }
    let ledger = key.id()?;
    let mut balance = if let Some(balance) = read_balance(path, session, checkpoint)? {
        if balance.ledger != ledger {
            return Err("Invalid starter allowance or mismatched checkpoint or method".into());
        }
        if balance.limit != limit {
            return Err(format!(
                "This checkpoint has an allowance of {}. Preview again with that limit.",
                balance.limit
            )
            .into());
        }
        balance
    } else {
        Balance {
            version: 1,
            session: session.into(),
            checkpoint: checkpoint.into(),
            ledger,
            limit,
            charged: 0,
        }
    };
    let remaining = limit - balance.charged;
    let batch = attempts.min(remaining);
    let history_sha256 =
        crate::ledger::snapshot_for_batch(path.parent().ok_or("Missing session")?, key, batch)?;
    let token = digest(&(
        "starter-allowance-v2",
        workers,
        admission,
        &balance,
        attempts,
        target,
        &history_sha256,
    ))?;
    let preview = expect.is_none();
    let quote = Quote {
        session_id: session.into(),
        checkpoint: checkpoint.into(),
        ledger: balance.ledger.clone(),
        history_sha256,
        limit,
        charged_before: balance.charged,
        remaining_before: remaining,
        batch,
        requested_workers: workers,
        worker_limit: workers.min(batch as usize),
        admission,
        remaining_after: remaining - batch,
        target: target.into(),
        preview,
        token: (preview && batch > 0).then_some(token.clone()),
    };
    if let Some(expected) = expect {
        if batch == 0 || expected != token {
            return Err(
                "Exhausted or stale starter allowance. Preview again before playing".into(),
            );
        }
        balance.charged += batch;
        let stored = Stored {
            digest: digest(&balance)?,
            balance,
        };
        durable::replace(path, &serde_json::to_vec(&stored)?)?;
    }
    Ok(quote)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::Scratch;
    fn key() -> Key {
        Key {
            schema_version: 1,
            schedule_version: 1,
            rom_sha256: "rom".into(),
            engine: "engine".into(),
            bridge_abi: 7,
            bridge_sha256: "bridge".into(),
            start_sha256: "save".into(),
            state_sha256: Some("state".into()),
            method: "starter".into(),
        }
    }
    fn ask(key: &Key) -> Request<'_> {
        Request {
            checkpoint: "checkpoint-1",
            key,
            limit: 5,
            attempts: 3,
            workers: 1,
            admission: search::Admission::Measured,
            target: "best",
            expect: None,
        }
    }

    fn prepared(scratch: &Scratch) -> std::path::PathBuf {
        let rom = scratch.0.join("game.gb");
        fs::write(&rom, game::tests::SYNTHETIC_CRYSTAL).unwrap();
        crate::session::prepare(&rom, None, &scratch.0.join("sessions")).unwrap()
    }

    #[test]
    fn status_never_takes_the_writer_lock_or_returns_an_authorization() {
        let scratch = Scratch::new("allowance-status");
        let directory = prepared(&scratch);
        let session = read_manifest(&directory).unwrap().session_id;
        let key = key();
        let checkpoint = ask(&key).checkpoint;
        let path = directory.join(format!("starter-allowance-{checkpoint}.json"));
        let current = || status(&directory, checkpoint).unwrap();
        let mut expected = serde_json::json!({
            "schema_version": 1, "session_id": session, "checkpoint": checkpoint,
            "limit": null, "charged": 0, "remaining": null, "authorizes_input": false,
        });
        assert_eq!(current(), expected);
        assert!(!path.exists());
        assert!(!directory.join("writer.lock").exists());
        let _writer = Session::open(&directory).unwrap();
        for charged in [3, 5] {
            let preview = evaluate(&path, &session, ask(&key)).unwrap();
            evaluate(
                &path,
                &session,
                Request {
                    expect: preview.token.as_deref(),
                    ..ask(&key)
                },
            )
            .unwrap();
            let bytes = fs::read(&path).unwrap();
            expected["limit"] = 5.into();
            expected["charged"] = charged.into();
            expected["remaining"] = (5 - charged).into();
            assert_eq!(current(), expected);
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn status_rejects_invalid_names_mismatched_receipts_and_wrong_manifest_identity() {
        let scratch = Scratch::new("allowance-invalid");
        let directory = prepared(&scratch);
        let key = key();
        let checkpoint = ask(&key).checkpoint;
        let path = directory.join(format!("starter-allowance-{checkpoint}.json"));
        let current = || status(&directory, checkpoint);
        for invalid in [
            "",
            "checkpoint-",
            "checkpoint-1/../2",
            "other",
            &format!("checkpoint-{}", "1".repeat(65)),
        ] {
            assert!(status(&directory, invalid).is_err());
        }
        let mut manifest = read_manifest(&directory).unwrap();
        let session = &manifest.session_id;
        let preview = evaluate(&path, session, ask(&key)).unwrap();
        evaluate(
            &path,
            session,
            Request {
                expect: preview.token.as_deref(),
                ..ask(&key)
            },
        )
        .unwrap();
        let valid = fs::read(&path).unwrap();
        for (field, value) in [
            ("version", 2.into()),
            ("checkpoint", "checkpoint-2".into()),
            ("session", "other".into()),
            ("ledger", "a".repeat(31).into()),
            ("ledger", "z".repeat(32).into()),
            ("limit", (search::MAX_ATTEMPTS + 1).into()),
            ("charged", 0.into()),
            ("charged", 6.into()),
        ] {
            let mut altered: serde_json::Value = serde_json::from_slice(&valid).unwrap();
            altered["balance"][field] = value;
            let mut stored: Stored = serde_json::from_value(altered).unwrap();
            stored.digest = digest(&stored.balance).unwrap();
            let bytes = serde_json::to_vec(&stored).unwrap();
            fs::write(&path, &bytes).unwrap();
            assert!(current().is_err(), "{field}");
            assert!(evaluate(&path, session, ask(&key)).is_err());
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        let mut stored: Stored = serde_json::from_slice(&valid).unwrap();
        stored.digest.clear();
        fs::write(&path, serde_json::to_vec(&stored).unwrap()).unwrap();
        assert!(current().is_err());
        let mut oversized = valid;
        oversized.resize(4097, b' ');
        fs::write(&path, oversized).unwrap();
        assert!(current().is_err());
        fs::remove_file(&path).unwrap();
        manifest.rom_sha256.clear();
        fs::write(
            directory.join("session.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        assert!(current().is_err());
    }

    #[cfg(unix)]
    #[test]
    fn status_refuses_linked_manifest_and_balance() {
        let scratch = Scratch::new("allowance-links");
        let directory = prepared(&scratch);
        let checkpoint = "checkpoint-1";
        let path = directory.join(format!("starter-allowance-{checkpoint}.json"));
        std::os::unix::fs::symlink(scratch.0.join("missing"), &path).unwrap();
        assert!(status(&directory, checkpoint).is_err());
        fs::remove_file(&path).unwrap();
        let manifest = directory.join("session.json");
        let moved = scratch.0.join("moved");
        fs::rename(&manifest, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &manifest).unwrap();
        assert!(status(&directory, checkpoint).is_err());
    }

    #[test]
    fn one_reservation_covers_every_worker_and_binds_admission() {
        let scratch = Scratch::new("shared-allowance");
        let path = scratch.0.join("allowance.json");
        let key = key();
        let preview = evaluate(
            &path,
            "s",
            Request {
                workers: 12,
                ..ask(&key)
            },
        )
        .unwrap();
        assert_eq!((preview.batch, preview.worker_limit), (3, 3));
        let spend = || Request {
            workers: 12,
            expect: preview.token.as_deref(),
            ..ask(&key)
        };
        for workers in [0, 1, 3, 64, 65] {
            assert!(evaluate(&path, "s", Request { workers, ..spend() }).is_err());
        }
        assert!(
            evaluate(
                &path,
                "s",
                Request {
                    admission: search::Admission::Fixed,
                    ..spend()
                }
            )
            .is_err()
        );
        assert!(!path.exists());
        let paid = evaluate(&path, "s", spend()).unwrap();
        assert_eq!(paid.remaining_after, 2);
        assert!(evaluate(&path, "s", spend()).is_err());
        let next = evaluate(
            &path,
            "s",
            Request {
                workers: 64,
                ..ask(&key)
            },
        )
        .unwrap();
        assert_eq!((next.worker_limit, next.batch), (2, 2));
    }

    #[test]
    fn lost_replies_and_stale_quotes_never_debit_a_second_batch() {
        let scratch = Scratch::new("allowance");
        let path = scratch.0.join("allowance.json");
        let key = key();
        let preview = evaluate(&path, "s", ask(&key)).unwrap();
        assert!(!path.exists());
        let first = || Request {
            expect: preview.token.as_deref(),
            ..ask(&key)
        };
        assert!(
            evaluate(
                &path,
                "s",
                Request {
                    target: "shiny",
                    ..first()
                }
            )
            .is_err()
        );
        assert!(
            evaluate(
                &path,
                "s",
                Request {
                    attempts: 2,
                    ..first()
                }
            )
            .is_err()
        );
        assert!(evaluate(&path, "other", first()).is_err());
        let paid = evaluate(&path, "s", first()).unwrap();
        assert_eq!((paid.batch, paid.remaining_after), (3, 2));
        assert!(!paid.preview && paid.token.is_none());
        assert!(evaluate(&path, "s", first()).is_err());
        assert!(
            evaluate(
                &path,
                "s",
                Request {
                    limit: 6,
                    ..ask(&key)
                }
            )
            .is_err()
        );
        let mut changed = key.clone();
        changed.bridge_sha256 = "other".into();
        assert!(evaluate(&path, "s", ask(&changed)).is_err());
        let second = evaluate(&path, "s", ask(&key)).unwrap();
        assert_eq!((second.charged_before, second.batch), (3, 2));
        evaluate(
            &path,
            "s",
            Request {
                expect: second.token.as_deref(),
                ..ask(&key)
            },
        )
        .unwrap();
        let empty = evaluate(&path, "s", ask(&key)).unwrap();
        assert_eq!(empty.remaining_before, 0);
        assert!(empty.token.is_none());
        assert!(evaluate(&path, "s", first()).is_err());
        fs::write(&path, b"{}").unwrap();
        assert!(evaluate(&path, "s", ask(&key)).is_err());
        assert_eq!(fs::read(path).unwrap(), b"{}");
    }

    #[test]
    fn insufficient_history_space_refuses_preview_and_spend_without_a_debit() {
        let scratch = Scratch::new("allowance-cap");
        let path = scratch.0.join("allowance.json");
        let key = key();
        let ledger = crate::ledger::Ledger::<game::Dvs>::open(&scratch.0, &key).unwrap();
        let first = evaluate(&path, "s", ask(&key)).unwrap();
        evaluate(
            &path,
            "s",
            Request {
                expect: first.token.as_deref(),
                ..ask(&key)
            },
        )
        .unwrap();
        let previous = fs::read(&path).unwrap();
        let quote = evaluate(&path, "s", ask(&key)).unwrap();
        let file = fs::OpenOptions::new()
            .write(true)
            .open(ledger.path())
            .unwrap();
        let length = crate::ledger::MAX_BYTES as u64 - 1;
        file.set_len(length).unwrap();
        for expect in [None, quote.token.as_deref()] {
            let error = evaluate(
                &path,
                "s",
                Request {
                    expect,
                    ..ask(&key)
                },
            )
            .unwrap_err();
            assert!(error.to_string().contains("ledger space"));
            assert_eq!(fs::read(&path).unwrap(), previous);
            assert_eq!(file.metadata().unwrap().len(), length);
        }
    }

    #[test]
    fn a_search_between_preview_and_commit_invalidates_the_quote() {
        let scratch = Scratch::new("allowance-race");
        let path = scratch.0.join("allowance.json");
        let key = key();
        let preview = evaluate(&path, "s", ask(&key)).unwrap();
        let mut ledger = crate::ledger::Ledger::<game::Dvs>::open(&scratch.0, &key).unwrap();
        ledger.add(vec![(0, None)]);
        ledger.finish("intervening job", None);
        assert!(
            evaluate(
                &path,
                "s",
                Request {
                    expect: preview.token.as_deref(),
                    ..ask(&key)
                }
            )
            .is_err()
        );
        assert!(!path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn no_authorization_after_failed_reservation_or_link_substitution() {
        let scratch = Scratch::new("allowance-failure");
        let path = scratch.0.join("allowance.json");
        let key = key();
        let preview = evaluate(&path, "s", ask(&key)).unwrap();
        let charge = || Request {
            expect: preview.token.as_deref(),
            ..ask(&key)
        };
        durable::record::refuse(Some("allowance.json"));
        let failed = evaluate(&path, "s", charge());
        durable::record::refuse(None);
        assert!(failed.is_err());
        assert!(!path.exists());
        let other = scratch.0.join("other");
        std::os::unix::fs::symlink(&other, &path).unwrap();
        assert!(evaluate(&path, "s", charge()).is_err());
        assert!(!other.exists());
    }
}
