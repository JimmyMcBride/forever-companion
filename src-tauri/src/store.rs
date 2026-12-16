// Desktop state only. Neither game SavedVariables nor legacy settings belong here.
use rusqlite::{params, Connection, OptionalExtension};

pub type Result<T> = std::result::Result<T, String>;
pub struct Store(Connection);

fn failure(e: rusqlite::Error) -> String {
    format!("Cannot access Companion settings. Check local storage and permissions. {e}")
}

#[derive(Default)]
pub struct Health {
    pub success: Option<i64>,
    pub error: Option<String>,
}

impl Store {
    pub fn open(path: &std::path::Path) -> Result<Self> {
        let db = Connection::open(path).map_err(failure)?;
        db.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS installation (
                id INTEGER PRIMARY KEY CHECK(id=1), path TEXT NOT NULL, enabled INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS health (
                path TEXT PRIMARY KEY, success INTEGER, error TEXT
            );
            CREATE TABLE IF NOT EXISTS provider (
                id INTEGER PRIMARY KEY CHECK(id=1), eligible INTEGER NOT NULL
            );",
        )
        .map_err(failure)?;
        Ok(Self(db))
    }

    pub fn load<T: serde::de::DeserializeOwned + Default>(&self, key: &str) -> Result<T> {
        let row: Option<String> = self
            .0
            .query_row("SELECT value FROM settings WHERE key=?1", [key], |r| {
                r.get(0)
            })
            .optional()
            .map_err(failure)?;
        match row {
            Some(raw) => serde_json::from_str(&raw)
                .map_err(|_| format!("Unsupported Companion setting: {key}")),
            None => Ok(T::default()),
        }
    }
    pub fn put<T: serde::Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let raw = serde_json::to_string(value).map_err(|e| e.to_string())?;
        self.0
            .execute(
                "INSERT OR REPLACE INTO settings VALUES(?1,?2)",
                params![key, raw],
            )
            .map_err(failure)?;
        Ok(())
    }

    pub fn selection(&self) -> Result<Option<(String, bool)>> {
        self.0
            .query_row(
                "SELECT path, enabled FROM installation WHERE id=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(failure)
    }

    pub fn confirm(&self, path: &str) -> Result<()> {
        self.0.execute("INSERT INTO installation VALUES(1,?1,1) ON CONFLICT(id) DO UPDATE SET path=excluded.path", [path]).map_err(failure)?;
        Ok(())
    }

    pub fn enable(&self, enabled: bool) -> Result<()> {
        self.0
            .execute("UPDATE installation SET enabled=?1 WHERE id=1", [enabled])
            .map_err(failure)?;
        Ok(())
    }

    pub fn health(&self, path: &str) -> Result<Health> {
        self.0
            .query_row(
                "SELECT success,error FROM health WHERE path=?1",
                [path],
                |r| {
                    Ok(Health {
                        success: r.get(0)?,
                        error: r.get(1)?,
                    })
                },
            )
            .optional()
            .map(|h| h.unwrap_or_default())
            .map_err(failure)
    }

    pub fn record(&self, path: &str, now: i64, error: Option<&str>) -> Result<()> {
        let success = if error.is_none() { Some(now) } else { None };
        self.0
            .execute(
                "INSERT INTO health VALUES(?1,?2,?3) ON CONFLICT(path) DO UPDATE SET
            success=COALESCE(excluded.success,health.success),error=excluded.error",
                params![path, success, error],
            )
            .map_err(failure)?;
        Ok(())
    }

    pub fn clear_error(&self, path: &str) -> Result<()> {
        self.0
            .execute("UPDATE health SET error=NULL WHERE path=?1", [path])
            .map_err(failure)?;
        Ok(())
    }

    pub fn eligible(&self) -> Result<i64> {
        self.0
            .query_row("SELECT eligible FROM provider WHERE id=1", [], |r| r.get(0))
            .optional()
            .map(|n| n.unwrap_or(0))
            .map_err(failure)
    }

    // One write arbitrates concurrent clicks and persists before network I/O.
    pub fn reserve(&self, now: i64) -> Result<bool> {
        self.0.execute("INSERT INTO provider VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET eligible=excluded.eligible WHERE provider.eligible<=?2",params![now+3600,now]).map(|n|n==1).map_err(failure)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restart_switch_and_retry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.sqlite");
        let a = Store::open(&path).unwrap();
        assert_eq!(a.selection().unwrap(), None);
        a.confirm("A").unwrap();
        a.record("A", 123, None).unwrap();
        a.enable(false).unwrap();
        assert!(a.reserve(123).unwrap());
        let b = Store::open(&path).unwrap();
        assert_eq!(b.selection().unwrap(), Some(("A".into(), false)));
        assert!(!b.reserve(124).unwrap());
        b.record("A", 124, Some("offline")).unwrap();
        assert_eq!(a.health("A").unwrap().success, Some(123));
        b.clear_error("A").unwrap();
        assert_eq!(a.health("A").unwrap().error, None);
        assert_eq!(a.health("A").unwrap().success, Some(123));
        b.confirm("B").unwrap();
        assert!(!a.selection().unwrap().unwrap().1);
        assert_eq!(a.health("B").unwrap().success, None);
        assert!(!a.reserve(3722).unwrap());
        assert!(a.reserve(3723).unwrap());
    }
}
