//! Read-only preflight for a GB save write. Never infer lineage from a filename.
use pokebrute::{
    Result,
    game::{self, Game},
};
use serde_json::{Value, json};
use std::path::Path;

pub(super) fn sibling(file: &Path) -> Result<Option<Value>> {
    let path = file.with_file_name("receipt.json");
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => Ok(Some(game::read_json(&path, 1 << 20, "receipt")?)),
        Ok(_) => Err("Expected an ordinary receipt.json file beside the save".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Cannot inspect receipt.json: {e}").into()),
    }
}

#[derive(Debug, PartialEq)]
enum Origin<'a> {
    Export(Option<&'a str>),
    Dump,
    Backup(&'a str),
    Missing,
}

fn origin<'a>(
    game: Game,
    file: &[u8],
    sram: &[u8],
    receipt: Option<&'a Value>,
) -> Result<Origin<'a>> {
    let Some(r) = receipt else {
        return Ok(Origin::Missing);
    };
    if r["rom_sha256"] != game.rom_sha256() {
        return Err("The receipt names a different ROM or lacks a ROM digest".into());
    }
    let proposed = game::sha256(sram);
    let export = r.get("game_id").is_some()
        || r.get("source_sram_sha256").is_some()
        || r.get("kind").is_some();
    let backup = r.get("replaced_by_sha256").is_some();
    let dump = r.get("save_sha256").is_some();
    match (export, backup, dump) {
        (true, false, false) => {
            if r["kind"] != "cartridge_sram"
                || r["game_id"] != game.id()
                || r["bytes"] != sram.len()
                || r["save"]["sha256"] != proposed
                || r.get("sram_sha256").is_some()
            {
                return Err("Export receipt mismatch. Check the game, byte count and save digest. Keep each save beside its original receipt.json.".into());
            }
            match &r["source_sram_sha256"] {
                Value::Null => Ok(Origin::Export(None)),
                Value::String(s) => Ok(Origin::Export(Some(s))),
                _ => Err("Invalid export source in receipt.json".into()),
            }
        }
        (false, true, false) if r["game"] == game.id() && r["sram_sha256"] == proposed => {
            Ok(Origin::Backup(
                r["replaced_by_sha256"]
                    .as_str()
                    .ok_or("Invalid backup replacement digest")?,
            ))
        }
        (false, false, true)
            if r["game"] == game.id()
                && r["sram_sha256"] == proposed
                && r["save_bytes"] == file.len()
                && r["save_sha256"] == game::sha256(file)
                && r["save_reads_agree"] == true =>
        {
            Ok(Origin::Dump)
        }
        _ => Err(
            "Unrecognized or mismatched receipt.json. Keep the original save and receipt together."
                .into(),
        ),
    }
}

#[derive(Debug)]
pub(super) struct Plan<'a> {
    pub started_from: Option<&'a str>,
    pub moved_on: bool,
    pub unknown_origin: bool,
    pub new_summary: Value,
    pub code: String,
}

pub(super) fn plan<'a>(
    game: Game,
    key: &str,
    current: &[u8],
    file: &[u8],
    receipt: Option<&'a Value>,
    replace: bool,
) -> Result<Plan<'a>> {
    let new = game::cartridge_sram(file)?;
    if current.len() != game.save_bytes() || new.len() != current.len() {
        return Err("Save size does not match cartridge".into());
    }
    let source = origin(game, file, new, receipt)?;
    let held = game::sha256(current);
    let restoring = source == Origin::Backup(&held);
    let new_summary=match game.inspect_save(new) {
        Ok(summary) => serde_json::to_value(summary)?,
        Err(error) if restoring => json!({"restoring_backup":true,"check":error.to_string()}),
        Err(_) if matches!(source,Origin::Backup(_)) => return Err("Cannot restore a blank or damaged backup because the cartridge does not hold the exact replacement. A partial write can cause this. Keep cart-before.sav, its receipt and the proposed save. Dump the cartridge to a new directory for recovery. Nothing was written.".into()),
        Err(error) => return Err(format!("The file is not a valid {} save: {error}",game.name()).into()),
    };
    let started_from = match source {
        Origin::Export(source) => source,
        _ => None,
    };
    let moved_on = started_from.is_some_and(|hash| hash != held) && current != new;
    let unknown_origin = started_from.is_none()
        && !restoring
        && current != new
        && game.inspect_save(current).is_ok();
    if !replace {
        if moved_on && game.inspect_save(current).is_err() {
            return Err("The cartridge's save does not pass its checks. After an interrupted write keep both files and the backup receipt. Dump the cartridge separately before recovery. Nothing was written.".into());
        }
        if moved_on {
            return Err("The cartridge no longer holds the save this file was made from: it has progress since. Nothing was written. Dump the cartridge and hunt from that save, or run again with --replace-progress to replace it after backup.".into());
        }
        if unknown_origin {
            return Err("Nothing says which save this file was made from. Nothing was written. Use an export from this cartridge or --replace-progress to replace the current save after backup.".into());
        }
    }
    let code = game::sha256(&[game.rom_sha256().as_bytes(), key.as_bytes(), current, new].concat())
        [..12]
        .to_owned();
    Ok(Plan {
        started_from,
        moved_on,
        unknown_origin,
        new_summary,
        code,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const GAME: Game = Game::Yellow;
    fn save(id: u8) -> Vec<u8> {
        let mut save = game::make_valid_yellow_save();
        save[0] = id;
        GAME.inspect_save(&save).unwrap();
        save
    }
    fn export(current: &[u8], proposed: &[u8]) -> Value {
        json!({"kind":"cartridge_sram","game_id":GAME.id(),"rom_sha256":GAME.rom_sha256(),
            "bytes":proposed.len(),"save":{"sha256":game::sha256(proposed)},
            "source_sram_sha256":game::sha256(current)})
    }
    #[test]
    fn same_game_saves_cannot_borrow_another_exports_lineage() {
        let (current, a, b) = (save(1), save(2), save(3));
        for (file, other) in [(&a, &b), (&b, &a)] {
            let receipt = export(&current, file);
            let matched = plan(GAME, "key", &current, file, Some(&receipt), false).unwrap();
            assert!(!matched.unknown_origin && !matched.moved_on);
            assert!(plan(GAME, "key", &current, other, Some(&receipt), true).is_err());
            for (field, bad) in [
                ("bytes", json!(0)),
                ("rom_sha256", json!("wrong")),
                ("game_id", json!("other")),
                ("replaced_by_sha256", json!(game::sha256(&current))),
                ("save", json!({})),
            ] {
                let mut stale = receipt.clone();
                stale[field] = bad;
                assert!(plan(GAME, "key", &current, file, Some(&stale), true).is_err());
            }
            let changed = plan(GAME, "key", other, file, Some(&receipt), true).unwrap();
            assert!(changed.moved_on);
            assert_ne!(matched.code, changed.code);
            assert!(plan(GAME, "key", other, file, Some(&receipt), false).is_err());
            assert!(plan(GAME, "key", &current, file, None, false).is_err());
            assert!(
                plan(GAME, "key", &current, file, None, true)
                    .unwrap()
                    .unknown_origin
            );
        }
    }
    #[test]
    fn dumps_bind_the_whole_file_but_only_export_sram_proves_lineage() {
        let current = save(1);
        let mut file = save(2);
        let receipt = export(&current, &file);
        file.extend([0; 48]);
        let dump = json!({"game":GAME.id(),"rom_sha256":GAME.rom_sha256(),"save_bytes":file.len(),
            "save_sha256":game::sha256(&file),"sram_sha256":game::sha256(game::cartridge_sram(&file).unwrap()),"save_reads_agree":true});
        assert!(
            plan(GAME, "key", &current, &file, Some(&dump), true)
                .unwrap()
                .unknown_origin
        );
        *file.last_mut().unwrap() = 1;
        assert!(plan(GAME, "key", &current, &file, Some(&dump), true).is_err());
        assert!(plan(GAME, "key", &current, &file, Some(&receipt), false).is_ok());
    }
    #[test]
    fn damaged_backup_requires_the_exact_replacement_even_with_override() {
        let replacement = save(2);
        let mut partial = replacement.clone();
        partial[1000..].fill(0xff);
        for backup in [GAME.blank_save(), partial.clone()] {
            assert!(GAME.inspect_save(&backup).is_err());
            let receipt = json!({"game":GAME.id(),"rom_sha256":GAME.rom_sha256(),
              "sram_sha256":game::sha256(&backup),"replaced_by_sha256":game::sha256(&replacement)});
            let restored = plan(GAME, "key", &replacement, &backup, Some(&receipt), false).unwrap();
            assert_eq!(restored.new_summary["restoring_backup"], true);
            let err = plan(GAME, "key", &partial, &backup, Some(&receipt), true).unwrap_err();
            assert!(err.to_string().contains("Keep cart-before.sav"));
        }
    }
}
