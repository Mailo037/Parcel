//! The tables of the outbox and of the reminders.

use parcel_model::{AccountId, DraftId, ErrorCode, MailId, Planned, PlannedState, Unanswered};
use rusqlite::{OptionalExtension, Result, Transaction, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::features::compose::{Sent, Summary};

pub const MIGRATIONS: &[&str] = &["
    CREATE TABLE schedule_outbox (
        draft INTEGER PRIMARY KEY,
        state TEXT NOT NULL,
        account TEXT NOT NULL,
        people TEXT NOT NULL,
        subject TEXT NOT NULL,
        snippet TEXT NOT NULL,
        has_files INTEGER NOT NULL,
        message_id TEXT NOT NULL,
        remind_days INTEGER,
        right_away INTEGER NOT NULL,
        send_at INTEGER NOT NULL,
        try_at INTEGER NOT NULL,
        tries INTEGER NOT NULL DEFAULT 0,
        tried_at INTEGER,
        code TEXT,
        refused TEXT NOT NULL DEFAULT '[]',
        filed INTEGER NOT NULL DEFAULT 0
    ) STRICT;
    CREATE TABLE schedule_reminders (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        account TEXT NOT NULL,
        people TEXT NOT NULL,
        subject TEXT NOT NULL,
        message_id TEXT NOT NULL,
        mail INTEGER,
        sent_at INTEGER NOT NULL,
        due_at INTEGER NOT NULL,
        done INTEGER NOT NULL DEFAULT 0
    ) STRICT;
"];

/// The way of a mail through the outbox. Each step is written down before it happens, so that after a
/// crash it is clear what may be repeated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Leaves at `try_at`.
    Waiting,
    /// On its way to the provider, the last word has not been said. Safe to repeat.
    Sending,
    /// The last word is being said. Nobody knows how it ended until the next step is written.
    Leaving,
    /// The provider has it. Only the own copy is missing.
    Sent,
    /// Somebody is changing it.
    Paused,
    /// Waits for the person.
    Failed,
}

impl Step {
    const ALL: [Step; 6] = [Step::Waiting, Step::Sending, Step::Leaving, Step::Sent, Step::Paused, Step::Failed];

    fn as_str(self) -> &'static str {
        match self {
            Step::Waiting => "waiting",
            Step::Sending => "sending",
            Step::Leaving => "leaving",
            Step::Sent => "sent",
            Step::Paused => "paused",
            Step::Failed => "failed",
        }
    }
}

/// Puts a mail into the outbox or gives it a new time. False when it is too late for that.
pub fn put(tx: &Transaction<'_>, id: DraftId, mail: &Summary, right_away: bool, send_at: i64) -> Result<bool> {
    if !matches!(step(tx, id)?, None | Some(Step::Waiting | Step::Paused | Step::Failed)) {
        return Ok(false);
    }
    tx.execute(
        "INSERT OR REPLACE INTO schedule_outbox
         (draft, state, account, people, subject, snippet, has_files, message_id, remind_days, right_away, send_at, try_at)
         VALUES (?1, 'waiting', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
        params![
            id,
            mail.account,
            json(&mail.to),
            mail.subject,
            mail.snippet,
            mail.has_files,
            mail.message_id,
            mail.remind_days,
            right_away,
            send_at
        ],
    )?;
    Ok(true)
}

pub fn step(tx: &Transaction<'_>, id: DraftId) -> Result<Option<Step>> {
    let text: Option<String> =
        tx.query_row("SELECT state FROM schedule_outbox WHERE draft = ?1", [id], |row| row.get(0)).optional()?;
    Ok(text.and_then(|text| Step::ALL.into_iter().find(|step| step.as_str() == text)))
}

/// One step further, but only from the expected one. False when somebody else was faster.
pub fn advance(tx: &Transaction<'_>, id: DraftId, from: Step, to: Step) -> Result<bool> {
    let changed = tx.execute(
        "UPDATE schedule_outbox SET state = ?3 WHERE draft = ?1 AND state = ?2",
        params![id, from.as_str(), to.as_str()],
    )?;
    Ok(changed == 1)
}

/// Takes the mail for sending. Nobody else can get it afterwards.
pub fn claim(tx: &Transaction<'_>, id: DraftId, now: i64) -> Result<bool> {
    let changed = tx.execute(
        "UPDATE schedule_outbox SET state = 'sending', tries = tries + 1, tried_at = ?2
         WHERE draft = ?1 AND state = 'waiting' AND try_at <= ?2",
        params![id, now],
    )?;
    Ok(changed == 1)
}

pub fn due(tx: &Transaction<'_>, now: i64) -> Result<Vec<DraftId>> {
    tx.prepare("SELECT draft FROM schedule_outbox WHERE state = 'waiting' AND try_at <= ?1 ORDER BY try_at, draft")?
        .query_map([now], |row| row.get(0))?
        .collect()
}

/// Nobody waits because of a clock that was wrong when the mail came here.
pub fn mend_times(tx: &Transaction<'_>, now: i64, undo: i64) -> Result<()> {
    tx.execute(
        "UPDATE schedule_outbox SET try_at = ?1
         WHERE state = 'waiting' AND ((right_away = 1 AND code IS NULL AND try_at > ?1 + ?2) OR (code IS NOT NULL AND tried_at > ?1))",
        [now, undo],
    )?;
    Ok(())
}

/// It could not leave. With `next` it stays in line, otherwise it waits for the person.
pub fn fail(tx: &Transaction<'_>, id: DraftId, code: ErrorCode, refused: &[String], next: Option<i64>) -> Result<()> {
    let state = if next.is_some() { Step::Waiting } else { Step::Failed };
    tx.execute(
        "UPDATE schedule_outbox SET state = ?2, code = ?3, refused = ?4, try_at = coalesce(?5, try_at) WHERE draft = ?1",
        params![id, state.as_str(), json(&code), json(&refused), next],
    )?;
    Ok(())
}

pub fn account(tx: &Transaction<'_>, id: DraftId) -> Result<AccountId> {
    tx.query_row("SELECT account FROM schedule_outbox WHERE draft = ?1", [id], |row| row.get(0))
}

/// Whether the person wanted it to leave right away, and how often that was tried.
pub fn tries(tx: &Transaction<'_>, id: DraftId) -> Result<(bool, u32)> {
    tx.query_row("SELECT right_away, tries FROM schedule_outbox WHERE draft = ?1", [id], |row| Ok((row.get(0)?, row.get(1)?)))
}

/// When the last mail that still waits for "Undo" leaves.
pub fn undo_ends(tx: &Transaction<'_>, now: i64) -> Result<Option<i64>> {
    tx.query_row(
        "SELECT max(try_at) FROM schedule_outbox WHERE state = 'waiting' AND right_away = 1 AND code IS NULL AND try_at > ?1",
        [now],
        |row| row.get(0),
    )
}

/// "Undo" is over for everything that was sent right away.
pub fn end_undo(tx: &Transaction<'_>, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE schedule_outbox SET try_at = ?1 WHERE state = 'waiting' AND right_away = 1 AND code IS NULL AND try_at > ?1",
        [now],
    )?;
    Ok(())
}

/// The mailbox has a connection again. Mail that waited for one does not have to wait longer, only `rest`
/// milliseconds after its last try.
pub fn try_again(tx: &Transaction<'_>, account: &AccountId, codes: &[ErrorCode], rest: i64, now: i64) -> Result<usize> {
    let mut changed = 0;
    for code in codes {
        changed += tx.execute(
            "UPDATE schedule_outbox SET try_at = max(?4, tried_at + ?3)
             WHERE state = 'waiting' AND account = ?1 AND code = ?2 AND try_at > max(?4, tried_at + ?3)",
            params![account, json(code), rest, now],
        )?;
    }
    Ok(changed)
}

/// The provider has the mail, and maybe gave it another Message-ID.
pub fn has_left(tx: &Transaction<'_>, id: DraftId, new_id: Option<&str>, filed: bool) -> Result<()> {
    tx.execute(
        "UPDATE schedule_outbox SET state = 'sent', message_id = coalesce(?2, message_id), filed = ?3
         WHERE draft = ?1 AND state = 'leaving'",
        params![id, new_id, filed],
    )?;
    Ok(())
}

/// Whether nobody knows if the mail has left.
pub fn is_unclear(tx: &Transaction<'_>, id: DraftId) -> Result<bool> {
    let code: Option<String> = tx.query_row("SELECT code FROM schedule_outbox WHERE draft = ?1", [id], |row| row.get(0))?;
    Ok(code == Some(json(&ErrorCode::SendUnclear)))
}

/// Whether a mail is between two steps.
pub fn is_moving(tx: &Transaction<'_>) -> Result<bool> {
    tx.query_row("SELECT EXISTS (SELECT 1 FROM schedule_outbox WHERE state IN ('sending', 'leaving', 'sent'))", [], |row| {
        row.get(0)
    })
}

/// Parcel ended in the middle of something. A mail that was not handed over yet starts again.
/// One that was just leaving stays, because sending it twice would be worse than asking.
pub fn recover(tx: &Transaction<'_>, now: i64) -> Result<()> {
    tx.execute("UPDATE schedule_outbox SET state = 'waiting', try_at = ?1 WHERE state = 'sending'", [now])?;
    tx.execute(
        "UPDATE schedule_outbox SET state = 'failed', code = ?1 WHERE state = 'leaving'",
        [json(&ErrorCode::SendUnclear)],
    )?;
    tx.execute("DELETE FROM schedule_reminders WHERE done = 1 AND due_at < ?1", [now - 30 * 24 * 60 * 60_000])?;
    Ok(())
}

pub fn remove(tx: &Transaction<'_>, id: DraftId) -> Result<()> {
    tx.execute("DELETE FROM schedule_outbox WHERE draft = ?1", [id])?;
    Ok(())
}

/// Mails that left, but whose own copy is not in the sent folder yet.
pub fn all_sent(tx: &Transaction<'_>) -> Result<Vec<DraftId>> {
    tx.prepare("SELECT draft FROM schedule_outbox WHERE state = 'sent'")?.query_map([], |row| row.get(0))?.collect()
}

pub fn sent(tx: &Transaction<'_>, id: DraftId) -> Result<Option<Sent>> {
    tx.query_row("SELECT tried_at, message_id, filed FROM schedule_outbox WHERE draft = ?1 AND state = 'sent'", [id], |row| {
        Ok(Sent { time: row.get(0)?, message_id: row.get(1)?, filed: row.get(2)? })
    })
    .optional()
}

/// Without mails that leave right away and have no trouble. The person thinks of them as sent.
pub fn planned(tx: &Transaction<'_>, account: Option<&AccountId>) -> Result<Vec<Planned>> {
    tx.prepare(
        "SELECT draft, state, account, people, subject, snippet, has_files, send_at, try_at, code, refused FROM schedule_outbox
         WHERE (?1 IS NULL OR account = ?1) AND state <> 'sent' AND (right_away = 0 OR code IS NOT NULL OR state = 'paused')
         ORDER BY send_at, draft",
    )?
    .query_map([account], |row| {
        let state: String = row.get(1)?;
        let code: Option<ErrorCode> = row.get::<_, Option<String>>(9)?.and_then(|code| serde_json::from_str(&code).ok());
        Ok(Planned {
            id: row.get(0)?,
            account: row.get(2)?,
            to: parse(row, 3)?,
            subject: row.get(4)?,
            snippet: row.get(5)?,
            has_files: row.get(6)?,
            send_at: row.get(7)?,
            state: match (state.as_str(), code) {
                ("waiting", None) => PlannedState::Waiting,
                ("waiting", Some(code)) => PlannedState::Retrying { code, next: row.get(8)? },
                ("paused", _) => PlannedState::Paused,
                ("failed", code) => PlannedState::Failed { code: code.unwrap_or(ErrorCode::Internal), refused: parse(row, 10)? },
                _ => PlannedState::Sending,
            },
        })
    })?
    .collect()
}

/// When there is something to do again.
pub fn next(tx: &Transaction<'_>, now: i64) -> Result<Option<i64>> {
    tx.query_row(
        "SELECT min(at) FROM (
            SELECT try_at AS at FROM schedule_outbox WHERE state = 'waiting'
            UNION ALL SELECT due_at FROM schedule_reminders WHERE done = 0 AND due_at > ?1)",
        [now],
        |row| row.get(0),
    )
}

/// Turns a sent mail into a reminder, if the person asked for one.
pub fn remember(tx: &Transaction<'_>, id: DraftId) -> Result<()> {
    tx.execute(
        "INSERT INTO schedule_reminders (account, people, subject, message_id, sent_at, due_at)
         SELECT account, people, subject, message_id, tried_at, tried_at + remind_days * 86400000
         FROM schedule_outbox WHERE draft = ?1 AND remind_days IS NOT NULL",
        [id],
    )?;
    Ok(())
}

/// The reminder about a sent mail learns where the own copy is.
pub fn set_mail(tx: &Transaction<'_>, id: DraftId, mail: MailId) -> Result<()> {
    tx.execute(
        "UPDATE schedule_reminders SET mail = ?2 WHERE message_id = (SELECT message_id FROM schedule_outbox WHERE draft = ?1)",
        params![id, mail],
    )?;
    Ok(())
}

/// Reminders whose time has come.
pub fn unanswered(tx: &Transaction<'_>, account: Option<&AccountId>, now: i64) -> Result<Vec<Unanswered>> {
    tx.prepare(
        "SELECT id, account, people, subject, message_id, mail, sent_at, due_at FROM schedule_reminders
         WHERE done = 0 AND due_at <= ?2 AND (?1 IS NULL OR account = ?1) ORDER BY sent_at, id",
    )?
    .query_map(params![account, now], |row| {
        Ok(Unanswered {
            id: row.get(0)?,
            account: row.get(1)?,
            to: parse(row, 2)?,
            subject: row.get(3)?,
            message_id: row.get(4)?,
            mail: row.get(5)?,
            sent_at: row.get(6)?,
            due_at: row.get(7)?,
        })
    })?
    .collect()
}

pub fn dismiss(tx: &Transaction<'_>, id: i64) -> Result<bool> {
    Ok(tx.execute("UPDATE schedule_reminders SET done = 1 WHERE id = ?1", [id])? == 1)
}

pub fn remind(tx: &Transaction<'_>, id: i64, at: i64) -> Result<bool> {
    Ok(tx.execute("UPDATE schedule_reminders SET done = 0, due_at = ?2 WHERE id = ?1", params![id, at])? == 1)
}

fn json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("plain data turns into JSON")
}

fn parse<T: DeserializeOwned>(row: &rusqlite::Row<'_>, column: usize) -> Result<T> {
    let text = row.get_ref(column)?.as_str()?;
    serde_json::from_str(text)
        .map_err(|error| rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, Box::new(error)))
}
