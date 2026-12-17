-- Netra schema v1. All timestamps are UTC milliseconds since the Unix epoch.
-- Local-day bucketing happens at query time with the caller's UTC offset, so
-- timezone changes never rewrite stored data.

CREATE TABLE applications (
    id            INTEGER PRIMARY KEY,
    identity_key  TEXT NOT NULL UNIQUE,          -- lower-cased image path, or 'unresolved'
    exe_name      TEXT NOT NULL,
    exe_path      TEXT,                          -- NULL when the process could not be opened
    display_name  TEXT NOT NULL,
    publisher     TEXT,
    is_tunnel     INTEGER NOT NULL DEFAULT 0,    -- VPN client: bytes are re-encapsulated app traffic
    first_seen_at INTEGER NOT NULL,
    last_seen_at  INTEGER NOT NULL
);

CREATE TABLE usage_sessions (
    id             INTEGER PRIMARY KEY,
    application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    pid            INTEGER NOT NULL,
    started_at     INTEGER NOT NULL,
    ended_at       INTEGER NOT NULL,
    CHECK (ended_at >= started_at)
);
CREATE INDEX usage_sessions_app_start ON usage_sessions(application_id, started_at);
CREATE INDEX usage_sessions_start     ON usage_sessions(started_at);
CREATE INDEX usage_sessions_end       ON usage_sessions(ended_at);

-- Per-minute payload bytes per application and protocol (0 = TCP, 1 = UDP).
-- Source: ETW Kernel-Network. Exact payload sizes, excluding IP/TCP headers.
CREATE TABLE network_minute (
    application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    bucket_start   INTEGER NOT NULL,
    protocol       INTEGER NOT NULL CHECK (protocol IN (0, 1)),
    bytes_sent     INTEGER NOT NULL DEFAULT 0,
    bytes_recv     INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (application_id, bucket_start, protocol)
) WITHOUT ROWID;
CREATE INDEX network_minute_bucket ON network_minute(bucket_start);

-- Hourly rollup of network_minute; minute rows older than retention are
-- folded in here before deletion.
CREATE TABLE network_hour (
    application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    bucket_start   INTEGER NOT NULL,
    protocol       INTEGER NOT NULL CHECK (protocol IN (0, 1)),
    bytes_sent     INTEGER NOT NULL DEFAULT 0,
    bytes_recv     INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (application_id, bucket_start, protocol)
) WITHOUT ROWID;
CREATE INDEX network_hour_bucket ON network_hour(bucket_start);

-- Observed TCP connections (snapshot polling; short-lived ones may be missed).
-- No per-connection byte counts: they are not measurable without TCP ESTATS.
CREATE TABLE connections (
    id             INTEGER PRIMARY KEY,
    application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    pid            INTEGER NOT NULL,
    protocol       INTEGER NOT NULL,
    local_address  TEXT NOT NULL,
    local_port     INTEGER NOT NULL,
    remote_address TEXT NOT NULL,
    remote_port    INTEGER NOT NULL,
    first_seen_at  INTEGER NOT NULL,
    last_seen_at   INTEGER NOT NULL,
    state          INTEGER NOT NULL,
    UNIQUE (pid, protocol, local_address, local_port, remote_address, remote_port)
);
CREATE INDEX connections_app_first ON connections(application_id, first_seen_at);
CREATE INDEX connections_remote    ON connections(remote_address);
CREATE INDEX connections_last      ON connections(last_seen_at);

-- Hostname evidence. source: 'dns_etw' (observed query by this process) or
-- 'reverse_dns' (PTR lookup; weak evidence, never proof of a request).
CREATE TABLE dns_observations (
    id             INTEGER PRIMARY KEY,
    application_id INTEGER REFERENCES applications(id) ON DELETE CASCADE,
    hostname       TEXT NOT NULL,
    address        TEXT NOT NULL,
    source         TEXT NOT NULL CHECK (source IN ('dns_etw', 'reverse_dns')),
    observed_at    INTEGER NOT NULL
);
CREATE INDEX dns_observations_addr ON dns_observations(address, observed_at);
CREATE INDEX dns_observations_host ON dns_observations(hostname);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE collector_status (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at INTEGER NOT NULL
) WITHOUT ROWID;
