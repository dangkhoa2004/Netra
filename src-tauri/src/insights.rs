//! Global search, Analytics and Network Map queries (read-only).

use netra_storage::{AppSummary, Bucket, Destination, SearchResults, check_edges};
use serde::Serialize;

use crate::commands::{CmdError, CmdResult, Db};

const MAX_SPAN_MS: i64 = 400 * 86_400_000;
const HOUR: i64 = 3_600_000;

#[tauri::command(async)]
pub fn search(db: tauri::State<'_, Db>, q: String) -> CmdResult<Option<SearchResults>> {
    if q.len() > 200 {
        return Err(CmdError::new("invalid_argument", "query too long"));
    }
    db.with(|s| s.search(&q, 8))
}

#[derive(Serialize, Default, Clone, Copy)]
pub struct Totals {
    active_ms: i64,
    bytes_sent: i64,
    bytes_recv: i64,
    apps: usize,
    connections: i64,
}

#[derive(Serialize)]
pub struct AppTrend {
    application_id: i64,
    display_name: String,
    series: Vec<i64>,
}

#[derive(Serialize)]
pub struct Analytics {
    series: Vec<Bucket>,
    current: Totals,
    previous: Totals,
    top_apps: Vec<AppSummary>,
    trends: Vec<AppTrend>,
    /// Active ms per local hour of day (0..24), using the caller's UTC offset.
    hours: Vec<i64>,
    destinations: Vec<Destination>,
}

/// Splits [start, end) by local hour of day into `hours`.
pub fn add_hours(hours: &mut [i64; 24], start: i64, end: i64, offset_ms: i64) {
    let mut t = start;
    while t < end {
        let local = t + offset_ms;
        let h = (local.rem_euclid(24 * HOUR) / HOUR) as usize;
        let next = t - local.rem_euclid(HOUR) + HOUR;
        let piece = end.min(next);
        hours[h] += piece - t;
        t = piece;
    }
}

fn totals(s: &netra_storage::Store, from: i64, to: i64) -> anyhow::Result<Totals> {
    let apps = s.usage_by_app(from, to)?;
    let (bytes_sent, bytes_recv) = s.network_totals(from, to)?;
    Ok(Totals {
        active_ms: apps.iter().map(|a| a.active_ms).sum(),
        bytes_sent,
        bytes_recv,
        apps: apps.len(),
        connections: s.count_connections(from, to)?,
    })
}

#[tauri::command(async)]
pub fn analytics(
    db: tauri::State<'_, Db>,
    edges: Vec<i64>,
    tz_offset_min: i32,
) -> CmdResult<Option<Analytics>> {
    check_edges(&edges).map_err(|e| CmdError::new("invalid_argument", e))?;
    let (from, to) = (edges[0], edges[edges.len() - 1]);
    if from < 0 || to - from > MAX_SPAN_MS || !(-840..=840).contains(&tz_offset_min) {
        return Err(CmdError::new(
            "invalid_argument",
            "range or time zone out of bounds",
        ));
    }
    let span = to - from;
    let offset_ms = i64::from(tz_offset_min) * 60_000;
    db.with(|s| {
        let top_apps: Vec<AppSummary> = s.app_summaries(from, to)?.into_iter().take(10).collect();
        let mut trends = Vec::new();
        for a in top_apps.iter().filter(|a| a.active_ms > 0).take(5) {
            trends.push(AppTrend {
                application_id: a.application_id,
                display_name: a.display_name.clone(),
                series: s
                    .series(&edges, Some(a.application_id))?
                    .iter()
                    .map(|b| b.active_ms)
                    .collect(),
            });
        }
        let mut hours = [0i64; 24];
        for r in s.session_rows(from, to, None, 200_000)? {
            add_hours(&mut hours, r.started_at, r.ended_at, offset_ms);
        }
        Ok(Analytics {
            series: s.series(&edges, None)?,
            current: totals(s, from, to)?,
            previous: totals(s, from - span, from)?,
            top_apps,
            trends,
            hours: hours.to_vec(),
            destinations: s.destinations(from, to, None, 10)?,
        })
    })
}

#[derive(Serialize)]
pub struct MapApp {
    application_id: i64,
    display_name: String,
    connections: i64,
    destinations: Vec<Destination>,
}

/// Observed app → address relationships (+ hostname evidence) for the map.
#[tauri::command(async)]
pub fn network_map(
    db: tauri::State<'_, Db>,
    from: i64,
    to: i64,
    max_apps: u32,
    max_destinations: u32,
) -> CmdResult<Option<Vec<MapApp>>> {
    if from < 0 || from >= to || to - from > MAX_SPAN_MS {
        return Err(CmdError::new("invalid_argument", "invalid range"));
    }
    let (max_apps, max_dest) = (
        max_apps.clamp(1, 40) as usize,
        max_destinations.clamp(1, 30),
    );
    db.with(|s| {
        let mut apps: Vec<AppSummary> = s
            .app_summaries(from, to)?
            .into_iter()
            .filter(|a| a.connections > 0)
            .collect();
        apps.sort_by_key(|a| std::cmp::Reverse(a.connections));
        apps.truncate(max_apps);
        apps.into_iter()
            .map(|a| {
                Ok(MapApp {
                    destinations: s.destinations(from, to, Some(a.application_id), max_dest)?,
                    application_id: a.application_id,
                    display_name: a.display_name,
                    connections: a.connections,
                })
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_split_across_boundaries_with_offset() {
        let mut h = [0i64; 24];
        // 23:30 -> 01:15 UTC with +7 h offset = 06:30 -> 08:15 local.
        add_hours(
            &mut h,
            23 * HOUR + 30 * 60_000,
            25 * HOUR + 15 * 60_000,
            7 * HOUR,
        );
        assert_eq!(h[6], 30 * 60_000);
        assert_eq!(h[7], 60 * 60_000);
        assert_eq!(h[8], 15 * 60_000);
        assert_eq!(h.iter().sum::<i64>(), 105 * 60_000);
    }
}
