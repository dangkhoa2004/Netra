-- Open sessions are checkpointed every flush and updated in place until they
-- close, so "today" includes the session in progress and a crash loses at
-- most one flush interval. (application, pid, start) identifies a session.
CREATE UNIQUE INDEX usage_sessions_identity ON usage_sessions(application_id, pid, started_at);
