//! Changes that the server does not know yet.
//!
//! The queue only says which mails differ from the server, in the order of the changes. What has to happen
//! follows from the mail itself when its turn comes. So a move that was taken back before it was sent
//! leaves nothing to do, and one that was taken back later is simply moved back.

use parcel_model::{FolderRole, MailId};
use rusqlite::{OptionalExtension, Result, Transaction, params};

use super::store::{self, Folder, rest};
use super::wire::Flags;

/// After so many refusals the change is undone here.
const TRIES: i64 = 3;
/// How many mails go into one command.
const GROUP: usize = 200;

/// Puts a mail into the queue when the server has something else, and takes it out when it does not.
pub fn settle(tx: &Transaction<'_>, id: MailId) -> Result<()> {
    let open: bool = tx
        .prepare_cached(
            "SELECT m.lost IS NULL AND (m.folder IS NULL OR m.role IS NULL OR m.role <> f.role
                                        OR m.server <> (m.unread | (m.starred << 1) | (m.answered << 2)))
             FROM mails m LEFT JOIN mail_folders f ON f.id = m.folder WHERE m.id = ?1",
        )?
        .query_row([id], |row| row.get(0))?;
    if open {
        tx.prepare_cached("INSERT OR IGNORE INTO mail_queue (mail, account) SELECT id, account FROM mails WHERE id = ?1")?
            .execute([id])?;
    } else {
        tx.prepare_cached("DELETE FROM mail_queue WHERE mail = ?1")?.execute([id])?;
    }
    Ok(())
}

/// What the server has to do next.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// A mail that is only here.
    Upload {
        /// None when it was erased meanwhile. Then it only matters whether an interrupted upload worked.
        to: Option<FolderRole>,
    },
    Flag {
        folder: i64,
        from: Flags,
        to: Flags,
    },
    Move {
        folder: i64,
        to: FolderRole,
    },
    Erase {
        folder: i64,
    },
}

#[derive(Debug, Clone)]
pub struct Job {
    pub mail: MailId,
    pub uid: u32,
    pub key: String,
    /// How often the server refused this.
    pub tries: i64,
    /// It had to wait before.
    pub waited: bool,
}

/// One command for a group of mails.
#[derive(Debug, Clone)]
pub struct Step {
    pub action: Action,
    pub jobs: Vec<Job>,
    /// The connection was lost while this was sent before, so it may have worked.
    pub again: bool,
}

/// The next thing to tell the server, with all mails that need the same. They count as sent from here on.
pub fn next(tx: &Transaction<'_>, account: &str, gmail: bool, now: i64) -> Result<Option<Step>> {
    let mut query = tx.prepare_cached(
        "SELECT q.mail, q.tries, q.sent, m.role, m.folder, m.uid, m.key, m.server,
                m.unread | (m.starred << 1) | (m.answered << 2), f.role, q.due
         FROM mail_queue q JOIN mails m ON m.id = q.mail LEFT JOIN mail_folders f ON f.id = m.folder
         WHERE q.account = ?1 AND q.due <= ?2 AND (m.uid IS NOT NULL OR m.folder IS NULL)
         ORDER BY q.seq LIMIT 1000",
    )?;
    let mut rows = query.query(params![account, now])?;
    let mut step: Option<Step> = None;
    while let Some(row) = rows.next()? {
        let sent: bool = row.get(2)?;
        let role = |column: usize| -> Result<Option<FolderRole>> {
            Ok(row.get::<_, Option<String>>(column)?.as_deref().and_then(FolderRole::parse))
        };
        let (want, have) = (role(3)?, role(9)?);
        let (from, to) = (Flags::from_bits(row.get(7)?), Flags::from_bits(row.get(8)?));
        let action = match (row.get::<_, Option<i64>>(4)?, want) {
            (None, to) => Action::Upload { to },
            // Gmail only deletes what is in the bin or in spam. Everywhere else it takes away a label.
            (Some(folder), None) if gmail && !matches!(have, Some(FolderRole::Bin | FolderRole::Spam)) => {
                Action::Move { folder, to: FolderRole::Bin }
            }
            (Some(folder), None) => Action::Erase { folder },
            (Some(folder), Some(_)) if from != to => Action::Flag { folder, from, to },
            (Some(folder), Some(to)) => Action::Move { folder, to },
        };
        let job = Job {
            mail: row.get(0)?,
            uid: row.get::<_, Option<u32>>(5)?.unwrap_or_default(),
            key: row.get(6)?,
            tries: row.get(1)?,
            waited: row.get::<_, i64>(10)? > 0,
        };
        match &mut step {
            None => {
                // One mail can spoil a whole group. After a refusal each one goes alone.
                let alone = job.tries > 0 || matches!(action, Action::Upload { .. });
                step = Some(Step { action, jobs: vec![job], again: sent });
                if alone {
                    break;
                }
            }
            Some(step) if step.action == action && step.again == sent && job.tries == 0 => {
                step.jobs.push(job);
                if step.jobs.len() == GROUP {
                    break;
                }
            }
            Some(_) => {}
        }
    }
    for job in step.iter().flat_map(|step| &step.jobs) {
        tx.prepare_cached("UPDATE mail_queue SET sent = 1 WHERE mail = ?1")?.execute([job.mail])?;
    }
    Ok(step)
}

/// When the next change is due that waits for its time.
pub fn next_due(tx: &Transaction<'_>, account: &str) -> Result<Option<i64>> {
    tx.query_row("SELECT min(due) FROM mail_queue WHERE account = ?1 AND due > 0", [account], |row| row.get(0))
}

/// The server did it. What the person changed since then stays in the queue as a new change.
pub fn done(tx: &Transaction<'_>, id: MailId) -> Result<()> {
    tx.prepare_cached("UPDATE mail_queue SET sent = 0, tries = 0, due = 0 WHERE mail = ?1")?.execute([id])?;
    Ok(())
}

pub fn flagged(tx: &Transaction<'_>, id: MailId, now: Flags) -> Result<()> {
    done(tx, id)?;
    if tx.prepare_cached("UPDATE mails SET server = ?2 WHERE id = ?1")?.execute(params![id, now.bits()])? > 0 {
        settle(tx, id)?;
    }
    Ok(())
}

/// The mails are deleted. Without `for_good` the server keeps them, only marked.
pub fn erased(tx: &Transaction<'_>, folder: &Folder, jobs: &[Job], for_good: bool) -> Result<()> {
    for job in jobs {
        let gmail: Option<Option<i64>> = tx
            .prepare_cached("DELETE FROM mails WHERE id = ?1 RETURNING gmail")?
            .query_row([job.mail], |row| row.get(0))
            .optional()?;
        if let Some(Some(gmail)) = gmail {
            store::show_twin(tx, folder.id, gmail)?;
        }
        if !for_good {
            tx.prepare_cached("INSERT OR REPLACE INTO mail_rest (folder, uid, state) VALUES (?1, ?2, ?3)")?.execute(params![
                folder.id,
                job.uid,
                rest::DEAD
            ])?;
        }
    }
    Ok(())
}

/// Tries again later without counting it as a refusal.
pub fn postpone(tx: &Transaction<'_>, id: MailId, due: i64) -> Result<()> {
    tx.execute("UPDATE mail_queue SET sent = 0, due = ?2 WHERE mail = ?1", params![id, due])?;
    Ok(())
}

/// The server said no. Tries again after a pause, and gives up after a few times. Then the mail is as it
/// is at the server. Answers whether something in the lists changed.
pub fn refused(tx: &Transaction<'_>, jobs: &[Job], now: i64, pause: i64) -> Result<bool> {
    let mut undone = false;
    for job in jobs {
        let tries = job.tries + 1;
        if tries < TRIES {
            tx.execute(
                "UPDATE mail_queue SET sent = 0, tries = ?2, due = ?3 WHERE mail = ?1",
                params![job.mail, tries, now + pause * job.tries],
            )?;
            continue;
        }
        undone = true;
        tx.execute("DELETE FROM mail_queue WHERE mail = ?1", [job.mail])?;
        // Mail that could not be uploaded stays here, it must not get lost.
        tx.execute(
            "UPDATE mails SET role = f.role, unread = server & 1, starred = (server >> 1) & 1, answered = (server >> 2) & 1
             FROM mail_folders f WHERE f.id = mails.folder AND mails.id = ?1",
            [job.mail],
        )?;
    }
    Ok(undone)
}

/// Copies that moves left behind in the old folder.
pub fn leftovers(tx: &Transaction<'_>, account: &str) -> Result<Option<(Folder, Vec<u32>)>> {
    for folder in store::folders(tx, account)? {
        let uids: Vec<u32> = tx
            .prepare_cached("SELECT uid FROM mail_rest WHERE folder = ?1 AND state = ?2 LIMIT 500")?
            .query_map(params![folder.id, rest::LEFT], |row| row.get(0))?
            .collect::<Result<_>>()?;
        if !uids.is_empty() {
            return Ok(Some((folder, uids)));
        }
    }
    Ok(None)
}

/// The server deleted them, or only marked them when it cannot delete single mails.
pub fn cleaned(tx: &Transaction<'_>, folder: &Folder, uids: &[u32], for_good: bool) -> Result<()> {
    for uid in uids {
        if for_good {
            tx.execute("DELETE FROM mail_rest WHERE folder = ?1 AND uid = ?2", params![folder.id, uid])?;
        } else {
            tx.execute("UPDATE mail_rest SET state = ?3 WHERE folder = ?1 AND uid = ?2", params![folder.id, uid, rest::DEAD])?;
        }
    }
    Ok(())
}
