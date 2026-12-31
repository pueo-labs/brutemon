//! Local file chooser. Listing never opens a game or walks a directory tree.
use super::view::{BrowserRow, StartWindow};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    thread,
};

const LIMIT: usize = 2048;

fn listing(dir: &Path, kind: i32) -> io::Result<(String, Vec<(bool, String)>)> {
    let dir = std::path::absolute(dir)?;
    let mut rows = Vec::new();
    for (i, entry) in fs::read_dir(&dir)?.enumerate() {
        if i == LIMIT {
            return Err(io::Error::other(
                "Large folder. Enter a more specific path.",
            ));
        }
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.chars().any(char::is_control) || name.trim_end() != name {
            continue;
        }
        let Ok(ty) = entry.file_type() else { continue };
        let ext = Path::new(&name)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ty.is_dir()
            || (ty.is_file()
                && match kind {
                    0 => matches!(ext.as_str(), "gb" | "gbc" | "gba"),
                    1 => matches!(ext.as_str(), "sav" | "srm"),
                    _ => false,
                })
        {
            rows.push((ty.is_dir(), name));
        }
    }
    rows.sort_by_cached_key(|(folder, name)| (!*folder, name.to_lowercase()));
    let path = dir
        .into_os_string()
        .into_string()
        .map_err(|_| io::Error::other("Choose a UTF-8 folder."))?;
    Ok((path, rows))
}

pub fn connect(app: &StartWindow) {
    let weak = app.as_weak();
    app.on_browse(move |kind, path, command| {
        let Some(app) = weak.upgrade() else { return };
        if app.get_browsing() {
            return;
        }
        let home = env::var_os("HOME")
            .or_else(|| env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let path = PathBuf::from(path.as_str());
        let path = match command {
            1 => home,
            2 => home.join("Downloads"),
            3 => path.parent().unwrap_or(&path).to_owned(),
            _ if path.as_os_str().is_empty() => home,
            _ => path,
        };
        app.set_browser_kind(kind);
        app.set_browser_error("".into());
        app.set_browser_rows(ModelRc::default());
        app.set_browser_dir(path.to_string_lossy().as_ref().into());
        app.set_browsing(true);
        let window = app.as_weak();
        if let Err(error) = thread::Builder::new().spawn(move || {
            let result = listing(&path, kind);
            let _ = window.upgrade_in_event_loop(move |app| {
                app.set_browsing(false);
                if app.get_browser_kind() != kind {
                    return;
                }
                match result {
                    Ok((dir, rows)) => {
                        let entries = rows
                            .into_iter()
                            .map(|(folder, name)| BrowserRow {
                                path: Path::new(&dir)
                                    .join(&name)
                                    .to_string_lossy()
                                    .as_ref()
                                    .into(),
                                folder,
                                name: name.into(),
                            })
                            .collect::<Vec<_>>();
                        app.set_browser_dir(dir.into());
                        app.set_browser_rows(ModelRc::new(VecModel::from(entries)));
                    }
                    Err(error) => app.set_browser_error(error.to_string().into()),
                }
            });
        }) {
            app.set_browsing(false);
            app.set_browser_error(error.to_string().into());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picker_filters_files_and_never_descends() {
        let dir = env::temp_dir().join(format!(
            "brutemon-picker-{}-{:?}",
            std::process::id(),
            thread::current().id()
        ));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("nested")).unwrap();
        for file in [
            "nested/ignored.gb",
            "A.GBC",
            "緑.gba",
            "file.sav",
            "file.zip",
        ] {
            fs::write(dir.join(file), []).unwrap();
        }
        let names = |kind| {
            listing(&dir, kind)
                .unwrap()
                .1
                .into_iter()
                .map(|(_, name)| name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(0), ["nested", "A.GBC", "緑.gba"]);
        assert_eq!(names(1), ["nested", "file.sav"]);
        assert_eq!(names(2), ["nested"]);
        assert!(listing(&dir.join("missing"), 0).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
