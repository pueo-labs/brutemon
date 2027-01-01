//! Appearance belongs to this user, independent of the selected game library.
use super::{
    companion::{CUSTOM, Companion},
    theme::ThemeKind,
};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub import_folder: String,
    #[serde(default)]
    pub pad_profile: i32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub japanese: bool,
    #[serde(default)]
    pub style: i32,
    #[serde(default)]
    pub plain_backdrop: bool,
    #[serde(default = "super::theme::defaults")]
    pub palettes: [super::theme::Swatches; 3],
    pub theme: String,
    pub show_brute: bool,
    // Older appearance files have only theme and visibility.
    #[serde(default = "default_buddy_name")]
    pub buddy_name: String,
    #[serde(default)]
    pub avatar: i32,
    #[serde(default)]
    pub still_portraits: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<Companion>,
}

fn default_buddy_name() -> String {
    "Brute".into()
}

/// Validate the trimmed name before using it alongside status text.
pub fn valid_name(name: &str) -> bool {
    name.chars().take(21).count() <= 20
        && name.trim() == name
        && name.chars().any(char::is_alphanumeric)
        && !name.chars().any(|c| {
            c.is_control()
                || matches!(
                    c,
                    '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
                        | '\u{2060}'..='\u{206f}' | '\u{feff}'
                )
        })
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            import_folder: String::new(),
            pad_profile: 0,
            japanese: false,
            style: 0,
            plain_backdrop: false,
            palettes: super::theme::defaults(),
            theme: ThemeKind::System(false).name().into(),
            show_brute: true,
            buddy_name: default_buddy_name(),
            avatar: 0,
            still_portraits: false,
            custom: None,
        }
    }
}

impl Preferences {
    fn validate(&self) -> io::Result<()> {
        if super::gamepad::PROFILES
            .get(self.pad_profile as usize)
            .is_none()
        {
            return Err(io::Error::other("Unknown controller profile."));
        }
        if !self.import_folder.is_empty()
            && (!Path::new(&self.import_folder).is_absolute()
                || self.import_folder.chars().any(char::is_control))
        {
            return Err(io::Error::other("Choose an absolute import folder."));
        }
        if !(0..=2).contains(&self.style) {
            return Err(io::Error::other("Unknown interface style."));
        }
        for slot in self.palettes {
            slot.validate().map_err(io::Error::other)?;
        }
        if !ThemeKind::ALL.iter().any(|kind| kind.name() == self.theme) {
            return Err(io::Error::other("Unknown theme."));
        }
        if !valid_name(&self.buddy_name) {
            return Err(io::Error::other(
                "Choose a name of up to 20 characters with at least one letter or number.",
            ));
        }
        if let Some(art) = &self.custom {
            art.compile().map_err(|e| io::Error::other(e.to_string()))?;
        }
        if !(0..CUSTOM).contains(&self.avatar) && !(self.avatar == CUSTOM && self.custom.is_some())
        {
            return Err(io::Error::other("Unknown avatar."));
        }
        Ok(())
    }
}

fn directory() -> Option<PathBuf> {
    directory_from(|key| env::var_os(key).map(PathBuf::from))
}

// Both executable names deliberately share the original per-user directory.
// Keep path selection independent of the display name and of library changes.
fn directory_from(get: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    let absolute = |key: &str| get(key).filter(|p| p.is_absolute());
    if cfg!(windows) {
        Some(absolute("LOCALAPPDATA")?.join("pokebrute"))
    } else if cfg!(target_os = "macos") {
        Some(absolute("HOME")?.join("Library/Application Support/PokéBrute"))
    } else {
        let base =
            absolute("XDG_CONFIG_HOME").or_else(|| Some(absolute("HOME")?.join(".config")))?;
        Some(base.join("pokebrute"))
    }
}

pub fn load() -> Preferences {
    directory().as_deref().and_then(read).unwrap_or_default()
}

pub fn save(settings: &Preferences) -> Result<(), String> {
    let dir = directory().ok_or("No user settings folder is available.")?;
    write(&dir, settings).map_err(|error| format!("Could not save settings: {error}"))
}

// Trust the user's OS config root, but reject links at both app-owned names.
fn plain(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
    }
    #[cfg(not(windows))]
    {
        !meta.is_symlink()
    }
}

fn destination(dir: &Path) -> io::Result<PathBuf> {
    let folder = dir.symlink_metadata()?;
    if !folder.is_dir() || !plain(&folder) {
        return Err(io::Error::other("Expected a regular settings folder."));
    }
    let path = dir.join("preferences.json");
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() && plain(&meta) => Ok(path),
        Ok(_) => Err(io::Error::other("Expected a regular settings file.")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path),
        Err(error) => Err(error),
    }
}

fn read(dir: &Path) -> Option<Preferences> {
    const LIMIT: u64 = 4096;
    let path = destination(dir).ok()?;
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(
        &mut options,
        libc::O_NONBLOCK | libc::O_NOFOLLOW,
    );
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::custom_flags(&mut options, 0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    let file = options.open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || !plain(&meta) || meta.len() > LIMIT {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    let settings: Preferences = serde_json::from_slice(&bytes).ok()?;
    settings.validate().ok()?;
    Some(settings)
}

static NEXT: AtomicU64 = AtomicU64::new(0);

fn unique_name() -> String {
    format!(
        ".preferences-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

fn write(dir: &Path, settings: &Preferences) -> io::Result<()> {
    settings.validate()?;
    let bytes = serde_json::to_vec(settings)?;
    if bytes.len() > 4096 {
        return Err(io::Error::other(
            "Appearance exceeds the settings size limit.",
        ));
    }
    fs::create_dir_all(dir)?;
    let target = destination(dir)?;
    let staged = dir.join(unique_name());
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&staged)?;
    let result = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| fs::rename(&staged, target));
    if result.is_err() {
        let _ = fs::remove_file(staged);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_and_fresh_installs_use_the_same_appearance_file() {
        let base = env::temp_dir().join(unique_name());
        let home = base.join("user");
        let local = base.join("local");
        let xdg = base.join("config");
        let get = |key: &str| match key {
            "LOCALAPPDATA" => Some(local.clone()),
            "HOME" => Some(home.clone()),
            "XDG_CONFIG_HOME" => Some(xdg.clone()),
            _ => None,
        };
        let original = if cfg!(windows) {
            local.join("pokebrute")
        } else if cfg!(target_os = "macos") {
            home.join("Library/Application Support/PokéBrute")
        } else {
            let fallback = directory_from(|key| match key {
                "XDG_CONFIG_HOME" => Some(PathBuf::from("relative")),
                "HOME" => Some(home.clone()),
                _ => None,
            });
            assert_eq!(fallback, Some(home.join(".config/pokebrute")));
            xdg.join("pokebrute")
        };
        assert_eq!(directory_from(|_| None), None);
        let selected = directory_from(get).unwrap();
        assert_eq!(selected, original);
        assert_eq!(read(&selected), None);
        assert!(!base.exists());

        fs::create_dir_all(&original).unwrap();
        let path = original.join("preferences.json");
        let old = r#"{"theme":"Sea glass","show_brute":false,"buddy_name":"Basalt","avatar":4}"#;
        fs::write(&path, old).unwrap();
        let mut prefs = read(&selected).unwrap();
        assert_eq!(prefs.theme, "Sea glass");
        assert!(!prefs.show_brute);
        assert_eq!(prefs.buddy_name, "Basalt");
        assert_eq!(prefs.avatar, 4);
        assert_eq!(fs::read_to_string(&path).unwrap(), old);
        prefs.show_brute = true;
        write(&selected, &prefs).unwrap();
        assert_eq!(read(&original), Some(prefs));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn names_are_bounded_and_cannot_reformat_status_text() {
        for name in ["B", "Ray Ray", "Dr. O'Clock", "ふくろう", "Mélodie-3"] {
            assert!(valid_name(name));
        }
        assert!(valid_name(&"é".repeat(20)));
        assert!(!valid_name(&"é".repeat(21)));
        for name in [
            "",
            " ",
            " - ",
            "---",
            " Ace",
            "Ace ",
            "A\nB",
            "A\tB",
            "A\u{202e}B",
            "A\u{061c}B",
            "A\u{2066}B",
            "A\u{2028}B",
            "A\u{200f}B",
        ] {
            assert!(!valid_name(name));
        }
    }

    #[test]
    fn older_settings_keep_their_theme_and_visibility_when_adding_a_profile() {
        let dir = env::temp_dir().join(unique_name());
        fs::create_dir(&dir).unwrap();
        let path = dir.join("preferences.json");
        fs::write(&path, r#"{"theme":"Sea glass","show_brute":false}"#).unwrap();
        let mut prefs = read(&dir).unwrap();
        assert_eq!(prefs.theme, "Sea glass");
        assert!(!prefs.show_brute);
        assert_eq!(prefs.buddy_name, "Brute");
        assert_eq!(prefs.avatar, 0);
        prefs.buddy_name = "Ray Ray".into();
        assert!(prefs.import_folder.is_empty());
        prefs.import_folder = dir.join("Games").to_str().unwrap().into();
        assert!(!prefs.still_portraits);
        prefs.still_portraits = true;
        prefs.avatar = 2;
        prefs.pad_profile = 4;
        assert!(!prefs.japanese);
        prefs.japanese = true;
        assert_eq!(prefs.style, 0);
        prefs.style = 2;
        prefs.plain_backdrop = true;
        prefs.palettes.swap(0, 1);
        prefs.theme = "Custom 2".into();
        write(&dir, &prefs).unwrap();
        for (name, avatar) in [("", 1), ("Ace", -1), ("Ace", CUSTOM + 1), ("Ace", CUSTOM)] {
            let invalid = Preferences {
                buddy_name: name.into(),
                avatar,
                ..prefs.clone()
            };
            assert!(write(&dir, &invalid).is_err());
            assert_eq!(read(&dir), Some(prefs.clone()));
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn loading_is_read_only_and_a_failed_update_preserves_the_previous_choice() {
        let dir = env::temp_dir().join(unique_name());
        assert_eq!(read(&dir), None);
        assert!(!dir.exists());
        let mut prefs = Preferences::default();
        assert_eq!(prefs.theme, "System");
        assert!(prefs.show_brute);
        write(&dir, &prefs).unwrap();
        prefs.theme = "Sea glass".into();
        prefs.show_brute = false;
        write(&dir, &prefs).unwrap();
        let mut invalid = prefs.clone();
        invalid.theme = "missing".into();
        assert!(write(&dir, &invalid).is_err());
        assert_eq!(read(&dir), Some(prefs));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn each_builtin_and_the_custom_slot_round_trip_independently() {
        let dir = env::temp_dir().join(unique_name());
        for avatar in 0..CUSTOM {
            let prefs = Preferences {
                avatar,
                ..Preferences::default()
            };
            write(&dir, &prefs).unwrap();
            assert_eq!(read(&dir), Some(prefs));
        }
        let custom = serde_json::from_str(include_str!(
            "../../agent/skills/pokebrute/assets/companion.json"
        ))
        .unwrap();
        let prefs = Preferences {
            avatar: CUSTOM,
            custom: Some(custom),
            ..Preferences::default()
        };
        write(&dir, &prefs).unwrap();
        assert_eq!(read(&dir), Some(prefs));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ignore_corrupt_oversized_and_unknown_settings() {
        let dir = env::temp_dir().join(unique_name());
        fs::create_dir(&dir).unwrap();
        let path = dir.join("preferences.json");
        for contents in [
            "{".into(),
            r#"{"theme":"System","show_brute":true,"style":3}"#.into(),
            r#"{"theme":"System","show_brute":true,"style":-1}"#.into(),
            r#"{"theme":"Custom 1","show_brute":true,"palettes":[[0,0,0,0],[0,0,0,0],[0,0,0,0]]}"#
                .into(),
            r#"{"theme":"unknown","show_brute":false}"#.into(),
            r#"{"theme":"System","show_brute":true,"buddy_name":"!"}"#.into(),
            serde_json::json!({"theme":"System","show_brute":true,"avatar":CUSTOM}).to_string(),
            serde_json::json!({"theme":"System","show_brute":true,"avatar":CUSTOM+1}).to_string(),
            format!(
                "{}{}",
                " ".repeat(4096),
                serde_json::to_string(&Preferences::default()).unwrap()
            ),
        ] {
            fs::write(&path, contents).unwrap();
            assert_eq!(read(&dir), None);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn linked_folder_and_file_are_never_used() {
        use std::os::unix::fs::symlink;
        let dir = env::temp_dir().join(unique_name());
        let prefs = Preferences::default();
        write(&dir, &prefs).unwrap();
        let link = dir.join("linked");
        symlink(&dir, &link).unwrap();
        assert_eq!(read(&link), None);
        assert!(write(&link, &prefs).is_err());
        let file = dir.join("preferences.json");
        let old = dir.join("old");
        fs::rename(&file, &old).unwrap();
        symlink(&old, &file).unwrap();
        assert_eq!(read(&dir), None);
        assert!(write(&dir, &prefs).is_err());
        assert!(file.is_symlink());
        fs::remove_dir_all(dir).unwrap();
    }
}
