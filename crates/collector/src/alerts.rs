//! Local alert rules. Wording describes behaviour relative to the user's own
//! thresholds ("Unusual network activity") and never claims a security
//! finding: Netra has no malware detection engine.

use std::collections::HashMap;

use netra_storage::{Store, WriteOutcome};

use crate::Millis;
use crate::config::AlertConfig;

pub const SPIKE: &str = "network_spike";
pub const BACKGROUND: &str = "background_network";
pub const NEW_DESTINATION: &str = "new_destination";
pub const USAGE: &str = "usage_threshold";

const SPIKE_SECS: u32 = 10;
const BACKGROUND_SECS: u32 = 30;
const COOLDOWN_MS: Millis = 30 * 60_000;
const NEW_DEST_COOLDOWN_MS: Millis = 60 * 60_000;
/// Apps first seen less than this long ago are still "learning": every
/// address is new for them, so no new-destination alerts yet.
const LEARNING_MS: Millis = 24 * 3_600_000;

/// An engine-detected condition, resolved to an application id by the writer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trigger {
    pub kind: &'static str,
    pub identity_key: String,
    pub display_name: String,
    pub detail: String,
}

fn mbps(bps: u64) -> String {
    format!("{:.1} MB/s", bps as f64 / 1_048_576.0)
}

/// Tracks consecutive seconds above thresholds, per application.
#[derive(Default)]
pub struct RateWatch {
    above: HashMap<String, (u32, u32)>, // (spike secs, background secs)
}

impl RateWatch {
    /// Feed one ~1 s sample of per-app rates. `foreground` is the identity
    /// key of the foreground app. Returns conditions that just became true.
    pub fn feed(
        &mut self,
        cfg: &AlertConfig,
        rates: &[(String, String, u64)],
        foreground: Option<&str>,
    ) -> Vec<Trigger> {
        let mut out = Vec::new();
        if !cfg.enabled {
            self.above.clear();
            return out;
        }
        let mut next = HashMap::new();
        for (key, name, bps) in rates {
            let (s, b) = self.above.get(key).copied().unwrap_or((0, 0));
            let s = if cfg.spike_bps > 0 && *bps >= cfg.spike_bps {
                s + 1
            } else {
                0
            };
            let bg = cfg.background_bps > 0
                && *bps >= cfg.background_bps
                && foreground != Some(key.as_str());
            let b = if bg { b + 1 } else { 0 };
            if s == SPIKE_SECS {
                out.push(Trigger {
                    kind: SPIKE,
                    identity_key: key.clone(),
                    display_name: name.clone(),
                    detail: format!(
                        "{name} transferred above {} for {SPIKE_SECS} s (now {}).",
                        mbps(cfg.spike_bps),
                        mbps(*bps)
                    ),
                });
            }
            if b == BACKGROUND_SECS {
                out.push(Trigger {
                    kind: BACKGROUND,
                    identity_key: key.clone(),
                    display_name: name.clone(),
                    detail: format!(
                        "{name} transferred above {} for {BACKGROUND_SECS} s while not in the foreground.",
                        mbps(cfg.background_bps)
                    ),
                });
            }
            if s > 0 || b > 0 {
                next.insert(key.clone(), (s, b));
            }
        }
        self.above = next;
        out
    }
}

fn title(kind: &str) -> &'static str {
    match kind {
        SPIKE => "Unusual network activity",
        BACKGROUND => "High background network activity",
        NEW_DESTINATION => "New remote address",
        USAGE => "Usage limit reached",
        _ => "Notice",
    }
}

/// Inserts an alert unless one of the same kind for the same app is within
/// the cooldown. Returns true when an alert was created.
pub fn raise(
    store: &Store,
    kind: &str,
    app_id: Option<i64>,
    detail: &str,
    cooldown: Millis,
    now: Millis,
) -> anyhow::Result<bool> {
    if let Some(last) = store.last_alert_at(kind, app_id)?
        && now - last < cooldown
    {
        return Ok(false);
    }
    store.insert_alert(kind, app_id, title(kind), detail, now)?;
    tracing::info!(kind, "alert raised");
    Ok(true)
}

pub fn handle_trigger(store: &Store, t: &Trigger, now: Millis) -> anyhow::Result<bool> {
    let app_id = store.app_id_by_key(&t.identity_key)?.map(|(id, _)| id);
    raise(store, t.kind, app_id, &t.detail, COOLDOWN_MS, now)
}

/// One alert per app per hour, summarising how many new addresses appeared.
pub fn handle_new_destinations(
    store: &Store,
    cfg: &AlertConfig,
    out: &WriteOutcome,
    now: Millis,
) -> anyhow::Result<usize> {
    if !cfg.enabled || !cfg.new_destination {
        return Ok(0);
    }
    let mut per_app: HashMap<i64, (String, Vec<&str>)> = HashMap::new();
    for d in out
        .new_destinations
        .iter()
        .filter(|d| now - d.app_first_seen_at >= LEARNING_MS)
    {
        per_app
            .entry(d.application_id)
            .or_insert_with(|| (d.display_name.clone(), vec![]))
            .1
            .push(&d.remote_address);
    }
    let mut n = 0;
    for (app_id, (name, addrs)) in per_app {
        let more = if addrs.len() > 1 {
            format!(" and {} more", addrs.len() - 1)
        } else {
            String::new()
        };
        let detail = format!(
            "{name} connected to {}{more}, an address it had not been seen contacting before. Shared hosting and CDNs change addresses often, so this is informational.",
            addrs[0]
        );
        if raise(
            store,
            NEW_DESTINATION,
            Some(app_id),
            &detail,
            NEW_DEST_COOLDOWN_MS,
            now,
        )? {
            n += 1;
        }
    }
    Ok(n)
}

/// Daily per-app foreground limit; at most one alert per app per local day.
pub fn check_usage(
    store: &Store,
    cfg: &AlertConfig,
    app_ids: &[i64],
    local_midnight: Millis,
    now: Millis,
) -> anyhow::Result<usize> {
    if !cfg.enabled || cfg.usage_minutes == 0 {
        return Ok(0);
    }
    let mut n = 0;
    for &id in app_ids {
        let used = store.app_usage_since(id, local_midnight)?;
        if used < (cfg.usage_minutes as i64) * 60_000 {
            continue;
        }
        if store
            .last_alert_at(USAGE, Some(id))?
            .is_some_and(|t| t >= local_midnight)
        {
            continue;
        }
        let detail = format!("Used for more than {} min today.", cfg.usage_minutes);
        store.insert_alert(USAGE, Some(id), title(USAGE), &detail, now)?;
        n += 1;
    }
    Ok(n)
}

/// Start of the current local day in UTC ms (falls back to UTC midnight if
/// the local offset cannot be determined).
pub fn local_midnight(now: Millis) -> Millis {
    let offset = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    let off_ms = i64::from(offset.whole_seconds()) * 1000;
    let local = now + off_ms;
    local - local.rem_euclid(86_400_000) - off_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> AlertConfig {
        AlertConfig {
            enabled: true,
            new_destination: true,
            spike_bps: 100,
            background_bps: 50,
            usage_minutes: 1,
        }
    }

    #[test]
    fn spike_fires_once_after_sustained_rate() {
        let mut w = RateWatch::default();
        let r = vec![("k".to_string(), "app".to_string(), 200u64)];
        let fired: Vec<_> = (0..25)
            .flat_map(|_| w.feed(&cfg(), &r, Some("k")))
            .collect();
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].kind, SPIKE);
        // A drop resets the counter.
        assert!(w.feed(&cfg(), &[], None).is_empty());
        assert!(w.above.is_empty());
    }

    #[test]
    fn background_only_when_not_foreground() {
        let mut w = RateWatch::default();
        let r = vec![("k".to_string(), "app".to_string(), 60u64)];
        let fg: Vec<_> = (0..40)
            .flat_map(|_| w.feed(&cfg(), &r, Some("k")))
            .collect();
        assert!(fg.is_empty());
        let bg: Vec<_> = (0..40)
            .flat_map(|_| w.feed(&cfg(), &r, Some("other")))
            .collect();
        assert_eq!(bg.iter().filter(|t| t.kind == BACKGROUND).count(), 1);
    }

    #[test]
    fn disabled_config_never_fires() {
        let mut w = RateWatch::default();
        let off = AlertConfig {
            enabled: false,
            ..cfg()
        };
        let r = vec![("k".to_string(), "app".to_string(), 1_000_000u64)];
        assert!(
            (0..60)
                .flat_map(|_| w.feed(&off, &r, None))
                .next()
                .is_none()
        );
    }

    #[test]
    fn cooldown_and_learning_period() {
        use netra_storage::NewDestination;
        let s = Store::open_in_memory().unwrap();
        let now = 10 * LEARNING_MS;
        let dest = |first| WriteOutcome {
            new_destinations: vec![NewDestination {
                application_id: 0,
                display_name: "x".into(),
                remote_address: "1.1.1.1".into(),
                app_first_seen_at: first,
            }],
        };
        // Learning: app first seen 1 h ago -> no alert.
        assert_eq!(
            handle_new_destinations(&s, &cfg(), &dest(now - 3_600_000), now).unwrap(),
            0
        );
        assert!(raise(&s, SPIKE, None, "d", COOLDOWN_MS, now).unwrap());
        assert!(!raise(&s, SPIKE, None, "d", COOLDOWN_MS, now + 1000).unwrap());
        assert!(raise(&s, SPIKE, None, "d", COOLDOWN_MS, now + COOLDOWN_MS).unwrap());
    }

    #[test]
    fn midnight_is_within_last_day() {
        let now = 1_797_480_000_000;
        let m = local_midnight(now);
        assert!(m <= now && now - m < 86_400_000);
    }
}
