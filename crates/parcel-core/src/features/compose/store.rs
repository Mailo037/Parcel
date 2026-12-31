//! The tables of the mails that are being written.

use parcel_model::{AccountId, Answer, DraftContent, DraftFile, DraftId, FileKind, MailId, OriginalMail};
use rusqlite::{OptionalExtension, Result, Transaction, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::message::OutgoingFile;

pub const MIGRATIONS: &[&str] = &["
    CREATE TABLE compose_drafts (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        state TEXT NOT NULL,
        content TEXT NOT NULL,
        thread TEXT NOT NULL,
        began TEXT NOT NULL,
        mail INTEGER,
        token TEXT NOT NULL,
        changed_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX compose_drafts_mail ON compose_drafts (mail);
    CREATE TABLE compose_files (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        draft INTEGER NOT NULL REFERENCES compose_drafts (id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        mime TEXT NOT NULL,
        size INTEGER NOT NULL,
        received INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX compose_files_draft ON compose_files (draft);
    CREATE TABLE compose_pieces (
        file INTEGER NOT NULL REFERENCES compose_files (id) ON DELETE CASCADE,
        start INTEGER NOT NULL,
        data BLOB NOT NULL,
        UNIQUE (file, start)
    ) STRICT;
"];

/// Where a mail is between the first word and the provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Something is written that the drafts folder does not know yet.
    Open,
    /// The drafts folder has the same.
    Kept,
    /// It waits in `schedule`. Nobody changes it.
    Planned,
    /// It waits in `schedule`, and somebody is changing it.
    Paused,
    /// Thrown away. It stays for a while, so that this can be undone.
    Gone,
}

impl State {
    const ALL: [State; 5] = [State::Open, State::Kept, State::Planned, State::Paused, State::Gone];

    fn as_str(self) -> &'static str {
        match self {
            State::Open => "open",
            State::Kept => "kept",
            State::Planned => "planned",
            State::Paused => "paused",
            State::Gone => "gone",
        }
    }
}

/// How the mail hangs together with others.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Thread {
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub original: Option<Original>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Original {
    pub mail: MailId,
    pub shown: OriginalMail,
    /// Ready to be sent along.
    pub html: Option<String>,
}

impl Thread {
    /// The mail that has been answered once this one is sent.
    pub fn answers(&self) -> Option<MailId> {
        self.original.as_ref().filter(|original| original.shown.how != Answer::Forward).map(|original| original.mail)
    }
}

/// What was there before the person wrote anything.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Beginning {
    pub content: DraftContent,
    pub files: Vec<i64>,
}

#[derive(Debug, Clone)]
pub struct Row {
    pub id: DraftId,
    pub state: State,
    pub content: DraftContent,
    pub thread: Thread,
    pub began: Beginning,
    /// The copy in the drafts folder.
    pub mail: Option<MailId>,
    /// The random part of its Message-ID. It stays the same when sending has to be tried again, and changes with the
    /// mail: a provider may drop another version with the same ID, because it takes it for a repetition.
    pub token: String,
    pub files: Vec<StoredFile>,
}

#[derive(Debug, Clone)]
pub struct StoredFile {
    pub shown: DraftFile,
    pub received: u64,
}

impl StoredFile {
    pub fn is_complete(&self) -> bool {
        self.received == self.shown.size
    }
}

impl Row {
    /// Nothing that would be a pity to lose.
    pub fn is_untouched(&self) -> bool {
        let (now, then) = (&self.content, &self.began.content);
        self.mail.is_none()
            && self.files.iter().map(|file| file.shown.id).eq(self.began.files.iter().copied())
            && (now.text.trim(), &now.subject, &now.to, &now.cc, &now.bcc)
                == (then.text.trim(), &then.subject, &then.to, &then.cc, &then.bcc)
    }
}

pub struct NewDraft {
    pub state: State,
    pub content: DraftContent,
    pub thread: Thread,
    pub mail: Option<MailId>,
    pub files: Vec<OutgoingFile>,
}

const PIECE: usize = 1 << 20;

pub fn insert(tx: &Transaction<'_>, draft: &NewDraft, now: i64) -> Result<DraftId> {
    let mut began = Beginning { content: draft.content.clone(), files: vec![] };
    tx.execute(
        "INSERT INTO compose_drafts (state, content, thread, began, mail, token, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, lower(hex(randomblob(16))), ?6)",
        params![draft.state.as_str(), json(&draft.content), json(&draft.thread), json(&began), draft.mail, now],
    )?;
    let id = tx.last_insert_rowid();
    for file in &draft.files {
        let number = add_file(tx, id, &file.name, &file.mime, file.bytes.len() as u64)?;
        for (index, piece) in file.bytes.chunks(PIECE).enumerate() {
            add_piece(tx, number, (index * PIECE) as u64, piece)?;
        }
        began.files.push(number);
    }
    tx.execute("UPDATE compose_drafts SET began = ?2 WHERE id = ?1", params![id, json(&began)])?;
    Ok(id)
}

pub fn load(tx: &Transaction<'_>, id: DraftId) -> Result<Option<Row>> {
    let row = tx
        .query_row("SELECT state, content, thread, began, mail, token FROM compose_drafts WHERE id = ?1", [id], |row| {
            let state: String = row.get(0)?;
            Ok(Row {
                id,
                state: State::ALL.into_iter().find(|known| known.as_str() == state).unwrap_or(State::Open),
                content: parse(row, 1)?,
                thread: parse(row, 2)?,
                began: parse(row, 3)?,
                mail: row.get(4)?,
                token: row.get(5)?,
                files: vec![],
            })
        })
        .optional()?;
    let Some(mut row) = row else { return Ok(None) };
    row.files = files(tx, id)?;
    Ok(Some(row))
}

fn files(tx: &Transaction<'_>, draft: DraftId) -> Result<Vec<StoredFile>> {
    tx.prepare("SELECT id, name, mime, size, received FROM compose_files WHERE draft = ?1 ORDER BY id")?
        .query_map([draft], |row| {
            let mime: String = row.get(2)?;
            Ok(StoredFile {
                shown: DraftFile {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    size: row.get::<_, i64>(3)? as u64,
                    kind: if mime.starts_with("image/") { FileKind::Image } else { FileKind::Document },
                    mime,
                },
                received: row.get::<_, i64>(4)? as u64,
            })
        })?
        .collect()
}

/// The draft that lies in the drafts folder as this mail.
pub fn find_by_mail(tx: &Transaction<'_>, mail: MailId) -> Result<Option<DraftId>> {
    tx.query_row("SELECT id FROM compose_drafts WHERE mail = ?1 AND state IN ('open', 'kept')", [mail], |row| row.get(0))
        .optional()
}

/// The person changed something, and `content` is how it reads now.
pub fn save(tx: &Transaction<'_>, id: DraftId, content: &DraftContent, state: State, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE compose_drafts SET content = ?2, state = ?3, changed_at = ?4, token = lower(hex(randomblob(16))) WHERE id = ?1",
        params![id, json(content), state.as_str(), now],
    )?;
    Ok(())
}

/// It waits in `schedule`. From now on it is worth keeping, also when the person sent it just as it began.
pub fn set_planned(tx: &Transaction<'_>, id: DraftId, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE compose_drafts SET state = 'planned', began = ?2, changed_at = ?3 WHERE id = ?1",
        params![id, json(&Beginning::default()), now],
    )?;
    Ok(())
}

pub fn set_state(tx: &Transaction<'_>, id: DraftId, state: State, now: i64) -> Result<()> {
    tx.execute("UPDATE compose_drafts SET state = ?2, changed_at = ?3 WHERE id = ?1", params![id, state.as_str(), now])?;
    Ok(())
}

pub fn set_mail(tx: &Transaction<'_>, id: DraftId, mail: Option<MailId>) -> Result<()> {
    tx.execute("UPDATE compose_drafts SET mail = ?2 WHERE id = ?1", params![id, mail])?;
    Ok(())
}

/// The drafts folder of `account` has it now, the way it looked in `seen`. Whatever was written in the meantime
/// stays marked as new.
pub fn set_kept(tx: &Transaction<'_>, seen: &Row, mail: MailId, account: &AccountId) -> Result<()> {
    set_mail(tx, seen.id, Some(mail))?;
    let numbers = |row: &Row| row.files.iter().map(|file| file.shown.id).collect::<Vec<_>>();
    if let Some(row) = load(tx, seen.id)?
        && row.state == State::Open
        && row.content == seen.content
        && numbers(&row) == numbers(seen)
    {
        let content = DraftContent { account: account.clone(), ..row.content };
        tx.execute("UPDATE compose_drafts SET state = 'kept', content = ?2 WHERE id = ?1", params![seen.id, json(&content)])?;
    }
    Ok(())
}

/// Nothing was changed in the future. The clock of this device was wrong then.
pub fn mend_times(tx: &Transaction<'_>, now: i64) -> Result<()> {
    tx.execute("UPDATE compose_drafts SET changed_at = ?1 WHERE changed_at > ?1", [now])?;
    Ok(())
}

pub fn delete(tx: &Transaction<'_>, id: DraftId) -> Result<()> {
    tx.execute("DELETE FROM compose_drafts WHERE id = ?1", [id])?;
    Ok(())
}

pub fn in_state(tx: &Transaction<'_>, state: State, before: i64) -> Result<Vec<DraftId>> {
    tx.prepare("SELECT id FROM compose_drafts WHERE state = ?1 AND changed_at <= ?2 ORDER BY id")?
        .query_map(params![state.as_str(), before], |row| row.get(0))?
        .collect()
}

pub fn add_file(tx: &Transaction<'_>, draft: DraftId, name: &str, mime: &str, size: u64) -> Result<i64> {
    tx.execute(
        "INSERT INTO compose_files (draft, name, mime, size, received) VALUES (?1, ?2, ?3, ?4, 0)",
        params![draft, name, mime, size as i64],
    )?;
    Ok(tx.last_insert_rowid())
}

/// The draft of a file, its size and how much of it is here.
pub fn file(tx: &Transaction<'_>, id: i64) -> Result<Option<(DraftId, u64, u64)>> {
    tx.query_row("SELECT draft, size, received FROM compose_files WHERE id = ?1", [id], |row| {
        Ok((row.get(0)?, row.get::<_, i64>(1)? as u64, row.get::<_, i64>(2)? as u64))
    })
    .optional()
}

pub fn add_piece(tx: &Transaction<'_>, file: i64, start: u64, data: &[u8]) -> Result<()> {
    tx.execute("INSERT INTO compose_pieces (file, start, data) VALUES (?1, ?2, ?3)", params![file, start as i64, data])?;
    tx.execute("UPDATE compose_files SET received = received + ?2 WHERE id = ?1", params![file, data.len() as i64])?;
    Ok(())
}

pub fn rename_file(tx: &Transaction<'_>, id: i64, name: &str) -> Result<()> {
    tx.execute("UPDATE compose_files SET name = ?2 WHERE id = ?1", params![id, name])?;
    Ok(())
}

/// One file of a draft, as the window shows it, if all of it is here.
pub fn complete_file(tx: &Transaction<'_>, id: i64) -> Result<Option<StoredFile>> {
    let Some((draft, _, _)) = file(tx, id)? else { return Ok(None) };
    Ok(files(tx, draft)?.into_iter().find(|file| file.shown.id == id && file.is_complete()))
}

pub fn remove_file(tx: &Transaction<'_>, id: i64) -> Result<()> {
    tx.execute("DELETE FROM compose_files WHERE id = ?1", [id])?;
    Ok(())
}

/// Files that only arrived in part. The window that was sending them is gone.
pub fn drop_unfinished(tx: &Transaction<'_>, draft: DraftId) -> Result<()> {
    tx.execute("DELETE FROM compose_files WHERE draft = ?1 AND received < size", [draft])?;
    Ok(())
}

pub fn contents(tx: &Transaction<'_>, files: &[StoredFile]) -> Result<Vec<OutgoingFile>> {
    let mut pieces = tx.prepare("SELECT data FROM compose_pieces WHERE file = ?1 ORDER BY start")?;
    let mut result = vec![];
    for file in files {
        let mut bytes = Vec::with_capacity(file.shown.size as usize);
        let mut rows = pieces.query([file.shown.id])?;
        while let Some(row) = rows.next()? {
            bytes.extend_from_slice(row.get_ref(0)?.as_blob()?);
        }
        result.push(OutgoingFile { name: file.shown.name.clone(), mime: file.shown.mime.clone(), bytes });
    }
    Ok(result)
}

fn json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("plain data turns into JSON")
}

fn parse<T: DeserializeOwned>(row: &rusqlite::Row<'_>, column: usize) -> Result<T> {
    let text = row.get_ref(column)?.as_str()?;
    serde_json::from_str(text)
        .map_err(|error| rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, Box::new(error)))
}
