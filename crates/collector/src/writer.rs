//! Dedicated SQLite writer thread.
//!
//! The engine never blocks on disk: it `try_submit`s batches into a bounded
//! queue. When the queue is full the engine keeps merging into its own
//! backlog and sheds low-value records past a cap (see `Batch::shed`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use netra_storage::{Batch, Retention, Store};

use crate::Millis;

const QUEUE: usize = 8;

pub enum WriterMsg {
    Batch(Batch, Millis),
    Cleanup(Retention, Millis),
    Status(&'static str, String, Millis),
    Setting(&'static str, String),
    Stop,
}

#[derive(Default)]
pub struct WriterStats {
    pub batches: AtomicU64,
    pub records: AtomicU64,
    pub errors: AtomicU64,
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

impl Writer {
    pub fn spawn(mut store: Store) -> anyhow::Result<Self> {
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
                        loop {
                            match store.write(&b, now) {
                                Ok(()) => {
                                    st.batches.fetch_add(1, Ordering::Relaxed);
                                    st.records.fetch_add(b.len() as u64, Ordering::Relaxed);
                                    break;
                                }
                                Err(e) if attempt < 2 => {
                                    tracing::warn!(error = %e, attempt, "batch write failed, retrying");
                                    attempt += 1;
                                    std::thread::sleep(Duration::from_millis(250 * attempt));
                                }
                                Err(e) => {
                                    st.fail("batch", &e);
                                    break;
                                }
                            }
                        }
                    }
                    WriterMsg::Cleanup(r, now) => {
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
