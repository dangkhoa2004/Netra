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

/// Alert rules (all local; nothing is sent anywhere).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct AlertConfig {
    pub enabled: bool,
    pub new_destination: bool,
    /// Bytes/s an app must exceed for 10 s; 0 = off.
    pub spike_bps: u64,
    /// Bytes/s a non-foreground app must exceed for 30 s; 0 = off.
    pub background_bps: u64,
    /// Daily foreground minutes per app; 0 = off.
    pub usage_minutes: u64,
}

impl Default for AlertConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            new_destination: true,
            spike_bps: 20 * MB,
            background_bps: 5 * MB,
            usage_minutes: 0,
        }
    }
}

const MB: u64 = 1024 * 1024;

impl AlertConfig {
    pub fn load(store: &Store) -> anyhow::Result<Self> {
        let d = Self::default();
        let num = |k: &str, def: u64| -> anyhow::Result<u64> {
            Ok(store
                .get_setting(k)?
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(def))
        };
        Ok(Self {
            enabled: flag(store, "alerts.enabled", d.enabled)?,
            new_destination: flag(store, "alerts.new_destination", d.new_destination)?,
            spike_bps: num("alerts.network_spike_mbps", d.spike_bps / MB)? * MB,
            background_bps: num("alerts.background_mbps", d.background_bps / MB)? * MB,
            usage_minutes: num("alerts.usage_minutes", d.usage_minutes)?,
        })
    }
}

/// Allow-list + validation for settings written over IPC. Returns the
/// normalized value, or an error for unknown keys / invalid values.
pub fn validate_setting(key: &str, value: &str) -> Result<String, String> {
    let int = |lo: u64, hi: u64| -> Result<String, String> {
        value
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|v| (lo..=hi).contains(v))
            .map(|v| v.to_string())
            .ok_or_else(|| format!("{key} must be an integer in {lo}..={hi}"))
    };
    match key {
        "monitoring.usage"
        | "monitoring.network"
        | "monitoring.dns_evidence"
        | "monitoring.idle_detection"
        | "alerts.enabled"
        | "alerts.new_destination" => match value {
            "true" | "false" => Ok(value.to_string()),
            _ => Err(format!("{key} must be true or false")),
        },
        "monitoring.idle_threshold_secs" => int(30, 14_400),
        "retention.minute_network_days" | "retention.connection_days" | "retention.dns_days" => {
            int(1, 3650)
        }
        "retention.hour_network_days" => int(1, 3650),
        // 0 = keep forever
        "retention.session_days" => int(0, 3650),
        "alerts.network_spike_mbps" | "alerts.background_mbps" => int(0, 10_000),
        "alerts.usage_minutes" => int(0, 1_440),
        _ => Err(format!("unknown or read-only setting: {key}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_allow_list() {
        assert_eq!(
            validate_setting("monitoring.idle_threshold_secs", " 120 "),
            Ok("120".into())
        );
        assert!(validate_setting("monitoring.idle_threshold_secs", "5").is_err());
        assert!(validate_setting("collector.paused", "true").is_err());
        assert!(validate_setting("anything", "x").is_err());
        assert!(validate_setting("alerts.enabled", "yes").is_err());
        assert_eq!(
            validate_setting("retention.session_days", "0"),
            Ok("0".into())
        );
    }

    #[test]
    fn alert_config_defaults() {
        let s = Store::open_in_memory().unwrap();
        assert_eq!(AlertConfig::load(&s).unwrap(), AlertConfig::default());
        s.set_setting("alerts.network_spike_mbps", "0").unwrap();
        assert_eq!(AlertConfig::load(&s).unwrap().spike_bps, 0);
    }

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
