//! Dedicated SQLite writer thread — the only code that writes the database.
//!
//! The engine never blocks on disk: it `try_submit`s batches into a bounded
//! queue. When the queue is full the engine keeps merging into its own
//! backlog and sheds low-value records past a cap (see `Batch::shed`).
//! Control requests (settings, clear, backup, alerts) carry a reply channel.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use netra_storage::{Batch, ClearScope, Store};

use crate::Millis;
use crate::alerts::{self, Trigger};
use crate::config::AlertConfig;

const QUEUE: usize = 8;
const KEEP_BACKUPS: usize = 10;

pub type Reply<T> = Sender<Result<T, String>>;

pub enum WriterMsg {
    Batch(Batch, Millis),
    Cleanup(Millis),
    Status(&'static str, String, Millis),
    Setting(&'static str, String),
    SetSettings(Vec<(String, String)>, Reply<()>),
    Clear(ClearScope, Reply<usize>),
    Backup(Reply<PathBuf>),
    MarkAlertsRead(Millis, Reply<usize>),
    Alert(Trigger, Millis),
    AlertConfig(AlertConfig),
    Stop,
}

#[derive(Default)]
pub struct WriterStats {
    pub batches: AtomicU64,
    pub records: AtomicU64,
    pub errors: AtomicU64,
    pub alerts: AtomicU64,
    pub last_error: Mutex<Option<String>>,
}

impl WriterStats {
    fn fail(&self, what: &str, e: &anyhow::Error) {
        self.errors.fetch_add(1, Ordering::Relaxed);
        tracing::error!(error = %e, what, "database write failed");
        if let Ok(mut l) = self.last_error.lock() {
            *l = Some(format!("{what}: {e}"));
        }
    }
}

pub struct Writer {
    tx: SyncSender<WriterMsg>,
    handle: Option<JoinHandle<()>>,
    pub stats: Arc<WriterStats>,
}

fn backup_name() -> String {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let fmt = time::macros::format_description!("[year][month][day]-[hour][minute][second]");
    format!(
        "netra-{}.db",
        now.format(&fmt).unwrap_or_else(|_| "backup".into())
    )
}

/// Online backup into `dir`, keeping the newest `KEEP_BACKUPS` files.
pub fn backup_into(store: &Store, dir: &std::path::Path) -> anyhow::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(backup_name());
    let tmp = path.with_extension("db.partial");
    store.backup_to(&tmp)?;
    std::fs::rename(&tmp, &path)?;
    let mut old: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension().is_some_and(|x| x == "db")
                && p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("netra-"))
        })
        .collect();
    old.sort();
    let excess = old.len().saturating_sub(KEEP_BACKUPS);
    for p in old.into_iter().take(excess) {
        let _ = std::fs::remove_file(p);
    }
    Ok(path)
}

fn after_batch(
    store: &Store,
    cfg: &AlertConfig,
    b: &Batch,
    o: &netra_storage::WriteOutcome,
    now: Millis,
) -> anyhow::Result<usize> {
    let mut session_apps: Vec<i64> = Vec::new();
    for s in &b.sessions {
        if let Some((id, _)) = store.app_id_by_key(&s.app.identity_key)? {
            session_apps.push(id);
        }
    }
    session_apps.sort_unstable();
    session_apps.dedup();
    Ok(alerts::handle_new_destinations(store, cfg, o, now)?
        + alerts::check_usage(store, cfg, &session_apps, alerts::local_midnight(now), now)?)
}

impl Writer {
    pub fn spawn(
        mut store: Store,
        mut alert_cfg: AlertConfig,
        backup_dir: PathBuf,
    ) -> anyhow::Result<Self> {
        let (tx, rx) = sync_channel::<WriterMsg>(QUEUE);
        let stats = Arc::new(WriterStats::default());
        let st = stats.clone();
        let handle = std::thread::Builder::new().name("netra-writer".into()).spawn(move || {
            for msg in rx {
                match msg {
                    WriterMsg::Batch(b, now) => {
                        // Retry transient failures (e.g. SQLITE_BUSY while a
                        // backup runs) before counting an error.
                        let mut attempt = 0;
                        let outcome = loop {
                            match store.write(&b, now) {
                                Ok(o) => {
                                    st.batches.fetch_add(1, Ordering::Relaxed);
                                    st.records.fetch_add(b.len() as u64, Ordering::Relaxed);
                                    break Some(o);
                                }
                                Err(e) if attempt < 2 => {
                                    tracing::warn!(error = %e, attempt, "batch write failed, retrying");
                                    attempt += 1;
                                    std::thread::sleep(Duration::from_millis(250 * attempt));
                                }
                                Err(e) => {
                                    st.fail("batch", &e);
                                    break None;
                                }
                            }
                        };
                        if let Some(o) = outcome {
                            match after_batch(&store, &alert_cfg, &b, &o, now) {
                                Ok(n) => {
                                    st.alerts.fetch_add(n as u64, Ordering::Relaxed);
                                }
                                Err(e) => st.fail("alerts", &e),
                            }
                        }
                    }
                    WriterMsg::Cleanup(now) => {
                        let r = match store.retention() {
                            Ok(r) => r,
                            Err(e) => {
                                st.fail("retention settings", &e);
                                continue;
                            }
                        };
                        // Bounded: at most 20 steps per request; the next
                        // scheduled cleanup continues where this stopped.
                        for _ in 0..20 {
                            match store.cleanup_step(&r, now) {
                                Ok(rep) if rep.more => continue,
                                Ok(rep) => {
                                    tracing::debug!(?rep, "cleanup done");
                                    break;
                                }
                                Err(e) => {
                                    st.fail("cleanup", &e);
                                    break;
                                }
                            }
                        }
                    }
                    WriterMsg::Status(k, v, now) => {
                        if let Err(e) = store.set_status(k, &v, now) {
                            st.fail("status", &e);
                        }
                    }
                    WriterMsg::Setting(k, v) => {
                        if let Err(e) = store.set_setting(k, &v) {
                            st.fail("setting", &e);
                        }
                    }
                    WriterMsg::SetSettings(values, reply) => {
                        let r = values.iter().try_for_each(|(k, v)| store.set_setting(k, v));
                        let _ = reply.send(r.map_err(|e| e.to_string()));
                    }
                    WriterMsg::Clear(scope, reply) => {
                        let r = store.clear(scope);
                        if r.is_ok() {
                            tracing::info!(?scope, "data cleared by user");
                        }
                        let _ = reply.send(r.map_err(|e| e.to_string()));
                    }
                    WriterMsg::Backup(reply) => {
                        let r = backup_into(&store, &backup_dir);
                        if r.is_ok() {
                            tracing::info!("backup written");
                        }
                        let _ = reply.send(r.map_err(|e| e.to_string()));
                    }
                    WriterMsg::MarkAlertsRead(now, reply) => {
                        let _ = reply.send(store.mark_alerts_read(now).map_err(|e| e.to_string()));
                    }
                    WriterMsg::Alert(t, now) => match alerts::handle_trigger(&store, &t, now) {
                        Ok(true) => {
                            st.alerts.fetch_add(1, Ordering::Relaxed);
                        }
                        Ok(false) => {}
                        Err(e) => st.fail("alert", &e),
                    },
                    WriterMsg::AlertConfig(c) => alert_cfg = c,
                    WriterMsg::Stop => break,
                }
            }
            tracing::info!("writer stopped");
        })?;
        Ok(Self {
            tx,
            handle: Some(handle),
            stats,
        })
    }

    /// Non-blocking. Returns the batch back when the queue is full.
    pub fn try_submit(&self, b: Batch, now: Millis) -> Result<(), Batch> {
        match self.tx.try_send(WriterMsg::Batch(b, now)) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(WriterMsg::Batch(b, _)))
            | Err(TrySendError::Disconnected(WriterMsg::Batch(b, _))) => Err(b),
            Err(_) => unreachable!("only batches are sent here"),
        }
    }

    /// Blocking send for control messages (small, rare).
    pub fn send(&self, m: WriterMsg) {
        if self.tx.send(m).is_err() {
            tracing::error!("writer thread is gone");
        }
    }

    /// Sends a request and waits (bounded) for its reply.
    pub fn request<T>(
        &self,
        make: impl FnOnce(Reply<T>) -> WriterMsg,
        timeout: Duration,
    ) -> Result<T, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.send(make(tx));
        rx.recv_timeout(timeout)
            .map_err(|_| "database writer did not respond in time".to_string())?
    }

    /// Drains the queue and joins the thread.
    pub fn stop(mut self) {
        self.send(WriterMsg::Stop);
        if let Some(h) = self.handle.take()
            && h.join().is_err()
        {
            tracing::error!("writer thread panicked");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_rotation_keeps_newest() {
        let dir = std::env::temp_dir().join(format!("netra-bk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..12 {
            std::fs::write(dir.join(format!("netra-20260101-0000{i:02}.db")), b"x").unwrap();
        }
        let s = Store::open_in_memory().unwrap();
        let p = backup_into(&s, &dir).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), KEEP_BACKUPS);
        assert!(p.exists());
        let check = Store::open(&p).unwrap();
        assert!(check.check_integrity().unwrap());
        drop(check);
        let _ = std::fs::remove_dir_all(dir);
    }
}
