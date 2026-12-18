-- Local alerts (never sent anywhere). kind: network_spike | new_destination |
-- usage_threshold | background_network. Wording avoids security claims.
CREATE TABLE alerts (
    id             INTEGER PRIMARY KEY,
    kind           TEXT NOT NULL,
    application_id INTEGER REFERENCES applications(id) ON DELETE CASCADE,
    title          TEXT NOT NULL,
    detail         TEXT NOT NULL,
    created_at     INTEGER NOT NULL,
    read_at        INTEGER
);
CREATE INDEX alerts_created ON alerts(created_at);
CREATE INDEX alerts_kind_app ON alerts(kind, application_id, created_at);

-- "Has this app ever contacted this address?" for new-destination alerts.
CREATE INDEX connections_app_remote ON connections(application_id, remote_address);
