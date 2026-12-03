use rusqlite::{Connection, params};
use std::{path::Path, os::unix::ffi::OsStrExt, time::{SystemTime, UNIX_EPOCH}};

pub struct History(Connection);

impl History {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode=WAL;
            PRAGMA synchronous=FULL;
            CREATE TABLE IF NOT EXISTS operations (
                id INTEGER PRIMARY KEY,
                timestamp INTEGER NOT NULL,
                source BLOB NOT NULL,
                destination BLOB,
                domain TEXT,
                bytes INTEGER NOT NULL,
                status TEXT NOT NULL CHECK(status IN ('pending','moved','skipped','error')),
                detail TEXT
            );
            CREATE INDEX IF NOT EXISTS operations_time ON operations(timestamp);")?;
        Ok(Self(db))
    }

    pub fn begin(&self, source: &Path, destination: Option<&Path>, domain: Option<&str>, bytes: u64) -> rusqlite::Result<i64> {
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
        self.0.execute("INSERT INTO operations(timestamp,source,destination,domain,bytes,status) VALUES (?1,?2,?3,?4,?5,'pending')",
            params![timestamp, source.as_os_str().as_bytes(), destination.map(|p| p.as_os_str().as_bytes()), domain, bytes.min(i64::MAX as u64) as i64])?;
        Ok(self.0.last_insert_rowid())
    }

    pub fn finish(&self, id: i64, status: &str, destination: Option<&Path>, detail: Option<&str>) -> rusqlite::Result<()> {
        self.0.execute("UPDATE operations SET status=?1,destination=COALESCE(?2,destination),detail=?3 WHERE id=?4 AND status='pending'",
            params![status, destination.map(|p| p.as_os_str().as_bytes()), detail, id])?;
        Ok(())
    }

    pub fn totals(&self, since: i64) -> rusqlite::Result<(i64,i64)> {
        self.0.query_row("SELECT COUNT(*),COALESCE(SUM(bytes),0) FROM operations WHERE status='moved' AND timestamp>=?1", [since], |r| Ok((r.get(0)?,r.get(1)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn totals_exclude_pending_skipped_and_errors() {
        let db = History::open(Path::new(":memory:")).unwrap();
        for status in ["moved","skipped","error","pending"] {
            let id = db.begin(Path::new("/src/a"), Some(Path::new("/dst")), Some("example.org"), 42).unwrap();
            if status != "pending" { db.finish(id,status,Some(Path::new("/dst/a")),None).unwrap(); }
        }
        assert_eq!(db.totals(0).unwrap(), (1,42));
        assert_eq!(db.totals(i64::MAX).unwrap(), (0,0));
    }
}
