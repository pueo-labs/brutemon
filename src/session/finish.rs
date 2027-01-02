//! A strict saved-head read. Session::open can initialize storage, flush
//! directories and recover an older save. None of those belong in a preview.
use super::{check_start, is_link, manifest_game, observation_manifest, require_session, store};
use crate::{
    Result,
    fast_finish::{self, Plan},
    game::{self, Game},
};
use std::{
    fs::{self, File},
    io::ErrorKind,
    path::Path,
};

/// Analyze a closed session without creating even a lock file. Keep all
/// filesystem and manifest details out of errors shared with agent callers.
pub fn fastest_finish(directory: &Path) -> Result<Plan> {
    let directory =
        require_session(directory).map_err(|_| "Expected a readable session directory")?;
    let lock_path = directory.join("writer.lock");
    let lock = match fs::symlink_metadata(&lock_path) {
        Ok(metadata) if metadata.is_file() && !is_link(&metadata) => {
            let file = File::open(&lock_path).map_err(|_| "Cannot read the session lock")?;
            file.try_lock_shared()
                .map_err(|_| "Close the session before checking progress")?;
            Some(file)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        _ => return Err("Invalid session lock".into()),
    };
    let (game, save) = read_head(&directory).map_err(|_| {
        "Cannot verify the session and newest save. Check for incomplete revisions or damaged files."
    })?;
    // A newly prepared session has neither a lock file nor a revision store.
    // A first writer must create writer.lock before publishing anything.
    if lock.is_none() && (lock_path.try_exists()? || directory.join("revisions").try_exists()?) {
        return Err("Session changed or lacks its writer lock. Check it before retrying.".into());
    }
    if save.iter().all(|byte| *byte == 0xff) {
        return Err("No saved progress yet. Save in the game before planning.".into());
    }
    fast_finish::plan(game, &save)
}

fn read_head(directory: &Path) -> Result<(Game, Vec<u8>)> {
    for name in [
        "session.json",
        "game.gb",
        "working.sav",
        "source.sav",
        "revisions",
    ] {
        let metadata = match fs::symlink_metadata(directory.join(name)) {
            Ok(metadata) => metadata,
            Err(e)
                if e.kind() == ErrorKind::NotFound
                    && matches!(name, "source.sav" | "revisions") =>
            {
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let expected_type = if name == "revisions" {
            metadata.is_dir()
        } else {
            metadata.is_file()
        };
        if is_link(&metadata) || !expected_type {
            return Err("Invalid session entry".into());
        }
    }
    let manifest = observation_manifest(directory)?;
    let game = manifest_game(&manifest)?;
    let rom = game::read_bounded(&directory.join("game.gb"), game::MAX_ROM_SIZE, "ROM")?;
    if Game::identify(&rom)? != game {
        return Err("Session ROM differs from manifest".into());
    }
    let baseline = game::read_bounded(&directory.join("working.sav"), game.save_bytes(), "save")?;
    check_start(directory, &manifest, game, &baseline)?;
    let (entries, unfinished) = store::published(&directory.join("revisions"))?;
    if !unfinished.is_empty() {
        return Err("Unfinished save publication".into());
    }
    let save = match entries.last() {
        Some((seq, path)) => {
            super::no_link(path)?;
            super::no_link(&path.join("save.sav"))?;
            super::no_link(&path.join("receipt.json"))?;
            store::read_revision(path, &manifest.session_id, game, *seq)?.1
        }
        // Checkpoint SRAM can be captured during an in-game write. A
        // hash proves which bytes were copied, never their publication.
        None if manifest.parent.is_some() => {
            return Err("A checkpoint branch needs its own published save".into());
        }
        None => baseline,
    };
    Ok((game, save))
}
