//! Settings, data management, backup/restore, export, diagnostics, alerts.
//! Writes go to the collector (sole DB writer) over IPC; file locations come
//! from native dialogs opened here or from fixed app folders — never from JS.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

use netra_collector::ipc::Request;
use netra_storage::{AlertRow, Cell, ClearScope, ExportKind};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri_plugin_dialog::DialogExt;

use crate::commands::{CmdError, CmdResult, Db, collector};

fn ok_or_err(v: Value) -> CmdResult<Value> {
    if v.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(v)
    } else if v.get("state").and_then(Value::as_str) == Some("not_running") {
        Err(CmdError::new(
            "collector",
            "The collector is not running. Start it from the sidebar first.",
        ))
    } else {
        Err(CmdError::new(
            "collector",
            v.get("error")
                .and_then(Value::as_str)
                .unwrap_or("request failed"),
        ))
    }
}

fn data_dir() -> PathBuf {
    netra_collector::data_dir()
}

// ---- settings ----------------------------------------------------------

#[tauri::command(async)]
pub fn settings_get(db: tauri::State<'_, Db>) -> CmdResult<BTreeMap<String, String>> {
    Ok(db
        .with(|s| s.settings())?
        .unwrap_or_default()
        .into_iter()
        .collect())
}

/// Validated by the collector's allow-list (`config::validate_setting`).
#[tauri::command(async)]
pub fn settings_set(values: BTreeMap<String, String>) -> CmdResult<Value> {
    if values.is_empty() || values.len() > 32 {
        return Err(CmdError::new(
            "invalid_argument",
            "1..=32 settings per call",
        ));
    }
    ok_or_err(collector(Request::SetSettings { values })?)
}

#[tauri::command(async)]
pub fn clear_data(db: tauri::State<'_, Db>, scope: ClearScope) -> CmdResult<Value> {
    let r = ok_or_err(collector(Request::ClearData { scope })?);
    db.close(); // reopen so the UI never shows cached pages of deleted data
    r
}

// ---- storage / diagnostics ---------------------------------------------

#[derive(Serialize)]
pub struct StorageInfo {
    data_dir: PathBuf,
    db_bytes: u64,
    wal_bytes: u64,
    backups: Vec<BackupFile>,
    log_bytes: u64,
    schema_version: Option<i64>,
}

#[derive(Serialize)]
pub struct BackupFile {
    name: String,
    bytes: u64,
    modified_ms: i64,
}

fn file_len(p: &std::path::Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

fn list_backups() -> Vec<BackupFile> {
    let mut v: Vec<BackupFile> = std::fs::read_dir(data_dir().join("backups"))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "db"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let modified_ms = m
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_millis() as i64;
            Some(BackupFile {
                name: e.file_name().to_string_lossy().into_owned(),
                bytes: m.len(),
                modified_ms,
            })
        })
        .collect();
    v.sort_by(|a, b| b.name.cmp(&a.name));
    v
}

#[tauri::command(async)]
pub fn storage_info(db: tauri::State<'_, Db>) -> CmdResult<StorageInfo> {
    let dbp = netra_collector::default_db();
    let log_bytes = std::fs::read_dir(data_dir().join("logs"))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().and_then(|e| e.metadata().ok()).map(|m| m.len()))
        .sum();
    Ok(StorageInfo {
        data_dir: data_dir(),
        db_bytes: file_len(&dbp),
        wal_bytes: file_len(&PathBuf::from(format!("{}-wal", dbp.display()))),
        backups: list_backups(),
        log_bytes,
        schema_version: db.with(|s| s.schema_version())?,
    })
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Folder {
    Data,
    Logs,
    Backups,
}

/// Opens one of Netra's own folders in File Explorer (fixed paths only).
#[tauri::command(async)]
pub fn open_folder(folder: Folder) -> CmdResult<()> {
    let p = match folder {
        Folder::Data => data_dir(),
        Folder::Logs => data_dir().join("logs"),
        Folder::Backups => data_dir().join("backups"),
    };
    std::fs::create_dir_all(&p).map_err(|e| CmdError::new("io", e))?;
    std::process::Command::new("explorer.exe")
        .arg(&p)
        .spawn()
        .map_err(|e| CmdError::new("spawn", e))?;
    Ok(())
}

// ---- backup / restore ---------------------------------------------------

#[tauri::command(async)]
pub fn backup_now() -> CmdResult<Value> {
    ok_or_err(collector(Request::Backup)?)
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RestoreSource {
    /// A file from Netra's backups folder, by name (validated).
    Internal { name: String },
    /// Ask the user with a native Open dialog.
    Pick,
}

fn stamp() -> String {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    now.format(time::macros::format_description!(
        "[year][month][day]-[hour][minute][second]"
    ))
    .unwrap_or_else(|_| "now".into())
}

fn wait_collector_stopped() -> anyhow::Result<()> {
    for _ in 0..50 {
        match netra_collector::ipc::request(Request::Status) {
            Err(e) if e.to_string().contains("not running") => {
                // Pipe gone; give the process a moment to release file handles.
                std::thread::sleep(std::time::Duration::from_millis(500));
                return Ok(());
            }
            _ => std::thread::sleep(std::time::Duration::from_millis(200)),
        }
    }
    anyhow::bail!("collector did not stop within 10 s")
}

#[tauri::command(async)]
pub fn restore_backup(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    source: RestoreSource,
) -> CmdResult<Value> {
    let src = match source {
        RestoreSource::Internal { name } => {
            let valid = name.len() < 100
                && name.ends_with(".db")
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                && !name.contains("..");
            if !valid {
                return Err(CmdError::new("invalid_argument", "invalid backup name"));
            }
            data_dir().join("backups").join(name)
        }
        RestoreSource::Pick => {
            let picked = app
                .dialog()
                .file()
                .set_title("Choose a Netra backup to restore")
                .add_filter("Netra database", &["db"])
                .blocking_pick_file();
            match picked.and_then(|f| f.into_path().ok()) {
                Some(p) => p,
                None => return Ok(json!({ "ok": false, "cancelled": true })),
            }
        }
    };
    let was_running = netra_collector::ipc::request(Request::Status).is_ok();
    let r = crate::restore::restore(
        &src,
        &netra_collector::default_db(),
        &stamp(),
        &mut || {
            if was_running {
                let _ = netra_collector::ipc::request(Request::Shutdown);
                wait_collector_stopped()?;
            }
            db.close();
            Ok(())
        },
        &mut || {
            if was_running {
                crate::commands::start_collector().map_err(|e| anyhow::anyhow!("{:?}", e))?;
            }
            Ok(())
        },
    )
    .map_err(|e| CmdError::new("restore", format!("{e:#}")))?;
    Ok(json!({ "ok": true, "schema_version": r.schema_version, "rollback": r.rollback }))
}

// ---- export -------------------------------------------------------------

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Csv,
    Json,
}

fn iso(ms: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .ok()
        .and_then(|t| {
            t.format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .unwrap_or_default()
}

fn csv_field(s: &str) -> String {
    // Quote when needed; neutralise spreadsheet formula injection.
    let s = if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

fn cell_text(c: &Cell) -> String {
    match c {
        Cell::Int(v) => v.to_string(),
        Cell::Text(t) => t.clone(),
        Cell::Time(ms) => iso(*ms),
        Cell::Null => String::new(),
    }
}

fn cell_json(c: &Cell) -> Value {
    match c {
        Cell::Int(v) => json!(v),
        Cell::Text(t) => json!(t),
        Cell::Time(ms) => json!(iso(*ms)),
        Cell::Null => Value::Null,
    }
}

pub fn write_export(
    store: &netra_storage::Store,
    kind: ExportKind,
    format: ExportFormat,
    from: i64,
    to: i64,
    out: &mut dyn Write,
) -> anyhow::Result<u64> {
    let headers = kind.headers();
    match format {
        ExportFormat::Csv => {
            out.write_all(b"\xEF\xBB\xBF")?; // UTF-8 BOM so Excel detects the encoding
            writeln!(out, "{}", headers.join(","))?;
            store.export(kind, from, to, &mut |cells| {
                let line: Vec<String> = cells.iter().map(|c| csv_field(&cell_text(c))).collect();
                writeln!(out, "{}", line.join(","))?;
                Ok(())
            })
        }
        ExportFormat::Json => {
            write!(
                out,
                "{{\"netra_export\":{{\"kind\":{},\"from\":{},\"to\":{},\"columns\":{}}},\"rows\":[",
                json!(kind),
                json!(iso(from)),
                json!(iso(to)),
                json!(headers)
            )?;
            let mut first = true;
            let n = store.export(kind, from, to, &mut |cells| {
                let obj: serde_json::Map<String, Value> = headers
                    .iter()
                    .zip(cells)
                    .map(|(h, c)| ((*h).to_string(), cell_json(c)))
                    .collect();
                if !first {
                    out.write_all(b",")?;
                }
                first = false;
                serde_json::to_writer(&mut *out, &obj)?;
                Ok(())
            })?;
            out.write_all(b"]}")?;
            Ok(n)
        }
    }
}

#[tauri::command(async)]
pub fn export_data(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    kind: ExportKind,
    format: ExportFormat,
    from: i64,
    to: i64,
) -> CmdResult<Value> {
    if from < 0 || from >= to {
        return Err(CmdError::new("invalid_argument", "invalid range"));
    }
    let ext = if format == ExportFormat::Csv {
        "csv"
    } else {
        "json"
    };
    let name = format!(
        "netra-{}-{}.{ext}",
        serde_json::to_value(kind)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default(),
        stamp()
    );
    let Some(path) = app
        .dialog()
        .file()
        .set_title("Export Netra data")
        .set_file_name(&name)
        .add_filter(if ext == "csv" { "CSV" } else { "JSON" }, &[ext])
        .blocking_save_file()
        .and_then(|f| f.into_path().ok())
    else {
        return Ok(json!({ "ok": false, "cancelled": true }));
    };
    let rows = db
        .with(|s| {
            let tmp = path.with_extension(format!("{ext}.partial"));
            let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
            let n = write_export(s, kind, format, from, to, &mut f)?;
            f.flush()?;
            drop(f);
            std::fs::rename(&tmp, &path)?;
            Ok(n)
        })?
        .ok_or_else(|| CmdError::new("database", "no data yet"))?;
    Ok(json!({ "ok": true, "rows": rows, "path": path }))
}

// ---- alerts --------------------------------------------------------------

#[derive(Serialize)]
pub struct AlertsPage {
    unread: i64,
    alerts: Vec<AlertRow>,
}

#[tauri::command(async)]
pub fn alerts_list(db: tauri::State<'_, Db>) -> CmdResult<Option<AlertsPage>> {
    db.with(|s| {
        Ok(AlertsPage {
            unread: s.unread_alerts()?,
            alerts: s.list_alerts(500)?,
        })
    })
}

#[tauri::command(async)]
pub fn alerts_mark_read() -> CmdResult<Value> {
    ok_or_err(collector(Request::MarkAlertsRead)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_escaping_and_formula_guard() {
        assert_eq!(csv_field("plain"), "plain");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_field("=cmd()"), "'=cmd()");
    }

    #[test]
    fn export_formats() {
        let mut s = netra_storage::Store::open_in_memory().unwrap();
        let app = netra_storage::AppIdentity::from_image_path(Some(r"C:\x\a,b.exe"), false);
        s.write(
            &netra_storage::Batch {
                sessions: vec![netra_storage::SessionRecord {
                    app,
                    pid: 7,
                    started_at: 0,
                    ended_at: 60_000,
                }],
                ..Default::default()
            },
            0,
        )
        .unwrap();
        let mut csv = Vec::new();
        assert_eq!(
            write_export(
                &s,
                ExportKind::Usage,
                ExportFormat::Csv,
                0,
                1_000_000,
                &mut csv
            )
            .unwrap(),
            1
        );
        let text = String::from_utf8(csv).unwrap();
        assert!(text.contains("application,executable,pid,started_at,ended_at,duration_ms"));
        assert!(
            text.contains("\"a,b\",\"a,b.exe\",7,1970-01-01T00:00:00Z,1970-01-01T00:01:00Z,60000")
        );
        let mut js = Vec::new();
        write_export(
            &s,
            ExportKind::Usage,
            ExportFormat::Json,
            0,
            1_000_000,
            &mut js,
        )
        .unwrap();
        let v: Value = serde_json::from_slice(&js).unwrap();
        assert_eq!(v["rows"][0]["duration_ms"], 60000);
        assert_eq!(v["netra_export"]["kind"], "usage");
    }
}
