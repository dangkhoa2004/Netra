//! Restore a backup over the live database, with rollback.
//!
//! 1. validate the backup (opens read-only, integrity_check, schema not newer)
//! 2. stage a copy next to the database (same volume → atomic rename)
//! 3. stop the collector (sole writer) and drop the UI's read connection
//! 4. move the current database (+ -wal/-shm) aside as a rollback copy
//! 5. rename the staged copy into place and verify it
//! 6. restart the collector (it migrates older schemas forward)
//!
//! Any failure after step 4 puts the rollback copy back.

use std::path::{Path, PathBuf};

use netra_storage::Store;

fn sidecars(db: &Path) -> [PathBuf; 2] {
    let s = db.as_os_str().to_string_lossy();
    [
        PathBuf::from(format!("{s}-wal")),
        PathBuf::from(format!("{s}-shm")),
    ]
}

pub fn validate(src: &Path) -> anyhow::Result<i64> {
    let s = Store::open_read_only(src)?;
    anyhow::ensure!(s.check_integrity()?, "backup failed SQLite integrity check");
    let v = s.schema_version()?;
    anyhow::ensure!(v >= 1, "file is not a Netra database");
    Ok(v)
}

pub struct Restored {
    pub schema_version: i64,
    pub rollback: PathBuf,
}

pub fn restore(
    src: &Path,
    db: &Path,
    stamp: &str,
    stop_writers: &mut dyn FnMut() -> anyhow::Result<()>,
    start_writers: &mut dyn FnMut() -> anyhow::Result<()>,
) -> anyhow::Result<Restored> {
    let schema_version = validate(src)?;
    let staged = db.with_extension(format!("db.restore-{stamp}"));
    std::fs::copy(src, &staged)?;
    if let Err(e) = validate(&staged) {
        let _ = std::fs::remove_file(&staged);
        return Err(e);
    }

    stop_writers()?;
    let rollback = db.with_extension(format!("db.pre-restore-{stamp}"));
    let had_db = db.exists();
    let moved = (|| -> anyhow::Result<()> {
        if had_db {
            std::fs::rename(db, &rollback)?;
        }
        for (side, rb) in sidecars(db).iter().zip(sidecars(&rollback).iter()) {
            if side.exists() {
                std::fs::rename(side, rb)?;
            }
        }
        std::fs::rename(&staged, db)?;
        validate(db)?;
        Ok(())
    })();

    if let Err(e) = moved {
        // Roll back: remove whatever is at `db`, put the old files back.
        let _ = std::fs::remove_file(db);
        if had_db {
            let _ = std::fs::rename(&rollback, db);
        }
        for (side, rb) in sidecars(db).iter().zip(sidecars(&rollback).iter()) {
            if rb.exists() {
                let _ = std::fs::rename(rb, side);
            }
        }
        let _ = std::fs::remove_file(&staged);
        let _ = start_writers();
        return Err(e.context("restore failed; the previous database was put back"));
    }
    start_writers()?;
    Ok(Restored {
        schema_version,
        rollback,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use netra_storage::{AppIdentity, Batch, SessionRecord};

    fn db_with_minutes(path: &Path, minutes: i64) {
        let mut s = Store::open(path).unwrap();
        let app = AppIdentity::from_image_path(Some(r"C:\a.exe"), false);
        s.write(
            &Batch {
                sessions: vec![SessionRecord {
                    app,
                    pid: 1,
                    started_at: 0,
                    ended_at: minutes * 60_000,
                }],
                ..Default::default()
            },
            0,
        )
        .unwrap();
    }

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("netra-restore-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn restore_replaces_and_keeps_rollback() {
        let d = dir("ok");
        let (live, backup) = (d.join("netra.db"), d.join("backup.db"));
        db_with_minutes(&live, 5);
        db_with_minutes(&backup, 42);
        let (mut stops, mut starts) = (0, 0);
        let r = restore(
            &backup,
            &live,
            "t1",
            &mut || {
                stops += 1;
                Ok(())
            },
            &mut || {
                starts += 1;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!((stops, starts), (1, 1));
        assert_eq!(
            Store::open_read_only(&live)
                .unwrap()
                .total_active_ms(0, i64::MAX)
                .unwrap(),
            42 * 60_000
        );
        assert_eq!(
            Store::open_read_only(&r.rollback)
                .unwrap()
                .total_active_ms(0, i64::MAX)
                .unwrap(),
            5 * 60_000
        );
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn invalid_backup_is_rejected_before_touching_anything() {
        let d = dir("bad");
        let (live, bad) = (d.join("netra.db"), d.join("bad.db"));
        db_with_minutes(&live, 5);
        std::fs::write(&bad, b"not a database").unwrap();
        let mut stopped = false;
        assert!(
            restore(
                &bad,
                &live,
                "t2",
                &mut || {
                    stopped = true;
                    Ok(())
                },
                &mut || Ok(())
            )
            .is_err()
        );
        assert!(
            !stopped,
            "collector must not be stopped for an invalid file"
        );
        assert_eq!(
            Store::open_read_only(&live)
                .unwrap()
                .total_active_ms(0, i64::MAX)
                .unwrap(),
            5 * 60_000
        );
        let _ = std::fs::remove_dir_all(d);
    }
}
