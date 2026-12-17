//! Foreground usage session tracking (pure logic, no Windows calls).
//!
//! The tracker consumes periodic samples. A session ends when the foreground
//! app changes, the user goes idle, the screen locks, or the gap between
//! samples is implausibly large (sleep/hibernate/clock jump). Idle time is
//! trimmed: a session ends at the *last input*, not when idleness is noticed.

use std::time::Duration;

/// Wall-clock milliseconds since the Unix epoch.
pub type Millis = i64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub app_key: String,
    pub pid: u32,
    pub started_at: Millis,
    pub ended_at: Millis,
}

impl Session {
    pub fn duration_ms(&self) -> i64 {
        self.ended_at - self.started_at
    }
}

#[derive(Debug, Clone)]
pub struct Sample {
    pub at: Millis,
    /// `None` = nothing usable in the foreground (no window, lock screen, shell).
    pub app: Option<(String, u32)>,
    pub idle_for: Duration,
}

pub struct SessionTracker {
    idle_threshold: Duration,
    max_gap: Duration,
    open: Option<Session>,
    last_at: Option<Millis>,
}

impl SessionTracker {
    pub fn new(idle_threshold: Duration, max_gap: Duration) -> Self {
        Self {
            idle_threshold,
            max_gap,
            open: None,
            last_at: None,
        }
    }

    pub fn open(&self) -> Option<&Session> {
        self.open.as_ref()
    }

    /// Feeds a sample; returns any session that this sample closed.
    pub fn feed(&mut self, s: Sample) -> Option<Session> {
        let prev_at = self.last_at.replace(s.at);
        let mut closed = None;

        // Sleep, hibernate, a stalled collector or a backwards clock jump: close
        // the open session at the previous sample, never bridging the gap.
        if let Some(p) = prev_at {
            let gap = s.at - p;
            if gap < 0 || gap as u128 > self.max_gap.as_millis() {
                closed = self.close_at(p);
            }
        }

        let idle = s.idle_for >= self.idle_threshold;
        match (&s.app, idle) {
            (Some((key, pid)), false) => {
                let same = self
                    .open
                    .as_ref()
                    .is_some_and(|o| &o.app_key == key && o.pid == *pid);
                if same {
                    if let Some(o) = self.open.as_mut() {
                        o.ended_at = s.at;
                    }
                } else {
                    let c = self.close_at(s.at);
                    closed = closed.or(c);
                    self.open = Some(Session {
                        app_key: key.clone(),
                        pid: *pid,
                        started_at: s.at,
                        ended_at: s.at,
                    });
                }
            }
            (_, true) => {
                let last_input = s.at - s.idle_for.as_millis() as i64;
                let end = self
                    .open
                    .as_ref()
                    .map(|o| last_input.clamp(o.started_at, s.at));
                if let Some(e) = end {
                    closed = closed.or(self.close_at(e));
                }
            }
            (None, false) => {
                closed = closed.or(self.close_at(s.at));
            }
        }
        closed.filter(|c| c.duration_ms() > 0)
    }

    /// Ends the open session (shutdown, pause, lock notification).
    pub fn flush(&mut self, at: Millis) -> Option<Session> {
        self.close_at(at).filter(|c| c.duration_ms() > 0)
    }

    fn close_at(&mut self, at: Millis) -> Option<Session> {
        self.open.take().map(|mut o| {
            o.ended_at = at.max(o.started_at);
            o
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = 1000;

    fn t() -> SessionTracker {
        SessionTracker::new(Duration::from_secs(300), Duration::from_secs(30))
    }

    fn app(at: i64, k: &str) -> Sample {
        Sample {
            at,
            app: Some((k.into(), 1)),
            idle_for: Duration::ZERO,
        }
    }

    #[test]
    fn switch_closes_previous() {
        let mut tr = t();
        assert!(tr.feed(app(0, "code")).is_none());
        assert!(tr.feed(app(5 * S, "code")).is_none());
        let c = tr.feed(app(6 * S, "chrome")).unwrap();
        assert_eq!(
            (c.app_key.as_str(), c.started_at, c.ended_at),
            ("code", 0, 6 * S)
        );
    }

    #[test]
    fn idle_trims_to_last_input() {
        let mut tr = t();
        tr.feed(app(0, "code"));
        for i in 1..=400 {
            let idle = if i > 100 {
                Duration::from_secs(i - 100)
            } else {
                Duration::ZERO
            };
            if let Some(c) = tr.feed(Sample {
                at: i as i64 * S,
                app: Some(("code".into(), 1)),
                idle_for: idle,
            }) {
                assert_eq!(c.ended_at, 100 * S);
                return;
            }
        }
        panic!("idle never closed the session");
    }

    #[test]
    fn sleep_gap_not_counted() {
        let mut tr = t();
        tr.feed(app(0, "code"));
        tr.feed(app(10 * S, "code"));
        let c = tr.feed(app(3600 * S, "code")).unwrap();
        assert_eq!(c.ended_at, 10 * S);
        assert_eq!(tr.open().unwrap().started_at, 3600 * S);
    }

    #[test]
    fn clock_backwards_closes() {
        let mut tr = t();
        tr.feed(app(100 * S, "code"));
        tr.feed(app(110 * S, "code"));
        let c = tr.feed(app(50 * S, "code")).unwrap();
        assert_eq!(c.duration_ms(), 10 * S);
    }

    #[test]
    fn lock_screen_closes() {
        let mut tr = t();
        tr.feed(app(0, "code"));
        let c = tr
            .feed(Sample {
                at: 4 * S,
                app: None,
                idle_for: Duration::ZERO,
            })
            .unwrap();
        assert_eq!(c.ended_at, 4 * S);
    }

    #[test]
    fn same_exe_new_pid_is_new_session() {
        let mut tr = t();
        tr.feed(app(0, "code"));
        let c = tr.feed(Sample {
            at: S,
            app: Some(("code".into(), 2)),
            idle_for: Duration::ZERO,
        });
        assert!(c.is_some());
    }

    #[test]
    fn zero_length_sessions_dropped() {
        let mut tr = t();
        tr.feed(app(0, "a"));
        assert!(tr.feed(app(0, "b")).is_none());
    }
}
