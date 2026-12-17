//! PID -> application identity cache with a TTL, so PID reuse after a
//! process exits is picked up within `TTL_MS`.

use std::collections::HashMap;

use netra_storage::AppIdentity;
use netra_telemetry::{etw, process};

use crate::Millis;

const TTL_MS: Millis = 60_000;

#[derive(Default)]
pub struct Identities {
    map: HashMap<u32, (AppIdentity, Millis)>,
}

impl Identities {
    pub fn get(&mut self, pid: u32, now: Millis) -> AppIdentity {
        if pid == 0 || pid == 4 {
            return AppIdentity::unresolved(); // Idle / System (kernel) traffic
        }
        if let Some((id, at)) = self.map.get(&pid)
            && now - at < TTL_MS
        {
            return id.clone();
        }
        let path = process::image_path(pid);
        let tunnel = path
            .as_deref()
            .is_some_and(|p| etw::is_tunnel_transport(process::exe_name(p)));
        let id = AppIdentity::from_image_path(path.as_deref(), tunnel);
        self.map.insert(pid, (id.clone(), now));
        id
    }

    /// Bounds memory: drop entries not refreshed for 10 TTLs.
    pub fn prune(&mut self, now: Millis) {
        self.map.retain(|_, (_, at)| now - *at < 10 * TTL_MS);
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}
