//! Collector settings, stored in the `settings` table (UI writes them, then
//! sends `reload_settings`).

use netra_storage::Store;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Settings {
    pub usage_monitoring: bool,
    pub network_monitoring: bool,
    pub dns_evidence: bool,
    pub idle_detection: bool,
    pub idle_threshold_secs: u64,
    pub paused: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            usage_monitoring: true,
            network_monitoring: true,
            dns_evidence: true,
            idle_detection: true,
            idle_threshold_secs: 300,
            paused: false,
        }
    }
}

pub const KEY_PAUSED: &str = "collector.paused";

fn flag(store: &Store, key: &str, default: bool) -> anyhow::Result<bool> {
    Ok(match store.get_setting(key)?.as_deref() {
        Some("true") => true,
        Some("false") => false,
        Some(other) => {
            tracing::warn!(key, value = other, "invalid boolean setting, using default");
            default
        }
        None => default,
    })
}

impl Settings {
    pub fn load(store: &Store) -> anyhow::Result<Self> {
        let d = Self::default();
        let idle = match store.get_setting("monitoring.idle_threshold_secs")? {
            // Clamp: below 30 s would end sessions while reading; above 4 h
            // effectively disables idle detection (use the flag for that).
            Some(v) => v
                .parse::<u64>()
                .map(|v| v.clamp(30, 14_400))
                .unwrap_or(d.idle_threshold_secs),
            None => d.idle_threshold_secs,
        };
        Ok(Self {
            usage_monitoring: flag(store, "monitoring.usage", d.usage_monitoring)?,
            network_monitoring: flag(store, "monitoring.network", d.network_monitoring)?,
            dns_evidence: flag(store, "monitoring.dns_evidence", d.dns_evidence)?,
            idle_detection: flag(store, "monitoring.idle_detection", d.idle_detection)?,
            idle_threshold_secs: idle,
            paused: flag(store, KEY_PAUSED, d.paused)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_overrides() {
        let s = Store::open_in_memory().unwrap();
        assert_eq!(Settings::load(&s).unwrap(), Settings::default());
        s.set_setting("monitoring.idle_threshold_secs", "5")
            .unwrap();
        s.set_setting("monitoring.dns_evidence", "false").unwrap();
        s.set_setting(KEY_PAUSED, "garbage").unwrap();
        let l = Settings::load(&s).unwrap();
        assert_eq!(
            (l.idle_threshold_secs, l.dns_evidence, l.paused),
            (30, false, false)
        );
    }
}
