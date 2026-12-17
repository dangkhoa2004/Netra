//! Forward-only migrations, each applied in its own transaction.

use rusqlite::Connection;

const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../../../migrations/0001_init.sql")),
    (
        2,
        include_str!("../../../migrations/0002_session_checkpoints.sql"),
    ),
    (3, include_str!("../../../migrations/0003_alerts.sql")),
    (4, include_str!("../../../migrations/0004_interfaces.sql")),
];

pub const LATEST: i64 = 4;

pub fn run(conn: &mut Connection) -> anyhow::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version    INTEGER PRIMARY KEY,
            applied_at INTEGER NOT NULL DEFAULT (unixepoch() * 1000)
        )",
    )?;
    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?;
    let latest = LATEST;
    debug_assert_eq!(MIGRATIONS.last().map(|m| m.0), Some(LATEST));
    if current > latest {
        anyhow::bail!(
            "database schema v{current} is newer than this Netra build (v{latest}); refusing to open"
        );
    }
    for (version, sql) in MIGRATIONS.iter().filter(|m| m.0 > current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)
            .map_err(|e| anyhow::anyhow!("migration {version} failed: {e}"))?;
        tx.execute(
            "INSERT INTO schema_migrations(version) VALUES (?1)",
            [version],
        )?;
        tx.commit()?;
    }
    Ok(())
}
