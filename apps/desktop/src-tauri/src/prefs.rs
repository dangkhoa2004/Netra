//! UI preferences (startup/tray/window behaviour) in
//! `%LOCALAPPDATA%\Netra\ui-settings.json`. They belong to the UI process and
//! are needed before the web page loads, so they are not in the database
//! (which only the collector writes).

use std::path::PathBuf;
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

fn path() -> PathBuf {
    netra_collector::data_dir().join("ui-settings.json")
}

/// Loads preferences; a missing or corrupt file falls back to defaults.
pub fn load() -> UiPrefs {
    std::fs::read(path())
        .ok()
        .and_then(|b| serde_json::from_slice::<UiPrefs>(&b).ok())
        .filter(|p| p.validate().is_ok())
        .unwrap_or_default()
}

/// Atomic write (temp file + rename).
pub fn save(p: &UiPrefs) -> anyhow::Result<()> {
    let path = path();
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(p)?)?;
    std::fs::rename(tmp, path)?;
    Ok(())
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
}
