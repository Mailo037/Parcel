//! What the sync writes into the database. Every function is part of one transaction.

use parcel_model::{FolderRole, MailId};
use rusqlite::{OptionalExtension, Result, Transaction, params};
use sha2::{Digest, Sha256};

use super::content::Envelope;
use super::folders::Found;
use super::people;
use super::queue::{done, next_try, settle};
use super::wire::{Flags, Head};

/// A folder of a mailbox with what is known about it.
#[derive(Debug, Clone)]
pub struct Folder {
    pub id: i64,
    pub role: FolderRole,
    pub name: String,
    /// Gmail's folder with every mail.
    pub everything: bool,
    pub validity: Option<u32>,
    pub next_uid: u32,
    pub modseq: Option<u64>,
    pub checked: i64,
    pub newest: i64,
}

impl Folder {
    /// Has never been read, or has to be read again.
    pub fn fresh(&self) -> bool {
        self.validity.is_none()
    }
}

/// The states of `mail_rest`.
pub mod rest {
    /// Was there before Parcel looked for the first time. Its header has to be loaded.
    pub const OLD: i64 = 0;
    /// Arrived since then. Its header has to be loaded.
    pub const NEW: i64 = 1;
    /// Marked as deleted by some program and not shown.
    pub const DEAD: i64 = 2;
    /// A copy that a move left behind. It has to be deleted.
    pub const LEFT: i64 = 3;
    /// The same mail is shown from another folder of Gmail, or it is the second copy of a sent mail.
    pub const TWIN: i64 = 4;
}

const FOLDER: &str = "id, role, name, everything, validity, next_uid, modseq, checked, newest";

fn read_folder(row: &rusqlite::Row<'_>) -> Result<Folder> {
    let role: String = row.get(1)?;
    Ok(Folder {
        id: row.get(0)?,
        role: FolderRole::parse(&role).unwrap_or(FolderRole::Archive),
        name: row.get(2)?,
        everything: row.get(3)?,
        validity: row.get(4)?,
        next_uid: row.get(5)?,
        modseq: row.get::<_, Option<i64>>(6)?.map(|modseq| modseq as u64),
        checked: row.get(7)?,
        newest: row.get(8)?,
    })
}

/// The folders of a mailbox in the order in which they are read, the inbox first.
pub fn folders(tx: &Transaction<'_>, account: &str) -> Result<Vec<Folder>> {
    let mut query = tx.prepare_cached(&format!("SELECT {FOLDER} FROM mail_folders WHERE account = ?1"))?;
    let mut folders = query.query_map([account], read_folder)?.collect::<Result<Vec<_>>>()?;
    folders.sort_by_key(|folder| FolderRole::ALL.iter().position(|role| *role == folder.role));
    Ok(folders)
}

pub fn folder(tx: &Transaction<'_>, id: i64) -> Result<Folder> {
    tx.prepare_cached(&format!("SELECT {FOLDER} FROM mail_folders WHERE id = ?1"))?.query_row([id], read_folder)
}

/// Takes over which folder has which job. Folders that are not in `found` are dropped with their mail.
pub fn set_folders(tx: &Transaction<'_>, account: &str, found: &[Found], now: i64) -> Result<()> {
    for old in folders(tx, account)? {
        match found.iter().find(|new| new.role == old.role) {
            Some(new) if new.name == old.name => {
                tx.execute("UPDATE mail_folders SET everything = ?2 WHERE id = ?1", params![old.id, new.all])?;
            }
            Some(new) => {
                reset(tx, old.id)?;
                tx.execute(
                    "UPDATE mail_folders SET name = ?2, everything = ?3 WHERE id = ?1",
                    params![old.id, new.name, new.all],
                )?;
            }
            None => {
                reset(tx, old.id)?;
                lose_expected(tx, &old, now)?;
                tx.execute("DELETE FROM mail_folders WHERE id = ?1", [old.id])?;
            }
        }
    }
    for new in found {
        tx.execute(
            "INSERT OR IGNORE INTO mail_folders (account, role, name, everything) VALUES (?1, ?2, ?3, ?4)",
            params![account, new.role.as_str(), new.name, new.all],
        )?;
    }
    Ok(())
}

/// The numbers of all mails in a folder are worthless. They stay in the list and are found again by Message-ID.
pub fn reset(tx: &Transaction<'_>, folder: i64) -> Result<()> {
    tx.execute("UPDATE mails SET uid = NULL WHERE folder = ?1", [folder])?;
    let hidden: Vec<i64> = tx
        .prepare("DELETE FROM mail_rest WHERE folder = ?1 RETURNING gmail")?
        .query_map([folder], |row| row.get::<_, Option<i64>>(0))?
        .filter_map(Result::transpose)
        .collect::<Result<_>>()?;
    for gmail in hidden {
        show_twin(tx, folder, gmail)?;
    }
    tx.execute("UPDATE mail_folders SET validity = NULL, next_uid = 1, modseq = NULL WHERE id = ?1", [folder])?;
    Ok(())
}

/// Everything up to `next_uid` is noted, so the folder counts as read.
pub fn finish_reading(tx: &Transaction<'_>, folder: i64, validity: u32, next_uid: u32) -> Result<()> {
    tx.execute(
        "UPDATE mail_folders SET validity = ?2, next_uid = max(next_uid, ?3) WHERE id = ?1",
        params![folder, validity, next_uid],
    )?;
    Ok(())
}

pub fn set_modseq(tx: &Transaction<'_>, folder: i64, modseq: Option<u64>) -> Result<()> {
    tx.execute("UPDATE mail_folders SET modseq = ?2 WHERE id = ?1", params![folder, modseq.map(|modseq| modseq as i64)])?;
    Ok(())
}

/// How many mails the server should have in this folder.
pub fn known(tx: &Transaction<'_>, folder: i64) -> Result<u32> {
    tx.query_row(
        "SELECT (SELECT count(*) FROM mails WHERE folder = ?1 AND uid IS NOT NULL)
              + (SELECT count(*) FROM mail_rest WHERE folder = ?1)",
        [folder],
        |row| row.get(0),
    )
}

/// The newest known numbers below `below`, in falling order.
pub fn known_uids(tx: &Transaction<'_>, folder: i64, below: u32, limit: u32) -> Result<Vec<u32>> {
    tx.prepare_cached(
        "SELECT uid FROM mails WHERE folder = ?1 AND uid < ?2
         UNION ALL SELECT uid FROM mail_rest WHERE folder = ?1 AND uid < ?2
         ORDER BY uid DESC LIMIT ?3",
    )?
    .query_map(params![folder, below, limit], |row| row.get(0))?
    .collect()
}

fn row_at(tx: &Transaction<'_>, folder: i64, uid: u32) -> Result<Option<MailId>> {
    tx.prepare_cached("SELECT id FROM mails WHERE folder = ?1 AND uid = ?2")?
        .query_row(params![folder, uid], |row| row.get(0))
        .optional()
}

fn set_rest(tx: &Transaction<'_>, folder: i64, uid: u32, state: i64, gmail: Option<i64>) -> Result<()> {
    tx.prepare_cached("INSERT OR REPLACE INTO mail_rest (folder, uid, state, gmail) VALUES (?1, ?2, ?3, ?4)")?
        .execute(params![folder, uid, state, gmail])?;
    Ok(())
}

/// The folder of Gmail with every mail.
fn everything(tx: &Transaction<'_>, account: &str) -> Result<Option<Folder>> {
    tx.prepare_cached(&format!("SELECT {FOLDER} FROM mail_folders WHERE account = ?1 AND everything = 1"))?
        .query_row([account], read_folder)
        .optional()
}

/// Whether Gmail has this mail in another folder than the one with everything.
fn elsewhere(tx: &Transaction<'_>, account: &str, everything: i64, gmail: i64) -> Result<bool> {
    tx.prepare_cached(
        "SELECT EXISTS (SELECT 1 FROM mails WHERE gmail = ?2 AND account = ?1 AND folder <> ?3)
             OR EXISTS (SELECT 1 FROM mail_rest r JOIN mail_folders f ON f.id = r.folder
                        WHERE r.gmail = ?2 AND f.account = ?1 AND r.folder <> ?3)",
    )?
    .query_row(params![account, gmail, everything], |row| row.get(0))
}

/// Notes mails that the server has and Parcel may not know. `new` when they came after the first look.
/// Answers whether something in the lists changed.
pub fn note(tx: &Transaction<'_>, account: &str, folder: &Folder, found: &[(u32, Option<u64>)], new: bool) -> Result<bool> {
    let all = everything(tx, account)?;
    let mut changed = false;
    for (uid, gmail) in found {
        let waiting: bool = tx
            .prepare_cached("SELECT EXISTS (SELECT 1 FROM mail_rest WHERE folder = ?1 AND uid = ?2)")?
            .query_row(params![folder.id, uid], |row| row.get(0))?;
        if waiting || row_at(tx, folder.id, *uid)?.is_some() {
            continue;
        }
        let mut state = if new { rest::NEW } else { rest::OLD };
        let gmail = gmail.map(|id| id as i64);
        if let Some(gmail) = gmail {
            // Gmail tells which mail it is, so a moved one is found without loading anything.
            if claim(tx, account, folder, *uid, None, Some(gmail))?.is_some() {
                changed = true;
                continue;
            }
            if folder.everything {
                if elsewhere(tx, account, folder.id, gmail)? {
                    state = rest::TWIN;
                }
            } else if let Some(all) = &all {
                tx.prepare_cached("UPDATE mail_rest SET state = ?3 WHERE gmail = ?1 AND folder = ?2 AND state < 2")?
                    .execute(params![gmail, all.id, rest::TWIN])?;
            }
        }
        set_rest(tx, folder.id, *uid, state, gmail)?;
    }
    Ok(changed)
}

/// What a mail is recognised by. The Message-ID alone is not enough: some machines use the same one for every
/// mail, and a draft that is saved again mostly keeps it.
#[derive(Clone, Copy)]
struct Marks<'a> {
    key: &'a str,
    size: u32,
    date: i64,
}

/// Finds the row that a mail of the server already has, and puts it there: a mail that was moved, that was
/// uploaded, or whose folder is read again.
fn claim(
    tx: &Transaction<'_>,
    account: &str,
    folder: &Folder,
    uid: u32,
    marks: Option<Marks<'_>>,
    gmail: Option<i64>,
) -> Result<Option<MailId>> {
    let (key, size, date) = (marks.map(|marks| marks.key), marks.map(|marks| marks.size), marks.map(|marks| marks.date));
    // Gmail's folder with everything has a copy of what shows from another folder. A row that was lost elsewhere is not it.
    // Hidden copies do not count, otherwise nothing would show at all.
    let twin: bool = folder.everything
        && tx
            .prepare_cached("SELECT EXISTS (SELECT 1 FROM mails WHERE gmail = ?1 AND account = ?2 AND folder <> ?3)")?
            .query_row(params![gmail, account, folder.id], |row| row.get(0))?;
    // Another server counts the bytes of the same mail differently, so the date is enough for one that is expected
    // here. What was written here and uploaded may look different altogether, because some servers rewrite it. But a
    // draft that certainly was not uploaded yet is not the one that another program saved with the same Message-ID.
    let homeless = tx
        .prepare_cached(
            "SELECT id FROM mails
             WHERE account = ?1 AND uid IS NULL
               AND (gmail = ?3 OR key = ?2 AND (size = ?6 AND date = ?7 OR lost IS NULL AND (date = ?7 OR outgoing = 1
                      AND (folder IS NOT NULL OR role = 'sent'
                           OR EXISTS (SELECT 1 FROM mail_queue WHERE mail = mails.id AND sent = 1)))))
               AND (folder = ?4 OR NOT ?8 AND (lost IS NOT NULL OR (folder IS NULL AND (role = ?5 OR role IS NULL))))
             ORDER BY size = ?6 AND date = ?7 DESC, folder IS NULL, lost IS NOT NULL, iif(lost IS NULL, -id, id) LIMIT 1",
        )?
        .query_row(params![account, key, gmail, folder.id, folder.role.as_str(), size, date, twin], |row| row.get(0))
        .optional()?;
    if let Some(id) = homeless {
        // A lost mail shows again. One that the person moved or erased meanwhile keeps that wish.
        tx.prepare_cached("UPDATE mails SET role = CASE WHEN lost IS NULL THEN role ELSE coalesce(role, ?2) END WHERE id = ?1")?
            .execute(params![id, folder.role.as_str()])?;
        place(tx, id, folder, Some(uid), gmail)?;
        return Ok(Some(id));
    }
    // Gmail: a mail from the archive is in the inbox again.
    let (Some(gmail), false) = (gmail, folder.everything) else { return Ok(None) };
    let Some(all) = everything(tx, account)? else { return Ok(None) };
    let archived: Option<(MailId, Option<u32>)> = tx
        .prepare_cached("SELECT id, uid FROM mails WHERE gmail = ?1 AND account = ?2 AND folder = ?3")?
        .query_row(params![gmail, account, all.id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let Some((id, old)) = archived else { return Ok(None) };
    tx.prepare_cached("UPDATE mails SET role = CASE WHEN role = ?2 THEN ?3 ELSE role END WHERE id = ?1")?.execute(params![
        id,
        all.role.as_str(),
        folder.role.as_str()
    ])?;
    place(tx, id, folder, Some(uid), Some(gmail))?;
    if let Some(old) = old {
        set_rest(tx, all.id, old, rest::TWIN, Some(gmail))?;
    }
    Ok(Some(id))
}

/// Notes where a mail is at the server.
pub fn place(tx: &Transaction<'_>, id: MailId, folder: &Folder, uid: Option<u32>, gmail: Option<i64>) -> Result<()> {
    // Whatever else stood for this mail of the server goes, a mail never shows twice.
    tx.prepare_cached("DELETE FROM mails WHERE folder = ?1 AND uid = ?2 AND id <> ?3")?.execute(params![folder.id, uid, id])?;
    tx.prepare_cached("DELETE FROM mail_rest WHERE folder = ?1 AND uid = ?2")?.execute(params![folder.id, uid])?;
    tx.prepare_cached("UPDATE mails SET folder = ?2, uid = ?3, lost = NULL, gmail = coalesce(?4, gmail) WHERE id = ?1")?
        .execute(params![id, folder.id, uid, gmail])?;
    if let Some(gmail) = gmail
        && !folder.everything
    {
        hide_twin(tx, id, gmail)?;
    }
    settle(tx, id)
}

/// The copy of this mail in Gmail's folder with everything does not show.
fn hide_twin(tx: &Transaction<'_>, id: MailId, gmail: i64) -> Result<()> {
    let account: String = tx.prepare_cached("SELECT account FROM mails WHERE id = ?1")?.query_row([id], |row| row.get(0))?;
    let Some(all) = everything(tx, &account)? else { return Ok(()) };
    let double: Option<u32> = tx
        .prepare_cached("DELETE FROM mails WHERE gmail = ?1 AND folder = ?2 AND id <> ?3 AND uid IS NOT NULL RETURNING uid")?
        .query_row(params![gmail, all.id, id], |row| row.get(0))
        .optional()?;
    if let Some(uid) = double {
        set_rest(tx, all.id, uid, rest::TWIN, Some(gmail))?;
    }
    tx.prepare_cached("UPDATE mail_rest SET state = ?3 WHERE gmail = ?1 AND folder = ?2 AND state < 2")?.execute(params![
        gmail,
        all.id,
        rest::TWIN
    ])?;
    Ok(())
}

/// A mail of Gmail left this folder. If there still is a copy in the folder with everything, that one has to show now.
pub fn show_twin(tx: &Transaction<'_>, folder: i64, gmail: i64) -> Result<()> {
    tx.prepare_cached(
        "UPDATE mail_rest SET state = ?2 WHERE gmail = ?1 AND state = ?3
         AND folder IN (SELECT a.id FROM mail_folders a JOIN mail_folders f ON f.account = a.account
                        WHERE f.id = ?4 AND a.everything = 1 AND a.id <> f.id)",
    )?
    .execute(params![gmail, rest::OLD, rest::TWIN, folder])?;
    Ok(())
}

/// Puts a mail where the server moved it. `uid` is its new number if the server told it, `copied` when the
/// mail is still in the old folder as well.
pub fn moved(tx: &Transaction<'_>, id: MailId, from: &Folder, to: &Folder, uid: Option<u32>, copied: bool) -> Result<()> {
    let place_now: Option<(Option<u32>, Option<i64>, String)> = tx
        .query_row("SELECT uid, gmail, account FROM mails WHERE id = ?1", [id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .optional()?;
    let Some((Some(old), gmail, account)) = place_now else { return Ok(()) };
    if copied && !from.everything {
        set_rest(tx, from.id, old, rest::LEFT, gmail)?;
    }
    let Some(gmail) = gmail else { return place(tx, id, to, uid, None) };

    let away = matches!(to.role, FolderRole::Spam | FolderRole::Bin);
    if from.everything && !away {
        set_rest(tx, from.id, old, rest::TWIN, Some(gmail))?;
    }
    if to.everything {
        // Another program may have put it into the inbox meanwhile. Then it still has to get out of there. In every other
        // folder, such as sent mail, it stays.
        let elsewhere: Option<(MailId, i64, u32)> = tx
            .query_row(
                "SELECT m.id, m.folder, m.uid FROM mails m JOIN mail_folders f ON f.id = m.folder
                 WHERE m.gmail = ?1 AND m.account = ?2 AND m.id <> ?3 AND f.role = 'inbox' AND m.uid IS NOT NULL",
                params![gmail, account, id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        if let Some((other, place_now, uid)) = elsewhere {
            tx.execute("UPDATE mails SET server = n.server FROM mails n WHERE mails.id = ?1 AND n.id = ?2", params![id, other])?;
            return place(tx, id, &folder(tx, place_now)?, Some(uid), None);
        }
        // It was there all the time, and Parcel knows its number.
        let twin = tx
            .query_row("SELECT uid FROM mail_rest WHERE gmail = ?1 AND folder = ?2", params![gmail, to.id], |row| row.get(0))
            .optional()?;
        return place(tx, id, to, twin.or(uid), None);
    }
    if away
        && uid.is_some()
        && let Some(all) = everything(tx, &account)?
    {
        tx.execute("DELETE FROM mail_rest WHERE gmail = ?1 AND folder = ?2", params![gmail, all.id])?;
    }
    place(tx, id, to, uid, None)
}

/// A mail with everything the lists need.
pub struct Fetched {
    pub head: Head,
    pub envelope: Envelope,
    /// The beginning of the text was there, so snippet and files are known.
    pub peeked: bool,
}

#[derive(Debug, Default)]
pub struct Added {
    /// New unread mail in the inbox.
    pub arrived: Vec<MailId>,
    pub changed: bool,
}

/// Mail that is older than the newest one by more than this was somewhere else before. Real news can be a
/// little late, when a provider fetches it from another mailbox for example.
const DAY: i64 = 86_400_000;

/// Puts loaded mails into the lists.
pub fn add(tx: &Transaction<'_>, account: &str, address: &str, folder: &Folder, mails: &[Fetched], now: i64) -> Result<Added> {
    let mut added = Added::default();
    let mut newest = folder.newest;
    for mail in mails {
        let Fetched { head, envelope, .. } = mail;
        let gmail = head.gmail.map(|id| id as i64);
        let was = tx
            .prepare_cached("DELETE FROM mail_rest WHERE folder = ?1 AND uid = ?2 RETURNING state")?
            .query_row(params![folder.id, head.uid], |row| row.get::<_, i64>(0))
            .optional()?;
        if head.deleted {
            set_rest(tx, folder.id, head.uid, rest::DEAD, gmail)?;
            continue;
        }
        let arrived = head.arrived.unwrap_or(now);
        if arrived < now + DAY {
            // A date from the future must not keep real news away.
            newest = newest.max(arrived);
        }
        let key = key(head, envelope);
        // Whoever writes a date from the future into a mail does not get to stay on top.
        let date = envelope.date.filter(|date| *date < arrived + DAY).unwrap_or(arrived);
        let known = match row_at(tx, folder.id, head.uid)? {
            Some(id) => Some(id),
            None => claim(tx, account, folder, head.uid, Some(Marks { key: &key, size: head.size, date }), gmail)?,
        };
        if known.is_some() {
            set_flags(tx, folder, std::slice::from_ref(head), now)?;
            added.changed = true;
            continue;
        }
        let twin = match gmail {
            Some(gmail) if folder.everything => elsewhere(tx, account, folder.id, gmail)?,
            // Some providers keep a copy of what they send, and the one from Parcel is there already.
            _ => folder.role == FolderRole::Sent && has_key(tx, account, folder.id, &key)?,
        };
        if twin {
            set_rest(tx, folder.id, head.uid, rest::TWIN, gmail)?;
            continue;
        }
        let flags = head.flags.unwrap_or_default();
        let own = envelope.from.address.eq_ignore_ascii_case(address);
        let outgoing = match folder.role {
            FolderRole::Sent | FolderRole::Drafts => true,
            FolderRole::Archive | FolderRole::Bin => own,
            FolderRole::Inbox | FolderRole::Spam => false,
        };
        let row = NewMail {
            account,
            address,
            role: folder.role,
            flags,
            place: Some((folder.id, head.uid)),
            key: &key,
            gmail,
            date,
            outgoing,
            peeked: mail.peeked,
            size: head.size,
        };
        let id = insert(tx, &row, envelope)?;
        added.changed = true;
        if was == Some(rest::NEW) && folder.role == FolderRole::Inbox && flags.unread && arrived >= folder.newest - DAY {
            added.arrived.push(id);
        }
    }
    tx.prepare_cached("UPDATE mail_folders SET newest = max(newest, ?2) WHERE id = ?1")?.execute(params![folder.id, newest])?;
    Ok(added)
}

fn has_key(tx: &Transaction<'_>, account: &str, folder: i64, key: &str) -> Result<bool> {
    tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM mails WHERE key = ?1 AND account = ?2 AND folder = ?3 AND uid IS NOT NULL)",
        params![key, account, folder],
        |row| row.get(0),
    )
}

pub struct NewMail<'a> {
    pub account: &'a str,
    /// The address of the mailbox itself.
    pub address: &'a str,
    pub role: FolderRole,
    pub flags: Flags,
    /// Folder and number at the server. Missing for mail that was written here.
    pub place: Option<(i64, u32)>,
    pub key: &'a str,
    pub gmail: Option<i64>,
    pub date: i64,
    pub outgoing: bool,
    pub peeked: bool,
    pub size: u32,
}

pub fn insert(tx: &Transaction<'_>, mail: &NewMail<'_>, envelope: &Envelope) -> Result<MailId> {
    let refs: Vec<String> =
        envelope.references.iter().map(|id| id.split_whitespace().collect()).filter(|id: &String| !id.is_empty()).collect();
    let recipients =
        serde_json::to_string(&envelope.to).map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
    tx.prepare_cached(
        "INSERT INTO mails (account, role, unread, starred, answered, folder, uid, server, key, gmail, refs, date, outgoing,
                            from_name, from_address, recipients, subject, snippet, has_files, peeked, size, code)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
    )?
    .execute(params![
        mail.account,
        mail.role.as_str(),
        mail.flags.unread,
        mail.flags.starred,
        mail.flags.answered,
        mail.place.map(|(folder, _)| folder),
        mail.place.map(|(_, uid)| uid),
        mail.flags.bits(),
        mail.key,
        mail.gmail,
        refs.join(" "),
        mail.date,
        mail.outgoing,
        envelope.from.name,
        envelope.from.address,
        recipients,
        envelope.subject,
        envelope.snippet,
        envelope.has_files,
        mail.peeked,
        mail.size,
        envelope.code.as_ref().filter(|_| !mail.outgoing)
    ])?;
    let id = tx.last_insert_rowid();
    for reference in &refs {
        tx.prepare_cached("INSERT OR IGNORE INTO mail_refs (ref, mail) VALUES (?1, ?2)")?
            .execute(params![hash(reference), id])?;
    }
    if !matches!(mail.role, FolderRole::Spam | FolderRole::Bin) {
        let to = envelope.to.iter().chain(&envelope.cc).chain(&envelope.bcc);
        if mail.outgoing {
            people::count(tx, mail.account, mail.date, to, people::WRITTEN_TO)?;
        } else {
            let others = to.chain([&envelope.from]).filter(|person| !person.address.eq_ignore_ascii_case(mail.address));
            people::count(tx, mail.account, mail.date, others, people::SEEN)?;
        }
    }
    Ok(id)
}

/// These mails are no longer in the folder. Answers whether something in the lists changed.
pub fn gone(tx: &Transaction<'_>, folder: &Folder, uids: &[u32], now: i64) -> Result<bool> {
    let mut changed = false;
    for uid in uids {
        let Some(id) = row_at(tx, folder.id, *uid)? else {
            let hidden: Option<Option<i64>> = tx
                .prepare_cached("DELETE FROM mail_rest WHERE folder = ?1 AND uid = ?2 RETURNING gmail")?
                .query_row(params![folder.id, uid], |row| row.get(0))
                .optional()?;
            if let Some(Some(gmail)) = hidden {
                show_twin(tx, folder.id, gmail)?;
            }
            continue;
        };
        changed = true;
        lose(tx, id, folder, now)?;
        if folder.role == FolderRole::Sent {
            // A second copy may be left. It is loaded again and shows if so.
            tx.execute(
                "UPDATE mail_rest SET state = ?2 WHERE folder = ?1 AND state = ?3",
                params![folder.id, rest::OLD, rest::TWIN],
            )?;
        }
    }
    Ok(changed)
}

/// The mail is not in this folder anymore. What the person wanted with it beyond that stays. Parcel itself may have moved
/// it when the answer got lost. When the person took that back since then, the wish counts also when it is this folder.
fn lose(tx: &Transaction<'_>, id: MailId, folder: &Folder, now: i64) -> Result<()> {
    let (wish, gmail, account): (Option<String>, Option<i64>, String) = tx
        .prepare_cached(
            "SELECT iif(EXISTS (SELECT 1 FROM mail_queue WHERE mail = ?1 AND sent = 1 AND aim <> role), role, nullif(role, ?2)),
                    gmail, account
             FROM mails WHERE id = ?1",
        )?
        .query_row(params![id, folder.role.as_str()], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    done(tx, id)?;
    let set_role = |role: Option<&str>| {
        tx.prepare_cached("UPDATE mails SET role = ?2 WHERE id = ?1")?.execute(params![id, wish.as_deref().or(role)])
    };

    // It may have been found in its new folder before it was missed in the old one. Then the older row stays.
    let newer: Option<(MailId, i64, u32, Option<String>)> = tx
        .prepare_cached(
            "SELECT n.id, n.folder, n.uid, n.role FROM mails m JOIN mails n ON n.key = m.key AND n.account = m.account
             WHERE m.id = ?1 AND n.id > m.id AND n.uid IS NOT NULL
               AND (n.gmail = m.gmail OR n.outgoing = m.outgoing AND n.size = m.size AND n.date = m.date)
             ORDER BY n.id DESC LIMIT 1",
        )?
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
        .optional()?;
    if let Some((newer, place_now, uid, role)) = newer {
        tx.execute(
            "UPDATE mails SET unread = n.unread, starred = n.starred, answered = n.answered, server = n.server
             FROM mails n WHERE mails.id = ?1 AND n.id = ?2",
            params![id, newer],
        )?;
        set_role(role.as_deref())?;
        return place(tx, id, &self::folder(tx, place_now)?, Some(uid), None);
    }

    // Gmail tells in which other folders it is. Out of the inbox means into the archive.
    if let Some(gmail) = gmail {
        let there: Option<(i64, u32)> = tx
            .prepare_cached(
                "SELECT r.folder, r.uid FROM mail_rest r JOIN mail_folders f ON f.id = r.folder
                 WHERE r.gmail = ?1 AND f.account = ?2 AND r.folder <> ?3 AND r.state <> ?4
                   AND NOT EXISTS (SELECT 1 FROM mails WHERE gmail = ?1 AND account = ?2 AND id <> ?5 AND uid IS NOT NULL)
                 ORDER BY f.everything LIMIT 1",
            )?
            .query_row(params![gmail, account, folder.id, rest::DEAD, id], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        if let Some((place_now, uid)) = there {
            let place_now = self::folder(tx, place_now)?;
            set_role(Some(place_now.role.as_str()))?;
            return place(tx, id, &place_now, Some(uid), Some(gmail));
        }
    }

    set_role(None)?;
    tx.prepare_cached("UPDATE mails SET folder = NULL, uid = NULL, lost = ?2 WHERE id = ?1")?.execute(params![id, now])?;
    settle(tx, id)
}

/// Whether the server refuses headers of this folder for now. Mail that is missed may be among them. After a day
/// nobody waits any longer, because a mail that the server can never read must not keep ghosts in the lists.
pub fn waits(tx: &Transaction<'_>, folder: i64, now: i64) -> Result<bool> {
    tx.prepare_cached("SELECT EXISTS (SELECT 1 FROM mail_rest WHERE folder = ?1 AND state IN (?2, ?3) AND since > ?4)")?
        .query_row(params![folder, rest::OLD, rest::NEW, now - DAY], |row| row.get(0))
}

/// Everything in the folder is loaded, so mail that was expected there and did not show up is lost.
pub fn lose_expected(tx: &Transaction<'_>, folder: &Folder, now: i64) -> Result<bool> {
    if waits(tx, folder.id, now)? {
        return Ok(false);
    }
    let missing: Vec<MailId> = tx
        .prepare_cached("SELECT id FROM mails WHERE folder = ?1 AND uid IS NULL")?
        .query_map([folder.id], |row| row.get(0))?
        .collect::<Result<_>>()?;
    for id in &missing {
        lose(tx, *id, folder, now)?;
    }
    Ok(!missing.is_empty())
}

/// Deletes mail that was lost before every folder was looked through and did not turn up.
pub fn sweep(tx: &Transaction<'_>, account: &str, before: i64, now: i64) -> Result<bool> {
    for folder in folders(tx, account)? {
        if waits(tx, folder.id, now)? {
            return Ok(false);
        }
    }
    // Most of it does not show anymore. A mail that the person moved just before still does.
    let shown: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM mails WHERE account = ?1 AND lost IS NOT NULL AND lost < ?2 AND role IS NOT NULL)",
        params![account, before],
        |row| row.get(0),
    )?;
    tx.execute("DELETE FROM mails WHERE account = ?1 AND lost IS NOT NULL AND lost < ?2", params![account, before])?;
    Ok(shown)
}

/// Takes over the flags of the server, without touching what the person changed meanwhile.
pub fn set_flags(tx: &Transaction<'_>, folder: &Folder, heads: &[Head], now: i64) -> Result<bool> {
    let mut changed = false;
    for head in heads {
        let Some(flags) = head.flags else { continue };
        let row: Option<(MailId, i64, i64, bool)> = tx
            .prepare_cached(
                "SELECT id, unread | (starred << 1) | (answered << 2), server, role IS NULL
                 FROM mails WHERE folder = ?1 AND uid = ?2",
            )?
            .query_row(params![folder.id, head.uid], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
            .optional()?;
        match row {
            // Parcel is about to erase it. The mark alone does not do that.
            Some((.., true)) if head.deleted => {}
            Some(_) if head.deleted => {
                changed |= gone(tx, folder, &[head.uid], now)?;
                set_rest(tx, folder.id, head.uid, rest::DEAD, head.gmail.map(|id| id as i64))?;
            }
            Some((id, local, before, _)) if before != flags.bits() => {
                let merged = Flags::from_bits(Flags::merge(local, before, flags.bits()));
                tx.prepare_cached("UPDATE mails SET unread = ?2, starred = ?3, answered = ?4, server = ?5 WHERE id = ?1")?
                    .execute(params![id, merged.unread, merged.starred, merged.answered, flags.bits()])?;
                settle(tx, id)?;
                changed |= merged.bits() != local;
            }
            Some(_) => {}
            None => {
                let (from, to) = if head.deleted { (rest::OLD, rest::DEAD) } else { (rest::DEAD, rest::OLD) };
                tx.prepare_cached("UPDATE mail_rest SET state = ?4 WHERE folder = ?1 AND uid = ?2 AND state = ?3")?
                    .execute(params![folder.id, head.uid, from, to])?;
            }
        }
    }
    Ok(changed)
}

/// The next headers to load.
#[derive(Debug, Clone)]
pub struct Batch {
    pub folder: Folder,
    pub uids: Vec<u32>,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    New,
    /// Among the newest mails of a folder that was never read before.
    Recent,
    Older,
}

/// So many mails of each folder count as recent. They come first and with their first words.
const RECENT: u32 = 300;

/// `settled` when all folders were looked at just now. Before that nobody knows which mails of Gmail are
/// only in the archive. `closed` are folders that the server does not hand out.
pub fn next_batch(tx: &Transaction<'_>, account: &str, settled: bool, closed: &[i64], now: i64) -> Result<Option<Batch>> {
    let mut folders = folders(tx, account)?;
    folders.retain(|folder| !folder.fresh() && !closed.contains(&folder.id) && (settled || !folder.everything));
    let newest = |folder: &Folder, state: i64, limit: u32| -> Result<Vec<u32>> {
        tx.prepare_cached("SELECT uid FROM mail_rest WHERE folder = ?1 AND state = ?2 AND due <= ?4 ORDER BY uid DESC LIMIT ?3")?
            .query_map(params![folder.id, state, limit, now], |row| row.get(0))?
            .collect()
    };
    for folder in &folders {
        let uids = newest(folder, rest::NEW, 50)?;
        if !uids.is_empty() {
            return Ok(Some(Batch { folder: folder.clone(), uids, kind: Kind::New }));
        }
    }
    for folder in &folders {
        let loaded: u32 = tx
            .prepare_cached("SELECT count(*) FROM (SELECT 1 FROM mails WHERE folder = ?1 AND uid IS NOT NULL LIMIT ?2)")?
            .query_row(params![folder.id, RECENT], |row| row.get(0))?;
        let uids = if loaded < RECENT { newest(folder, rest::OLD, 50)? } else { vec![] };
        if !uids.is_empty() {
            return Ok(Some(Batch { folder: folder.clone(), uids, kind: Kind::Recent }));
        }
    }
    for folder in folders {
        let uids = newest(&folder, rest::OLD, 200)?;
        if !uids.is_empty() {
            return Ok(Some(Batch { folder, uids, kind: Kind::Older }));
        }
    }
    Ok(None)
}

/// When the next header is due that waits for its time, or the next copy that has to be deleted.
pub fn next_due(tx: &Transaction<'_>, account: &str, closed: &[i64]) -> Result<Option<i64>> {
    let mut query = tx.prepare_cached(
        "SELECT r.folder, min(r.due) FROM mail_folders f JOIN mail_rest r ON r.folder = f.id
         WHERE f.account = ?1 AND f.validity IS NOT NULL AND r.state IN (?2, ?3, ?4) AND r.due > 0 GROUP BY r.folder",
    )?;
    let due = query.query_map(params![account, rest::OLD, rest::NEW, rest::LEFT], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let due: Vec<(i64, i64)> = due.collect::<Result<_>>()?;
    Ok(due.into_iter().filter(|(folder, _)| !closed.contains(folder)).map(|(_, due)| due).min())
}

/// The server refused these. That may be over soon, so they are asked for again, less and less often.
pub fn put_off(tx: &Transaction<'_>, folder: i64, uids: &[u32], now: i64, pause: i64) -> Result<()> {
    for uid in uids {
        let first = "UPDATE mail_rest SET since = iif(since > 0, since, ?3) WHERE folder = ?1 AND uid = ?2 RETURNING since";
        let since = tx.query_row(first, params![folder, uid, now], |row| row.get(0)).optional()?;
        let Some(since) = since else { continue };
        let due = next_try(since, now, pause);
        tx.execute("UPDATE mail_rest SET due = ?3 WHERE folder = ?1 AND uid = ?2", params![folder, uid, due])?;
    }
    Ok(())
}

/// A mail that the server handed out before.
pub fn readable(tx: &Transaction<'_>, folder: i64) -> Result<Option<u32>> {
    tx.query_row("SELECT max(uid) FROM mails WHERE folder = ?1 AND key <> ' '", [folder], |row| row.get(0))
}

/// The server knows nothing about these.
pub fn skip(tx: &Transaction<'_>, folder: i64, uids: &[u32]) -> Result<()> {
    for uid in uids {
        tx.execute("UPDATE mail_rest SET state = ?3 WHERE folder = ?1 AND uid = ?2", params![folder, uid, rest::DEAD])?;
    }
    Ok(())
}

/// Folder and number of a mail at the server. The number may not be known for a moment.
pub fn place_of(tx: &Transaction<'_>, id: MailId) -> Result<Option<(i64, Option<u32>)>> {
    tx.prepare_cached("SELECT folder, uid FROM mails WHERE id = ?1 AND folder IS NOT NULL")?
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()
}

/// The newest of these numbers that belongs to no mail here, and that is not about to be deleted.
pub fn unclaimed(tx: &Transaction<'_>, folder: i64, uids: &[u32]) -> Result<Option<u32>> {
    let mut taken = tx.prepare_cached(
        "SELECT EXISTS (SELECT 1 FROM mails WHERE folder = ?1 AND uid = ?2)
             OR EXISTS (SELECT 1 FROM mail_rest WHERE folder = ?1 AND uid = ?2 AND state IN (?3, ?4))",
    )?;
    for uid in uids.iter().rev() {
        if !taken.query_row(params![folder, uid, rest::DEAD, rest::LEFT], |row| row.get(0))? {
            return Ok(Some(*uid));
        }
    }
    Ok(None)
}

/// Mails with one of these keys that are in another folder as far as Parcel knows, as folder and number.
/// If they left it, the mail was only moved.
pub fn same_elsewhere(tx: &Transaction<'_>, account: &str, folder: i64, keys: &[String]) -> Result<Vec<(i64, u32)>> {
    let mut found = vec![];
    let mut query = tx.prepare_cached(
        "SELECT folder, uid FROM mails WHERE key = ?1 AND account = ?2 AND folder <> ?3 AND uid IS NOT NULL LIMIT 5",
    )?;
    for key in keys {
        for row in query.query_map(params![key, account, folder], |row| Ok((row.get(0)?, row.get(1)?)))? {
            found.push(row?);
        }
    }
    Ok(found)
}

/// The Message-ID, or something else that stays the same when a mail moves.
pub fn key(head: &Head, envelope: &Envelope) -> String {
    match envelope.message_id.as_deref().map(str::trim).filter(|id| !id.is_empty()) {
        Some(id) => id.into(),
        None => {
            let print = format!("{:?} {} {} {}", envelope.date, envelope.from.address, envelope.subject, head.size);
            format!(" {:x}", hash(&print))
        }
    }
}

pub fn message_id(key: &str) -> Option<&str> {
    (!key.starts_with(' ')).then_some(key)
}

pub fn hash(text: &str) -> i64 {
    let digest = Sha256::digest(text.as_bytes());
    i64::from_be_bytes(digest[..8].try_into().expect("a digest has 32 bytes"))
}

/// Deletes everything of a mailbox, a piece at a time so that lists of other mailboxes stay quick.
/// Answers false when nothing is left.
pub fn forget(tx: &Transaction<'_>, account: &str) -> Result<bool> {
    let mails = tx.execute("DELETE FROM mails WHERE id IN (SELECT id FROM mails WHERE account = ?1 LIMIT 2000)", [account])?;
    if mails > 0 {
        return Ok(true);
    }
    for table in ["mail_folders", "mail_people", "mail_boxes"] {
        tx.execute(&format!("DELETE FROM {table} WHERE account = ?1"), [account])?;
    }
    Ok(false)
}
