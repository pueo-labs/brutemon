//! An optional fixed number of new starter timings per checkpoint.
//! Reserve the whole batch before starting a worker. Unused slots expire:
//! a lost response cannot tell us which attempts a dead worker started.
use super::{Session, durable, no_link};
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

fn evaluate(path: &Path, session: &str, request: Request<'_>) -> Result<Quote> {
    let Request {
        checkpoint,
        key,
        limit,
        attempts,
        target,
        expect,
    } = request;
    if !(1..=search::MAX_ATTEMPTS).contains(&limit)
        || !(1..=search::MAX_ATTEMPTS).contains(&attempts)
    {
        return Err("Allowance and attempts must each be 1 to 5000000".into());
    }
    let mut balance = Balance {
        version: 1,
        session: session.into(),
        checkpoint: checkpoint.into(),
        ledger: key.id()?,
        limit,
        charged: 0,
    };
    no_link(path)?;
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
        Ok(m) if !m.is_file() => return Err("Expected a regular starter allowance file".into()),
        Ok(_) => {
            let stored: Stored = game::read_json(path, 4096, "starter allowance")?;
            balance.charged = stored.balance.charged;
            balance.limit = stored.balance.limit;
            if balance != stored.balance
                || !(1..=search::MAX_ATTEMPTS).contains(&balance.limit)
                || !(1..=balance.limit).contains(&balance.charged)
                || stored.digest != digest(&balance)?
            {
                return Err("Invalid starter allowance or mismatched checkpoint or method".into());
            }
            if balance.limit != limit {
                return Err(format!(
                    "This checkpoint has an allowance of {}. Preview again with that limit.",
                    balance.limit
                )
                .into());
            }
        }
    }
    let remaining = limit - balance.charged;
    let batch = attempts.min(remaining);
    let history_sha256 = crate::ledger::snapshot(path.parent().ok_or("Missing session")?, key)?;
    let token = digest(&(
        "starter-allowance-v1",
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
            target: "best",
            expect: None,
        }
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
