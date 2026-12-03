use rusqlite::{Connection, params};
use std::{path::Path, os::unix::ffi::OsStrExt, time::{SystemTime, UNIX_EPOCH}};

pub struct History(Connection);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub files: i64,
    pub bytes: i64,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    pub today: Totals,
    pub last_7_days: Totals,
    pub last_30_days: Totals,
    pub all_time: Totals,
}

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

    /// One consistent SQLite snapshot. Day boundaries use the host's local
    /// timezone, including DST. Seven/thirty days include today.
    pub fn statistics(&self, now: i64) -> rusqlite::Result<Statistics> {
        self.0.query_row(
            "WITH bounds AS (
                SELECT unixepoch(?1,'unixepoch','localtime','start of day','utc') AS today,
                unixepoch(?1,'unixepoch','localtime','start of day','-6 days','utc') AS week,
                unixepoch(?1,'unixepoch','localtime','start of day','-29 days','utc') AS month
            )
            SELECT COUNT(CASE WHEN timestamp>=today THEN 1 END),
                   COALESCE(SUM(CASE WHEN timestamp>=today THEN bytes ELSE 0 END),0),
                   COUNT(CASE WHEN timestamp>=week THEN 1 END),
                   COALESCE(SUM(CASE WHEN timestamp>=week THEN bytes ELSE 0 END),0),
                   COUNT(CASE WHEN timestamp>=month THEN 1 END),
                   COALESCE(SUM(CASE WHEN timestamp>=month THEN bytes ELSE 0 END),0),
                   COUNT(*), COALESCE(SUM(bytes),0)
            FROM operations CROSS JOIN bounds WHERE status='moved' AND timestamp<=?1",
            [now], |r| Ok(Statistics {
                today: Totals { files: r.get(0)?, bytes: r.get(1)? },
                last_7_days: Totals { files: r.get(2)?, bytes: r.get(3)? },
                last_30_days: Totals { files: r.get(4)?, bytes: r.get(5)? },
                all_time: Totals { files: r.get(6)?, bytes: r.get(7)? },
            }))
    }

    pub fn totals(&self, since: i64) -> rusqlite::Result<(i64,i64)> {
        self.0.query_row("SELECT COUNT(*),COALESCE(SUM(bytes),0) FROM operations WHERE status='moved' AND timestamp>=?1", [since], |r| Ok((r.get(0)?,r.get(1)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_statistics_boundaries() {
        let db = History::open(Path::new(":memory:")).unwrap();
        let now = 1_800_000_000i64;
        let day = |offset: i64| -> i64 {
            db.0.query_row("SELECT unixepoch(?1,'unixepoch','localtime','start of day',?2,'utc')",
                params![now, format!("{offset} days")], |r| r.get(0)).unwrap()
        };
        for (timestamp, bytes, status) in [
            (day(0), 10, "moved"), (day(0)-1, 20, "moved"),
            (day(-6), 30, "moved"), (day(-6)-1, 40, "moved"),
            (day(-29), 50, "moved"), (day(-29)-1, 60, "moved"),
            (now+1, 999, "moved"), (now, 999, "error"),
        ] {
            let id = db.begin(Path::new("/src/a"), None, None, bytes).unwrap();
            db.finish(id,status,None,None).unwrap();
            db.0.execute("UPDATE operations SET timestamp=?1 WHERE id=?2", params![timestamp,id]).unwrap();
        }
        let s = db.statistics(now).unwrap();
        assert_eq!(s.today, Totals { files: 1, bytes: 10 });
        assert_eq!(s.last_7_days, Totals { files: 3, bytes: 60 });
        assert_eq!(s.last_30_days, Totals { files: 5, bytes: 150 });
        assert_eq!(s.all_time, Totals { files: 6, bytes: 210 });
        assert_eq!(History::open(Path::new(":memory:")).unwrap().statistics(now).unwrap(), Statistics::default());
    }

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
