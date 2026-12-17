//! Commands behind the Activity, Applications, Application Details, Network
//! and Connections pages. Every command returns `null` when no database
//! exists yet (collector never ran), so the UI can show an honest empty state.

use netra_storage::{
    AppInfo, AppSummary, AppUsage, Bucket, ConnectionFilter, ConnectionPage, ConnectionView,
    Destination, InterfaceBucket, InterfaceTotal, MAX_EDGES, ProtocolTotal, SessionRow,
    check_edges,
};
use serde::Serialize;

use crate::commands::{CmdError, CmdResult, Db};

const MAX_SPAN_MS: i64 = 400 * 86_400_000;

/// Edges are local bucket boundaries computed by the UI; the range is
/// [first, last). Validated here (not trusted).
fn range_of(edges: &[i64]) -> CmdResult<(i64, i64)> {
    check_edges(edges).map_err(|e| CmdError::new("invalid_argument", e))?;
    let (from, to) = (edges[0], edges[edges.len() - 1]);
    if from < 0 || to - from > MAX_SPAN_MS {
        return Err(CmdError::new(
            "invalid_argument",
            "range must be within 400 days",
        ));
    }
    Ok((from, to))
}

#[derive(Serialize)]
pub struct Activity {
    total_active_ms: i64,
    apps: Vec<AppUsage>,
    series: Vec<Bucket>,
    sessions: Vec<SessionRow>,
}

#[tauri::command(async)]
pub fn activity(db: tauri::State<'_, Db>, edges: Vec<i64>) -> CmdResult<Option<Activity>> {
    let (from, to) = range_of(&edges)?;
    db.with(|s| {
        let apps = s.usage_by_app(from, to)?;
        Ok(Activity {
            total_active_ms: apps.iter().map(|a| a.active_ms).sum(),
            apps,
            series: s.series(&edges, None)?,
            sessions: s.session_rows(from, to, None, 2_000)?,
        })
    })
}

#[tauri::command(async)]
pub fn applications(
    db: tauri::State<'_, Db>,
    edges: Vec<i64>,
) -> CmdResult<Option<Vec<AppSummary>>> {
    let (from, to) = range_of(&edges)?;
    db.with(|s| s.app_summaries(from, to))
}

#[derive(Serialize)]
pub struct AppDetail {
    info: AppInfo,
    summary: Option<AppSummary>,
    series: Vec<Bucket>,
    sessions: Vec<SessionRow>,
    protocols: Vec<ProtocolTotal>,
    destinations: Vec<Destination>,
}

#[tauri::command(async)]
pub fn app_detail(
    db: tauri::State<'_, Db>,
    app_id: i64,
    edges: Vec<i64>,
) -> CmdResult<Option<AppDetail>> {
    let (from, to) = range_of(&edges)?;
    let r = db.with(|s| {
        let Some(info) = s.app_info(app_id)? else {
            return Ok(None);
        };
        Ok(Some(AppDetail {
            info,
            summary: s
                .app_summaries(from, to)?
                .into_iter()
                .find(|a| a.application_id == app_id),
            series: s.series(&edges, Some(app_id))?,
            sessions: s.session_rows(from, to, Some(app_id), 500)?,
            protocols: s.network_by_protocol(from, to, Some(app_id))?,
            destinations: s.destinations(from, to, Some(app_id), 200)?,
        }))
    })?;
    match r {
        Some(None) => Err(CmdError::new(
            "not_found",
            format!("application {app_id} not found"),
        )),
        Some(Some(d)) => Ok(Some(d)),
        None => Ok(None),
    }
}

#[derive(Serialize)]
pub struct NetworkPage {
    bytes_sent: i64,
    bytes_recv: i64,
    series: Vec<Bucket>,
    apps: Vec<AppSummary>,
    protocols: Vec<ProtocolTotal>,
    destinations: Vec<Destination>,
    recent: Vec<ConnectionView>,
    /// Adapter totals (no elevation needed); physical and VPN overlap.
    interfaces: Vec<InterfaceTotal>,
    interface_series: Vec<InterfaceBucket>,
}

#[tauri::command(async)]
pub fn network(db: tauri::State<'_, Db>, edges: Vec<i64>) -> CmdResult<Option<NetworkPage>> {
    let (from, to) = range_of(&edges)?;
    db.with(|s| {
        let (bytes_sent, bytes_recv) = s.network_totals(from, to)?;
        Ok(NetworkPage {
            bytes_sent,
            bytes_recv,
            series: s.series(&edges, None)?,
            apps: s.app_summaries(from, to)?,
            protocols: s.network_by_protocol(from, to, None)?,
            destinations: s.destinations(from, to, None, 50)?,
            recent: s.recent_connections(20)?,
            interfaces: s.interface_totals(from, to)?,
            interface_series: s.interface_series(&edges)?,
        })
    })
}

#[tauri::command(async)]
pub fn connections(
    db: tauri::State<'_, Db>,
    filter: ConnectionFilter,
) -> CmdResult<Option<ConnectionPage>> {
    if filter.from < 0 || filter.from >= filter.to || filter.to - filter.from > MAX_SPAN_MS {
        return Err(CmdError::new(
            "invalid_argument",
            "range must be non-empty and within 400 days",
        ));
    }
    db.with(|s| s.query_connections(&filter))
}

#[allow(dead_code)]
const _: () = assert!(MAX_EDGES >= 400, "daily buckets for 400 days must fit");
