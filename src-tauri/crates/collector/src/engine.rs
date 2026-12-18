//! Collector engine: owns all mutable state, driven by a 1 s tick plus
//! system events and IPC requests arriving on one channel.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use netra_storage::{AppIdentity, Batch, DnsRecord, NetworkRecord, Protocol, SessionRecord, Store};
use netra_telemetry::sessions::{Sample, SessionTracker};
use netra_telemetry::{connections, etw, foreground, idle, interfaces, process};
use serde::Serialize;
use serde_json::{Value, json};

use crate::alerts::RateWatch;
use crate::config::{AlertConfig, KEY_PAUSED, Settings, validate_setting};
use crate::conntrack::ConnTracker;
use crate::identities::Identities;
use crate::ipc::Request;
use crate::winevents::SysEvent;
use crate::writer::{Writer, WriterMsg};
use crate::{Millis, now_ms};

const FLUSH_TICKS: u64 = 5;
const CONN_TICKS: u64 = 2;
const CLEANUP_TICKS: u64 = 600;
/// Max records held while the writer is backed up (~a few MB).
const MAX_BACKLOG: usize = 50_000;
/// A sample gap longer than this (sleep, stall, clock jump) ends a session.
const MAX_GAP: Duration = Duration::from_secs(15);

pub enum Msg {
    Sys(SysEvent),
    Ipc(Request, Sender<Value>),
    /// Flush and exit; the optional sender is acked once data is committed.
    Shutdown(Option<Sender<()>>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitorState {
    Active,
    Paused,
    Degraded,
    PermissionRequired,
    Error,
}

#[derive(Debug, Clone, Serialize)]
struct LiveApp {
    identity_key: String,
    display_name: String,
    is_tunnel: bool,
    down_bps: u64,
    up_bps: u64,
}

pub struct Engine {
    settings: Settings,
    settings_store: Store,
    writer: Writer,
    etw: Option<etw::EtwSession>,
    etw_error: Option<String>,
    tracker: SessionTracker,
    ids: Identities,
    conns: ConnTracker,
    pending: Batch,
    net_pending: HashMap<(String, Protocol), NetworkRecord>,
    backlog: Option<Batch>,
    dropped: u64,
    live: Vec<LiveApp>,
    ifaces: crate::ifaces::IfaceMeter,
    last_drain: Instant,
    locked: bool,
    suspended: bool,
    tunnels: Vec<String>,
    foreground: Option<(AppIdentity, u32)>,
    started_at: Millis,
    tick: u64,
    alert_cfg: AlertConfig,
    rate_watch: RateWatch,
}

impl Engine {
    pub fn new(store: Store, settings_store: Store) -> anyhow::Result<Self> {
        let settings = Settings::load(&settings_store)?;
        let alert_cfg = AlertConfig::load(&settings_store)?;
        let writer = Writer::spawn(store, alert_cfg, crate::data_dir().join("backups"))?;
        let mut e = Self {
            settings,
            settings_store,
            writer,
            etw: None,
            etw_error: None,
            tracker: SessionTracker::new(
                Duration::from_secs(settings.idle_threshold_secs),
                MAX_GAP,
            ),
            ids: Identities::default(),
            conns: ConnTracker::default(),
            pending: Batch::default(),
            net_pending: HashMap::new(),
            backlog: None,
            dropped: 0,
            live: Vec::new(),
            last_drain: Instant::now(),
            locked: false,
            suspended: false,
            tunnels: Vec::new(),
            foreground: None,
            started_at: now_ms(),
            tick: 0,
            ifaces: Default::default(),
            alert_cfg,
            rate_watch: RateWatch::default(),
        };
        e.apply_network_setting();
        e.refresh_tunnels();
        e.status_to_db();
        tracing::info!(state = ?e.state(), settings = ?e.settings, "collector started");
        Ok(e)
    }

    pub fn run(mut self, rx: Receiver<Msg>) {
        let mut next = Instant::now() + Duration::from_secs(1);
        loop {
            match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(Msg::Sys(e)) => self.on_sys(e),
                Ok(Msg::Ipc(Request::Shutdown, reply)) => {
                    let _ = reply.send(json!({ "ok": true, "stopping": true }));
                    self.shutdown("ipc");
                    return;
                }
                Ok(Msg::Ipc(req, reply)) => {
                    let _ = reply.send(self.on_ipc(req));
                }
                Ok(Msg::Shutdown(ack)) => {
                    self.shutdown("signal");
                    if let Some(a) = ack {
                        let _ = a.send(());
                    }
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.on_tick();
                    next += Duration::from_secs(1);
                    let now = Instant::now();
                    if next < now {
                        next = now + Duration::from_secs(1); // fell behind (e.g. resume); don't burst
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.shutdown("channel closed");
                    return;
                }
            }
        }
    }

    fn state(&self) -> MonitorState {
        let ws = &self.writer.stats;
        if ws.errors.load(Ordering::Relaxed) > 0 && ws.batches.load(Ordering::Relaxed) == 0 {
            MonitorState::Error
        } else if self.settings.paused {
            MonitorState::Paused
        } else if self.settings.network_monitoring && self.etw.is_none() {
            if self
                .etw_error
                .as_deref()
                .is_some_and(|e| e.contains("Access is denied"))
            {
                MonitorState::PermissionRequired
            } else {
                MonitorState::Degraded
            }
        } else {
            MonitorState::Active
        }
    }

    fn usage_blocked(&self) -> bool {
        !self.settings.usage_monitoring || self.settings.paused || self.locked || self.suspended
    }

    fn network_blocked(&self) -> bool {
        !self.settings.network_monitoring || self.settings.paused
    }

    // ---- ticks ------------------------------------------------------------

    fn on_tick(&mut self) {
        let now = now_ms();
        self.tick += 1;
        self.sample_usage(now);
        self.drain_network(now);
        match interfaces::list() {
            Ok(v) => {
                let record = !self.network_blocked();
                self.ifaces.sample(&v, now, record);
            }
            Err(e) => tracing::warn!(error = %e, "adapter counters unavailable"),
        }
        if self.tick.is_multiple_of(CONN_TICKS) {
            self.poll_connections(now);
        }
        if self.tick.is_multiple_of(FLUSH_TICKS) {
            self.flush(now, false);
        }
        if self.tick.is_multiple_of(60) {
            self.refresh_tunnels();
            self.ids.prune(now);
        }
        if self.tick == 30 || self.tick.is_multiple_of(CLEANUP_TICKS) {
            self.writer.send(WriterMsg::Cleanup(now));
        }
    }

    fn sample_usage(&mut self, now: Millis) {
        if self.usage_blocked() {
            return;
        }
        let idle_for = if self.settings.idle_detection {
            idle::idle_duration().unwrap_or_default()
        } else {
            Duration::ZERO
        };
        let fg = foreground::current().and_then(|f| {
            let path = f.exe_path?;
            (!foreground::is_non_app(process::exe_name(&path))).then_some(f.pid)
        });
        let app = fg.map(|pid| (self.ids.get(pid, now), pid));
        self.foreground = app.clone();
        let sample = Sample {
            at: now,
            app: app.map(|(a, pid)| (a.identity_key, pid)),
            idle_for,
        };
        if let Some(s) = self.tracker.feed(sample) {
            self.push_session(s, now);
        }
    }

    fn push_session(&mut self, s: netra_telemetry::sessions::Session, now: Millis) {
        let app = self.ids.get(s.pid, now);
        // The tracker keys on identity; re-resolve only if the PID changed owner.
        let app = if app.identity_key == s.app_key {
            app
        } else if s.app_key == AppIdentity::UNRESOLVED {
            AppIdentity::unresolved()
        } else {
            AppIdentity::from_image_path(Some(&s.app_key), false)
        };
        self.pending.sessions.push(SessionRecord {
            app,
            pid: s.pid,
            started_at: s.started_at,
            ended_at: s.ended_at,
        });
    }

    fn close_session(&mut self, now: Millis) {
        if let Some(s) = self.tracker.flush(now) {
            self.push_session(s, now);
        }
        self.foreground = None;
    }

    fn drain_network(&mut self, now: Millis) {
        let elapsed = self.last_drain.elapsed().as_secs_f64().max(0.001);
        self.last_drain = Instant::now();
        let Some(session) = &self.etw else { return };
        let (bytes, dns) = match session.state.lock() {
            Ok(mut st) => (std::mem::take(&mut st.bytes), std::mem::take(&mut st.dns)),
            Err(_) => {
                tracing::error!("ETW state lock poisoned");
                return;
            }
        };
        if self.network_blocked() {
            self.live.clear();
            return; // paused: counters are drained and discarded, never stored
        }
        let mut live: HashMap<String, LiveApp> = HashMap::new();
        for (pid, b) in bytes {
            let app = self.ids.get(pid, now);
            let l = live
                .entry(app.identity_key.clone())
                .or_insert_with(|| LiveApp {
                    identity_key: app.identity_key.clone(),
                    display_name: app.display_name.clone(),
                    is_tunnel: app.is_tunnel,
                    down_bps: 0,
                    up_bps: 0,
                });
            l.down_bps += b.recv();
            l.up_bps += b.sent();
            for (proto, sent, recv) in [
                (Protocol::Tcp, b.tcp_sent, b.tcp_recv),
                (Protocol::Udp, b.udp_sent, b.udp_recv),
            ] {
                if sent + recv == 0 {
                    continue;
                }
                let r = self
                    .net_pending
                    .entry((app.identity_key.clone(), proto))
                    .or_insert_with(|| NetworkRecord {
                        app: app.clone(),
                        at: now,
                        protocol: proto,
                        bytes_sent: 0,
                        bytes_recv: 0,
                    });
                // Close the minute: a record never spans two minute buckets.
                if r.at / 60_000 != now / 60_000 {
                    let done = std::mem::replace(
                        r,
                        NetworkRecord {
                            app: app.clone(),
                            at: now,
                            protocol: proto,
                            bytes_sent: 0,
                            bytes_recv: 0,
                        },
                    );
                    self.pending.network.push(done);
                }
                r.bytes_sent += sent;
                r.bytes_recv += recv;
            }
        }
        let mut v: Vec<LiveApp> = live
            .into_values()
            .map(|mut l| {
                l.down_bps = (l.down_bps as f64 / elapsed) as u64;
                l.up_bps = (l.up_bps as f64 / elapsed) as u64;
                l
            })
            .collect();
        v.sort_by_key(|l| std::cmp::Reverse(l.down_bps + l.up_bps));
        self.live = v;
        self.check_rate_alerts(now);

        if self.settings.dns_evidence {
            for d in dns {
                let app = (d.pid != 0).then(|| self.ids.get(d.pid, now));
                for a in d.addresses {
                    self.pending.dns.push(DnsRecord {
                        app: app.clone(),
                        hostname: d.name.clone(),
                        address: a.to_string(),
                        observed_at: now,
                    });
                }
            }
        }
    }

    fn poll_connections(&mut self, now: Millis) {
        if self.network_blocked() {
            return;
        }
        match connections::snapshot() {
            Ok(snap) => {
                let ids = &mut self.ids;
                let recs = self.conns.update(&snap, now, |pid| ids.get(pid, now));
                self.pending.connections.extend(recs);
            }
            Err(e) => tracing::warn!(error = %e, "connection snapshot failed"),
        }
    }

    fn flush(&mut self, now: Millis, blocking: bool) {
        self.pending.interfaces.extend(self.ifaces.drain());
        // Checkpoint the session in progress (updated in place until it closes).
        if let Some(open) = self
            .tracker
            .open()
            .filter(|o| o.ended_at > o.started_at)
            .cloned()
        {
            self.push_session(open, now);
        }
        self.pending
            .network
            .extend(self.net_pending.drain().map(|(_, r)| r));
        let mut b = std::mem::take(&mut self.pending);
        if let Some(mut bl) = self.backlog.take() {
            bl.append(b);
            b = bl;
        }
        if b.is_empty() {
            return;
        }
        if blocking {
            self.writer.send(WriterMsg::Batch(b, now));
            return;
        }
        if let Err(mut b) = self.writer.try_submit(b, now) {
            let d = b.shed(MAX_BACKLOG);
            if d > 0 {
                self.dropped += d as u64;
                tracing::warn!(dropped = d, "writer backed up; shed DNS/connection records");
            }
            self.backlog = Some(b);
        }
    }

    fn refresh_tunnels(&mut self) {
        match interfaces::totals() {
            Ok(t) => {
                if t.tunnels != self.tunnels {
                    tracing::info!(count = t.tunnels.len(), "tunnel/VPN interfaces changed");
                    self.tunnels = t.tunnels;
                }
            }
            Err(e) => tracing::warn!(error = %e, "interface query failed"),
        }
    }

    fn apply_network_setting(&mut self) {
        let want = self.settings.network_monitoring;
        if want && self.etw.is_none() {
            match etw::start() {
                Ok(s) => {
                    tracing::info!("ETW session active");
                    self.etw = Some(s);
                    self.etw_error = None;
                }
                Err(e) => {
                    tracing::warn!(error = %e, "ETW unavailable; per-app bytes and DNS evidence disabled");
                    self.etw_error = Some(e.to_string());
                }
            }
        } else if !want && self.etw.take().is_some() {
            tracing::info!("ETW session stopped (network monitoring disabled)");
        }
    }

    fn status_to_db(&self) {
        let st = serde_json::to_string(&self.state()).unwrap_or_default();
        self.writer.send(WriterMsg::Status(
            "collector_state",
            st.trim_matches('"').to_string(),
            now_ms(),
        ));
    }

    // ---- events -----------------------------------------------------------

    fn on_sys(&mut self, e: SysEvent) {
        let now = now_ms();
        match e {
            SysEvent::Foreground => self.sample_usage(now),
            SysEvent::Locked | SysEvent::Suspend => {
                tracing::info!(event = ?e, "usage suspended");
                self.close_session(now);
                if e == SysEvent::Locked {
                    self.locked = true
                } else {
                    self.suspended = true
                }
                self.flush(now, false);
            }
            SysEvent::Unlocked => {
                tracing::info!("session unlocked");
                self.locked = false;
                self.sample_usage(now);
            }
            SysEvent::Resume => {
                tracing::info!("resumed from sleep");
                self.suspended = false;
                self.last_drain = Instant::now();
                self.refresh_tunnels();
            }
            SysEvent::EndSession => {} // translated to Msg::Shutdown by main
        }
    }

    fn on_ipc(&mut self, req: Request) -> Value {
        let now = now_ms();
        match req {
            Request::Status => self.status_json(),
            Request::Live => json!({
                "ok": true,
                "at": now,
                "foreground": self.foreground.as_ref().map(|(a, pid)| json!({
                    "identity_key": a.identity_key, "display_name": a.display_name, "pid": pid,
                    "session_started_at": self.tracker.open().map(|s| s.started_at),
                })),
                "apps": self.live,
                "interfaces": self.ifaces.live,
            }),
            Request::Pause | Request::Resume => {
                let pause = req == Request::Pause;
                if pause && !self.settings.paused {
                    self.close_session(now);
                    self.flush(now, false);
                }
                self.settings.paused = pause;
                self.writer
                    .send(WriterMsg::Setting(KEY_PAUSED, pause.to_string()));
                tracing::info!(paused = pause, "monitoring toggled via IPC");
                self.status_to_db();
                self.status_json()
            }
            Request::ReloadSettings => match Settings::load(&self.settings_store) {
                Ok(s) => {
                    if s.idle_threshold_secs != self.settings.idle_threshold_secs
                        || !s.usage_monitoring
                    {
                        self.close_session(now);
                        self.tracker = SessionTracker::new(
                            Duration::from_secs(s.idle_threshold_secs),
                            MAX_GAP,
                        );
                    }
                    self.settings = s;
                    self.apply_network_setting();
                    self.status_to_db();
                    self.status_json()
                }
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            },
            Request::Shutdown => json!({ "ok": true }),
            Request::SetSettings { values } => {
                let mut clean = Vec::with_capacity(values.len());
                for (k, v) in values {
                    match validate_setting(&k, &v) {
                        Ok(v) => clean.push((k, v)),
                        Err(e) => return json!({ "ok": false, "error": e }),
                    }
                }
                let n = clean.len();
                match self.writer.request(
                    |r| WriterMsg::SetSettings(clean, r),
                    Duration::from_secs(10),
                ) {
                    Ok(()) => {
                        tracing::info!(count = n, "settings updated via IPC");
                        self.reload_alert_config();
                        self.on_ipc(Request::ReloadSettings)
                    }
                    Err(e) => json!({ "ok": false, "error": e }),
                }
            }
            Request::ClearData { scope } => {
                // Flush pending records first so they are cleared too.
                self.flush(now, true);
                match self
                    .writer
                    .request(|r| WriterMsg::Clear(scope, r), Duration::from_secs(120))
                {
                    Ok(rows) => json!({ "ok": true, "rows_deleted": rows }),
                    Err(e) => json!({ "ok": false, "error": e }),
                }
            }
            Request::Backup => {
                self.flush(now, true);
                match self
                    .writer
                    .request(WriterMsg::Backup, Duration::from_secs(300))
                {
                    Ok(p) => json!({ "ok": true, "path": p }),
                    Err(e) => json!({ "ok": false, "error": e }),
                }
            }
            Request::MarkAlertsRead => {
                match self.writer.request(
                    |r| WriterMsg::MarkAlertsRead(now, r),
                    Duration::from_secs(10),
                ) {
                    Ok(n) => json!({ "ok": true, "marked": n }),
                    Err(e) => json!({ "ok": false, "error": e }),
                }
            }
        }
    }

    fn reload_alert_config(&mut self) {
        match AlertConfig::load(&self.settings_store) {
            Ok(c) => {
                self.alert_cfg = c;
                self.writer.send(WriterMsg::AlertConfig(c));
            }
            Err(e) => tracing::warn!(error = %e, "could not reload alert settings"),
        }
    }

    fn check_rate_alerts(&mut self, now: Millis) {
        let rates: Vec<(String, String, u64)> = self
            .live
            .iter()
            .filter(|l| !l.is_tunnel && l.identity_key != netra_storage::AppIdentity::UNRESOLVED)
            .map(|l| {
                (
                    l.identity_key.clone(),
                    l.display_name.clone(),
                    l.down_bps + l.up_bps,
                )
            })
            .collect();
        let fg = self
            .foreground
            .as_ref()
            .map(|(a, _)| a.identity_key.as_str());
        for t in self.rate_watch.feed(&self.alert_cfg, &rates, fg) {
            self.writer.send(WriterMsg::Alert(t, now));
        }
    }

    fn status_json(&self) -> Value {
        let ws = &self.writer.stats;
        let net_cap = if !self.settings.network_monitoring {
            "disabled"
        } else if self.etw.is_some() {
            "active"
        } else if matches!(self.state(), MonitorState::PermissionRequired) {
            "permission_required"
        } else {
            "unavailable"
        };
        json!({
            "ok": true,
            "state": self.state(),
            "version": env!("CARGO_PKG_VERSION"),
            "pid": std::process::id(),
            "started_at": self.started_at,
            "locked": self.locked,
            "suspended": self.suspended,
            "capabilities": {
                "usage": self.settings.usage_monitoring,
                "connections": self.settings.network_monitoring,
                "network_bytes": net_cap,
                "dns_evidence": if self.settings.dns_evidence && self.etw.is_some() { "active" } else if self.settings.dns_evidence { net_cap } else { "disabled" },
            },
            "etw_error": self.etw_error,
            "accuracy": { "tunnel_interfaces": self.tunnels },
            "writer": {
                "batches": ws.batches.load(Ordering::Relaxed),
                "records": ws.records.load(Ordering::Relaxed),
                "errors": ws.errors.load(Ordering::Relaxed),
                "alerts_raised": ws.alerts.load(Ordering::Relaxed),
                "last_error": ws.last_error.lock().ok().and_then(|l| l.clone()),
            },
            "records_dropped": self.dropped,
            "active_connections": self.conns.active(),
            "cached_identities": self.ids.len(),
            "settings": self.settings,
        })
    }

    fn shutdown(mut self, reason: &str) {
        let now = now_ms();
        self.close_session(now);
        self.flush(now, true);
        self.writer
            .send(WriterMsg::Status("collector_state", "stopped".into(), now));
        self.etw.take();
        self.writer.stop();
        tracing::info!(reason, "collector stopped cleanly");
    }
}
