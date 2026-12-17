-- Per-adapter byte counters (GetIfTable2; no elevation needed), per minute.
-- kind 'physical' = real adapters (all traffic, VPN included encrypted);
-- kind 'vpn' = tunnel adapters (traffic routed through the VPN). The two
-- overlap and must never be summed.
CREATE TABLE interface_minute (
    iface_key    TEXT NOT NULL,     -- NET_LUID as text
    bucket_start INTEGER NOT NULL,  -- UTC ms, minute aligned
    name         TEXT NOT NULL,     -- friendly alias at the time
    kind         TEXT NOT NULL CHECK (kind IN ('physical', 'vpn')),
    bytes_sent   INTEGER NOT NULL DEFAULT 0,
    bytes_recv   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (iface_key, bucket_start)
) WITHOUT ROWID;
CREATE INDEX interface_minute_bucket ON interface_minute(bucket_start);
