//! Rollup + retention. Work is done in small chunks so the collector can call
//! `cleanup_step` periodically without long write locks.

use crate::{Millis, Store};

const DAY: Millis = 86_400_000;
const HOUR: Millis = 3_600_000;
const CHUNK: i64 = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    pub minute_network_days: i64,
    pub hour_network_days: i64,
    pub connection_days: i64,
    pub dns_days: i64,
    /// `None` = keep usage sessions forever (they are small: ~1 row/switch).
    pub session_days: Option<i64>,
}

impl Default for Retention {
    fn default() -> Self {
        Self {
            minute_network_days: 30,
            hour_network_days: 365,
            connection_days: 30,
            dns_days: 30,
            session_days: None,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CleanupReport {
    pub minutes_rolled_up: usize,
    pub rows_deleted: usize,
    /// True when more work remains; call again later.
    pub more: bool,
}

impl Store {
    /// One bounded unit of cleanup work.
    pub fn cleanup_step(&mut self, r: &Retention, now: Millis) -> anyhow::Result<CleanupReport> {
        let mut rep = CleanupReport::default();
        let tx = self.conn.transaction()?;

        // Fold whole hours of old minute data into network_hour, then delete them.
        let minute_cut = now - r.minute_network_days * DAY;
        let minute_cut = minute_cut - minute_cut.rem_euclid(HOUR);
        let oldest: Option<Millis> = tx.query_row(
            "SELECT MIN(bucket_start) FROM network_minute WHERE bucket_start < ?1",
            [minute_cut],
            |x| x.get(0),
        )?;
        if let Some(oldest) = oldest {
            // Process up to 24 hours per step.
            let upto = (oldest - oldest.rem_euclid(HOUR) + 24 * HOUR).min(minute_cut);
            tx.execute(
                "INSERT INTO network_hour(application_id, bucket_start, protocol, bytes_sent, bytes_recv)
                 SELECT application_id, bucket_start - (bucket_start % 3600000), protocol, SUM(bytes_sent), SUM(bytes_recv)
                 FROM network_minute WHERE bucket_start < ?1
                 GROUP BY 1, 2, 3
                 ON CONFLICT DO UPDATE SET bytes_sent = bytes_sent + excluded.bytes_sent,
                                           bytes_recv = bytes_recv + excluded.bytes_recv",
                [upto],
            )?;
            rep.minutes_rolled_up =
                tx.execute("DELETE FROM network_minute WHERE bucket_start < ?1", [upto])?;
            rep.more |= upto < minute_cut;
        }

        let mut del = |sql: &str, cut: Millis| -> anyhow::Result<()> {
            let n = tx.execute(sql, (cut, CHUNK))?;
            rep.rows_deleted += n;
            rep.more |= n as i64 == CHUNK;
            Ok(())
        };
        del("DELETE FROM network_hour WHERE (application_id, bucket_start, protocol) IN
             (SELECT application_id, bucket_start, protocol FROM network_hour WHERE bucket_start < ?1 LIMIT ?2)",
            now - r.hour_network_days * DAY)?;
        // Adapter totals are small (one row per adapter per minute) and are
        // kept as long as hourly app traffic.
        del("DELETE FROM interface_minute WHERE (iface_key, bucket_start) IN
             (SELECT iface_key, bucket_start FROM interface_minute WHERE bucket_start < ?1 LIMIT ?2)",
            now - r.hour_network_days * DAY)?;
        del(
            "DELETE FROM connections WHERE id IN (SELECT id FROM connections WHERE last_seen_at < ?1 LIMIT ?2)",
            now - r.connection_days * DAY,
        )?;
        del(
            "DELETE FROM dns_observations WHERE id IN (SELECT id FROM dns_observations WHERE observed_at < ?1 LIMIT ?2)",
            now - r.dns_days * DAY,
        )?;
        if let Some(d) = r.session_days {
            del(
                "DELETE FROM usage_sessions WHERE id IN (SELECT id FROM usage_sessions WHERE ended_at < ?1 LIMIT ?2)",
                now - d * DAY,
            )?;
        }
        tx.commit()?;
        Ok(rep)
    }
}
