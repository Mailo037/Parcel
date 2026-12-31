use std::path::Path;
use std::sync::{Arc, Mutex};

use parcel_model::{ApiError, ApiResult};
use rusqlite::Connection;

/// The local database. One connection behind a lock is enough: every query is short,
/// and SQLite allows only one writer anyway.
#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    pub fn open(path: &Path) -> ApiResult<Self> {
        // Mail lies in there without encryption. The files beside it get the same rights from SQLite.
        let mut file = std::fs::OpenOptions::new();
        file.append(true).create(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut file, 0o600);
        file.open(path).map_err(ApiError::storage)?;
        Self::prepare(Connection::open(path).map_err(ApiError::storage)?)
    }

    pub fn in_memory() -> ApiResult<Self> {
        Self::prepare(Connection::open_in_memory().map_err(ApiError::storage)?)
    }

    fn prepare(conn: Connection) -> ApiResult<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             PRAGMA secure_delete = ON;
             CREATE TABLE IF NOT EXISTS feature_versions (feature TEXT PRIMARY KEY, version INTEGER NOT NULL) STRICT;",
        )
        .map_err(ApiError::storage)?;
        Ok(Self { conn: Arc::new(Mutex::new(conn)) })
    }

    /// Brings the tables of one feature up to date. Each step runs once, in order, in its own
    /// transaction. Steps that were released are never edited, only new ones are added.
    pub fn migrate(&self, feature: &str, steps: &[&str]) -> ApiResult<()> {
        let mut conn = self.lock();
        let done: usize = conn
            .query_row("SELECT version FROM feature_versions WHERE feature = ?1", [feature], |row| row.get::<_, i64>(0))
            .map(|version| version as usize)
            .or_else(|error| if error == rusqlite::Error::QueryReturnedNoRows { Ok(0) } else { Err(error) })
            .map_err(ApiError::storage)?;
        if done > steps.len() {
            return Err(ApiError::storage(format!("the data of {feature} was written by a newer Parcel")));
        }
        for (index, step) in steps.iter().enumerate().skip(done) {
            let tx = conn.transaction().map_err(ApiError::storage)?;
            tx.execute_batch(step).map_err(ApiError::storage)?;
            tx.execute(
                "INSERT INTO feature_versions (feature, version) VALUES (?1, ?2)
                 ON CONFLICT (feature) DO UPDATE SET version = excluded.version",
                rusqlite::params![feature, (index + 1) as i64],
            )
            .map_err(ApiError::storage)?;
            tx.commit().map_err(ApiError::storage)?;
        }
        Ok(())
    }

    /// Writes the journal into the database and empties it. Until then it still holds what was deleted.
    pub async fn empty_journal(&self) -> ApiResult<()> {
        let db = self.clone();
        let empty = move || db.lock().query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        tokio::task::spawn_blocking(empty).await.map_err(ApiError::internal)?.map_err(ApiError::storage)
    }

    /// Runs `work` in a transaction on a thread that may block. An error rolls everything back.
    pub async fn run<T, F>(&self, work: F) -> ApiResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    {
        let db = self.clone();
        tokio::task::spawn_blocking(move || transact(&mut db.lock(), work)).await.map_err(ApiError::internal)?
    }

    /// Like [`Db::run`], but the change is on the disk when this returns. Otherwise a power cut can take
    /// back the last seconds. It is slower, so it is only for what must never happen twice.
    pub async fn run_synced<T, F>(&self, work: F) -> ApiResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    {
        let db = self.clone();
        let run = move || {
            let mut conn = db.lock();
            conn.pragma_update(None, "synchronous", "FULL").map_err(ApiError::storage)?;
            let result = transact(&mut conn, work);
            conn.pragma_update(None, "synchronous", "NORMAL").map_err(ApiError::storage)?;
            result
        };
        tokio::task::spawn_blocking(run).await.map_err(ApiError::internal)?
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        // A panic inside `work` drops the transaction, which rolls it back, so the connection is fine.
        self.conn.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn transact<T>(conn: &mut Connection, work: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<T>) -> ApiResult<T> {
    let tx = conn.transaction().map_err(ApiError::storage)?;
    let value = work(&tx).map_err(ApiError::storage)?;
    tx.commit().map_err(ApiError::storage)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn steps_run_once_and_in_order() {
        let db = Db::in_memory().unwrap();
        let first = ["CREATE TABLE t (a INTEGER) STRICT; INSERT INTO t VALUES (1);"];
        db.migrate("test", &first).unwrap();
        db.migrate("test", &first).unwrap();
        db.migrate("test", &[first[0], "INSERT INTO t VALUES (2);"]).unwrap();
        let sum: i64 = db.run(|tx| tx.query_row("SELECT sum(a) FROM t", [], |row| row.get(0))).await.unwrap();
        assert_eq!(sum, 3);
        assert!(db.migrate("test", &first).is_err(), "older code must not touch newer data");
    }

    #[tokio::test]
    async fn only_important_changes_wait_for_the_disk() {
        let db = Db::in_memory().unwrap();
        let level = |tx: &rusqlite::Transaction<'_>| tx.query_row("PRAGMA synchronous", [], |row| row.get::<_, i64>(0));
        assert_eq!(db.run_synced(level).await.unwrap(), 2);
        assert_eq!(db.run(level).await.unwrap(), 1);
    }

    #[tokio::test]
    async fn an_error_rolls_back() {
        let db = Db::in_memory().unwrap();
        db.migrate("test", &["CREATE TABLE t (a INTEGER UNIQUE) STRICT;"]).unwrap();
        let failed = db.run(|tx| tx.execute_batch("INSERT INTO t VALUES (1); INSERT INTO t VALUES (1);")).await;
        assert!(failed.is_err());
        let rows: i64 = db.run(|tx| tx.query_row("SELECT count(*) FROM t", [], |row| row.get(0))).await.unwrap();
        assert_eq!(rows, 0);
    }

    #[tokio::test]
    async fn deleted_words_are_gone_from_the_files() {
        let folder = tempfile::tempdir().unwrap();
        let db = Db::open(&folder.path().join("test.db")).unwrap();
        db.migrate("test", &["CREATE TABLE t (a TEXT) STRICT;"]).unwrap();
        db.run(|tx| tx.execute("INSERT INTO t VALUES ('a secret word')", [])).await.unwrap();
        let found = || {
            let files = std::fs::read_dir(folder.path()).unwrap().map(|file| std::fs::read(file.unwrap().path()).unwrap());
            files.filter(|bytes| bytes.windows(13).any(|part| part == b"a secret word")).count()
        };
        db.empty_journal().await.unwrap();
        assert_eq!(found(), 1);
        db.run(|tx| tx.execute("DELETE FROM t", [])).await.unwrap();
        db.empty_journal().await.unwrap();
        assert_eq!(found(), 0);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn nobody_else_on_this_computer_can_read_the_files() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let db = Db::open(&folder.path().join("test.db")).unwrap();
        db.migrate("test", &["CREATE TABLE t (a TEXT) STRICT;"]).unwrap();
        let mut files = 0;
        for file in std::fs::read_dir(folder.path()).unwrap().map(|file| file.unwrap()) {
            assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600, "{:?}", file.file_name());
            files += 1;
        }
        assert_eq!(files, 3, "the database and the two files that SQLite puts beside it");
    }
}
