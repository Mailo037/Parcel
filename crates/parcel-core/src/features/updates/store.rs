//! What the updater remembers between two starts, so that a restart does not ask GitHub again.

use rusqlite::{OptionalExtension, Transaction, params};

use super::github::Found;

pub const MIGRATIONS: &[&str] = &["CREATE TABLE updates_state (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        auto INTEGER NOT NULL DEFAULT 1,
        -- The ETag of the last answer of GitHub. Asking with it costs nothing when nothing changed.
        tag TEXT,
        -- The newest release as JSON, see github::Found.
        release TEXT,
        checked_at INTEGER,
        last_try INTEGER,
        failures INTEGER NOT NULL DEFAULT 0,
        blocked_until INTEGER,
        -- The version whose file lies checked in the folder updates.
        ready TEXT
    ) STRICT;
    INSERT INTO updates_state (id) VALUES (1);"];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Saved {
    pub auto: bool,
    pub tag: Option<String>,
    pub release: Option<Found>,
    /// The last answer, in milliseconds since 1970.
    pub checked_at: Option<i64>,
    /// The last question, answered or not.
    pub last_try: Option<i64>,
    /// Questions in a row that got no answer.
    pub failures: u32,
    pub blocked_until: Option<i64>,
    pub ready: Option<String>,
}

pub fn load(tx: &Transaction<'_>) -> rusqlite::Result<Saved> {
    let row = tx
        .query_row(
            "SELECT auto, tag, release, checked_at, last_try, failures, blocked_until, ready FROM updates_state WHERE id = 1",
            [],
            |row| {
                let release: Option<String> = row.get(2)?;
                Ok(Saved {
                    auto: row.get(0)?,
                    tag: row.get(1)?,
                    // A release that cannot be read any more is asked for again.
                    release: release.and_then(|text| serde_json::from_str(&text).ok()),
                    checked_at: row.get(3)?,
                    last_try: row.get(4)?,
                    failures: row.get(5)?,
                    blocked_until: row.get(6)?,
                    ready: row.get(7)?,
                })
            },
        )
        .optional()?;
    Ok(row.unwrap_or(Saved { auto: true, ..Saved::default() }))
}

pub fn save(tx: &Transaction<'_>, saved: &Saved) -> rusqlite::Result<()> {
    let release = saved.release.as_ref().and_then(|release| serde_json::to_string(release).ok());
    tx.execute(
        "INSERT INTO updates_state (id, auto, tag, release, checked_at, last_try, failures, blocked_until, ready)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (id) DO UPDATE SET auto = excluded.auto, tag = excluded.tag, release = excluded.release,
           checked_at = excluded.checked_at, last_try = excluded.last_try, failures = excluded.failures,
           blocked_until = excluded.blocked_until, ready = excluded.ready",
        params![
            saved.auto,
            saved.tag,
            release,
            saved.checked_at,
            saved.last_try,
            saved.failures,
            saved.blocked_until,
            saved.ready
        ],
    )?;
    Ok(())
}
