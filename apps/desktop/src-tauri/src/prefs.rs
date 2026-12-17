//! UI preferences (startup/tray/window behaviour) in
//! `%LOCALAPPDATA%\Netra\ui-settings.json`. They belong to the UI process and
//! are needed before the web page loads, so they are not in the database
//! (which only the collector writes).

use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

pub const PAGES: &[&str] = &[
    "overview",
    "activity",
    "applications",
    "network",
    "connections",
    "map",
    "analytics",
    "alerts",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    pub launch_at_startup: bool,
    pub start_minimized: bool,
    pub close_to_tray: bool,
    pub startup_page: String,
    pub notify_alerts: bool,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            launch_at_startup: false,
            start_minimized: true,
            close_to_tray: true,
            startup_page: "overview".into(),
            notify_alerts: true,
        }
    }
}

impl UiPrefs {
    pub fn validate(&self) -> Result<(), String> {
        if PAGES.contains(&self.startup_page.as_str()) {
            Ok(())
        } else {
            Err(format!("unknown startup page: {}", self.startup_page))
        }
    }
}

/// Refuse absurd writes; real preferences are a few hundred bytes.
const MAX_BYTES: usize = 64 * 1024;

fn parse(bytes: &[u8]) -> Option<UiPrefs> {
    serde_json::from_slice::<UiPrefs>(bytes)
        .ok()
        .filter(|p| p.validate().is_ok())
}

/// Loads preferences from `dir`. Missing file → defaults. An unreadable file
/// is moved aside (never deleted) and the previous version (`.bak`) is used.
pub fn load_from(dir: &Path) -> UiPrefs {
    let main = dir.join("ui-settings.json");
    match std::fs::read(&main) {
        Ok(b) => {
            if let Some(p) = parse(&b) {
                return p;
            }
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let _ = std::fs::rename(
                &main,
                dir.join(format!("ui-settings.unreadable-{stamp}.json")),
            );
            std::fs::read(dir.join("ui-settings.json.bak"))
                .ok()
                .and_then(|b| parse(&b))
                .unwrap_or_default()
        }
        Err(_) => UiPrefs::default(),
    }
}

pub fn load() -> UiPrefs {
    load_from(&netra_collector::data_dir())
}

/// Atomic, durable write: temp file flushed to disk, previous version kept as
/// `.bak`, then a same-volume rename. A crash leaves the old or the new file.
pub fn save_to(dir: &Path, p: &UiPrefs) -> anyhow::Result<()> {
    p.validate().map_err(anyhow::Error::msg)?;
    let bytes = serde_json::to_vec_pretty(p)?;
    anyhow::ensure!(bytes.len() <= MAX_BYTES, "preferences too large");
    std::fs::create_dir_all(dir)?;
    let (main, tmp, bak) = (
        dir.join("ui-settings.json"),
        dir.join("ui-settings.json.tmp"),
        dir.join("ui-settings.json.bak"),
    );
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    if main.exists() {
        std::fs::copy(&main, &bak)?;
    }
    std::fs::rename(&tmp, &main)?;
    Ok(())
}

pub fn save(p: &UiPrefs) -> anyhow::Result<()> {
    save_to(&netra_collector::data_dir(), p)
}

/// In-memory copy shared by the tray, window events and commands.
#[derive(Default)]
pub struct Prefs(pub Mutex<UiPrefs>);

impl Prefs {
    pub fn get(&self) -> UiPrefs {
        self.0.lock().map(|p| p.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_fill_missing_fields_and_validate_page() {
        let p: UiPrefs = serde_json::from_str(r#"{"close_to_tray":false}"#).unwrap();
        assert!(!p.close_to_tray && p.start_minimized && p.notify_alerts);
        assert!(
            UiPrefs {
                startup_page: "../../etc".into(),
                ..UiPrefs::default()
            }
            .validate()
            .is_err()
        );
        assert!(UiPrefs::default().validate().is_ok());
    }

    #[test]
    fn save_keeps_backup_and_corrupt_file_is_quarantined() {
        let d = std::env::temp_dir().join(format!("netra-prefs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let a = UiPrefs {
            close_to_tray: false,
            ..UiPrefs::default()
        };
        let b = UiPrefs {
            startup_page: "network".into(),
            ..UiPrefs::default()
        };
        save_to(&d, &a).unwrap();
        save_to(&d, &b).unwrap();
        assert_eq!(load_from(&d), b);
        std::fs::write(d.join("ui-settings.json"), b"{ not json").unwrap();
        assert_eq!(load_from(&d), a, "falls back to the previous version");
        let moved = std::fs::read_dir(&d)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("ui-settings.unreadable-")
            });
        assert!(moved, "corrupt file is kept, not deleted");
        assert!(
            save_to(
                &d,
                &UiPrefs {
                    startup_page: "x".into(),
                    ..UiPrefs::default()
                }
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(d);
    }
}
