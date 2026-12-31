//! Changes that the server does not know yet.
//!
//! The queue only says which mails differ from the server, in the order of the changes. What has to happen
//! follows from the mail itself when its turn comes. So a move that was taken back before it was sent
//! leaves nothing to do, and one that was taken back later is simply moved back. When it was taken back
//! while nobody knew whether it had worked, the server is asked first.

use parcel_model::{FolderRole, MailId};
use rusqlite::{OptionalExtension, Result, Transaction, params};

use super::store::{self, Folder, rest};
use super::wire::Flags;

/// After so many refusals the change is undone here.
const TRIES: i64 = 3;
/// The same after so much time in which the server was only in trouble.
const PATIENCE: i64 = 24 * HOUR;
const HOUR: i64 = 3_600_000;
/// How many mails go into one command.
const GROUP: usize = 200;

/// Puts a mail into the queue when the server has something else, and takes it out when it does not. It stays as long
/// as nobody knows what the last command did, see [`Action::Check`].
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
        tx.prepare_cached("DELETE FROM mail_queue WHERE mail = ?1 AND sent = 0")?.execute([id])?;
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
    /// The person took a change back before its answer came, and the connection was lost. The mail is where it should be,
    /// unless that change worked after all.
    Check {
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
    /// Since when the server is in trouble with it, or 0.
    pub since: i64,
    /// The time that it had to wait for, or 0.
    pub due: i64,
}

/// One command for a group of mails.
#[derive(Debug, Clone)]
pub struct Step {
    pub action: Action,
    pub jobs: Vec<Job>,
    /// The connection was lost while this was sent before, so it may have worked.
    pub again: bool,
}

/// The next thing to tell the server, with all mails that need the same. They count as sent from here on, only an
/// upload does not before it begins. After one that never began nobody has to look for it, and take the draft that
/// another program saved with the same Message-ID for it.
pub fn next(tx: &Transaction<'_>, account: &str, gmail: bool, now: i64) -> Result<Option<Step>> {
    let mut query = tx.prepare_cached(
        "SELECT q.mail, q.tries, q.sent, m.role, m.folder, m.uid, m.key, m.server,
                m.unread | (m.starred << 1) | (m.answered << 2), f.role, q.due, q.since, q.aim IS NOT NULL, q.marks
         FROM mail_queue q JOIN mails m ON m.id = q.mail LEFT JOIN mail_folders f ON f.id = m.folder
         WHERE q.account = ?1 AND q.due <= ?2 AND (m.uid IS NOT NULL OR m.folder IS NULL)
         ORDER BY q.due, q.seq LIMIT 1000",
    )?;
    let mut rows = query.query(params![account, now])?;
    let mut step: Option<Step> = None;
    let mut idle: Vec<MailId> = vec![];
    while let Some(row) = rows.next()? {
        let sent: bool = row.get(2)?;
        let role = |column: usize| -> Result<Option<FolderRole>> {
            Ok(row.get::<_, Option<String>>(column)?.as_deref().and_then(FolderRole::parse))
        };
        let (want, have) = (role(3)?, role(9)?);
        let (from, to) = (Flags::from_bits(row.get(7)?), Flags::from_bits(row.get(8)?));
        // A command that is repeated does no harm. Only what the person took back meanwhile has to be looked at first.
        let unmarked = row.get::<_, i64>(13)? & !(from.bits() ^ to.bits()) != 0;
        let unmoved = want == have && (from == to || row.get(12)?);
        let action = match (row.get::<_, Option<i64>>(4)?, want) {
            (None, to) => Action::Upload { to },
            (Some(folder), Some(_)) if sent && (unmarked || unmoved) => Action::Check { folder },
            // Gmail only deletes what is in the bin or in spam. Everywhere else it takes away a label.
            (Some(folder), None) if gmail && !matches!(have, Some(FolderRole::Bin | FolderRole::Spam)) => {
                Action::Move { folder, to: FolderRole::Bin }
            }
            (Some(folder), None) => Action::Erase { folder },
            (Some(folder), Some(_)) if from != to => Action::Flag { folder, from, to },
            // The server refused a change that the person took back meanwhile.
            (Some(_), Some(_)) if want == have => {
                idle.push(row.get(0)?);
                continue;
            }
            (Some(folder), Some(to)) => Action::Move { folder, to },
        };
        let job = Job {
            mail: row.get(0)?,
            uid: row.get::<_, Option<u32>>(5)?.unwrap_or_default(),
            key: row.get(6)?,
            tries: row.get(1)?,
            // Only the time in which the server was asked counts, not the one in which the computer slept or Parcel was closed.
            since: match row.get(11)? {
                0 => 0,
                since => since + (now - row.get::<_, i64>(10)?).max(0),
            },
            due: row.get(10)?,
        };
        // One mail can spoil a whole group. After a refusal each one goes alone.
        let refused = job.tries > 0 || job.since > 0;
        match &mut step {
            None => {
                let alone = refused || matches!(action, Action::Upload { .. });
                step = Some(Step { action, jobs: vec![job], again: sent });
                if alone {
                    break;
                }
            }
            Some(step) if step.action == action && step.again == sent && !refused => {
                step.jobs.push(job);
                if step.jobs.len() == GROUP {
                    break;
                }
            }
            Some(_) => {}
        }
    }
    for id in idle {
        settle(tx, id)?;
    }
    if let Some(Step { action, jobs, .. }) = &step {
        let (aim, marks) = match action {
            Action::Upload { .. } => return Ok(step),
            Action::Move { to, .. } => (Some(to.as_str()), 0),
            Action::Flag { from, to, .. } => (None, from.bits() ^ to.bits()),
            Action::Erase { .. } | Action::Check { .. } => (None, 0),
        };
        // What was on its way before still counts, because nobody knows what became of it.
        let mut send = tx.prepare_cached(
            "UPDATE mail_queue SET aim = CASE WHEN sent = 0 OR aim IS NULL THEN ?2 WHEN aim <> ?2 THEN '' ELSE aim END,
                                   marks = iif(sent = 1, marks, 0) | ?3, sent = 1 WHERE mail = ?1",
        )?;
        for job in jobs {
            send.execute(params![job.mail, aim, marks])?;
        }
    }
    Ok(step)
}

/// When the next change is due that waits for its time.
pub fn next_due(tx: &Transaction<'_>, account: &str) -> Result<Option<i64>> {
    tx.query_row(
        "SELECT min(q.due) FROM mail_queue q JOIN mails m ON m.id = q.mail
         WHERE q.account = ?1 AND q.due > 0 AND (m.uid IS NOT NULL OR m.folder IS NULL)",
        [account],
        |row| row.get(0),
    )
}

/// The server did it. What the person changed since then stays in the queue as a new change.
pub fn done(tx: &Transaction<'_>, id: MailId) -> Result<()> {
    tx.prepare_cached("UPDATE mail_queue SET sent = 0, tries = 0, since = 0, due = 0 WHERE mail = ?1")?.execute([id])?;
    Ok(())
}

pub fn flagged(tx: &Transaction<'_>, id: MailId, now: Flags) -> Result<()> {
    done(tx, id)?;
    if tx.prepare_cached("UPDATE mails SET server = ?2 WHERE id = ?1")?.execute(params![id, now.bits()])? > 0 {
        settle(tx, id)?;
    }
    Ok(())
}

/// The marks that a mail has at the server after a command that may have worked. What that command was about stays as the
/// person wants it, and everything else comes from the server. Answers whether that changed something here.
pub fn checked(tx: &Transaction<'_>, id: MailId, now: Flags) -> Result<bool> {
    let (local, before, marks): (i64, i64, i64) = tx
        .prepare_cached(
            "SELECT m.unread | (m.starred << 1) | (m.answered << 2), m.server, q.marks
             FROM mails m JOIN mail_queue q ON q.mail = m.id WHERE m.id = ?1",
        )?
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    let merged = Flags::from_bits(Flags::merge(local, before, now.bits()) & !marks | local & marks);
    tx.prepare_cached("UPDATE mails SET unread = ?2, starred = ?3, answered = ?4 WHERE id = ?1")?.execute(params![
        id,
        merged.unread,
        merged.starred,
        merged.answered
    ])?;
    flagged(tx, id, now)?;
    Ok(merged.bits() != local)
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

/// The command is on its way, or nobody knows whether the server carried it out.
pub fn unsure(tx: &Transaction<'_>, id: MailId) -> Result<()> {
    tx.prepare_cached("UPDATE mail_queue SET sent = 1 WHERE mail = ?1")?.execute([id])?;
    Ok(())
}

/// When to try again what does not work since that time. The longer it takes, the longer are the pauses.
pub fn next_try(since: i64, now: i64, pause: i64) -> i64 {
    now + (now - since).min(HOUR).max(pause)
}

/// Everything that waits because the server was in trouble gets its turn now.
pub fn hurry(tx: &Transaction<'_>, account: &str, now: i64) -> Result<()> {
    tx.execute("UPDATE mail_queue SET due = min(due, ?2) WHERE account = ?1 AND since > 0", params![account, now])?;
    tx.execute(
        "UPDATE mail_rest SET due = 0 WHERE due > 0 AND folder IN (SELECT id FROM mail_folders WHERE account = ?1)",
        [account],
    )?;
    Ok(())
}

/// The server said no, or `for_now` that it is in trouble. Tries again after a pause, and gives up after a few
/// times. Then the mail is as it is at the server. Answers with the mails that were given up.
pub fn refused(tx: &Transaction<'_>, jobs: &[Job], for_now: bool, now: i64, pause: i64) -> Result<Vec<MailId>> {
    let mut undone = vec![];
    for job in jobs {
        let since = if job.since > 0 { job.since } else { now };
        if for_now && now - since < PATIENCE {
            tx.execute(
                "UPDATE mail_queue SET sent = 0, since = ?2, due = ?3 WHERE mail = ?1",
                params![job.mail, since, next_try(since, now, pause)],
            )?;
            continue;
        }
        let tries = job.tries + 1;
        if !for_now && tries < TRIES {
            tx.execute(
                "UPDATE mail_queue SET sent = 0, tries = ?2, due = ?3 WHERE mail = ?1",
                params![job.mail, tries, now + pause * job.tries],
            )?;
            continue;
        }
        undone.push(job.mail);
        tx.execute("DELETE FROM mail_queue WHERE mail = ?1", [job.mail])?;
        // It was never loaded, see `changes::empty`. Now its header has to come after all.
        let unknown = tx
            .query_row("DELETE FROM mails WHERE id = ?1 AND key = ' ' RETURNING folder", [job.mail], |row| row.get::<_, i64>(0))
            .optional()?;
        if let Some(folder) = unknown {
            tx.execute(
                "INSERT OR REPLACE INTO mail_rest (folder, uid, state) VALUES (?1, ?2, ?3)",
                params![folder, job.uid, rest::OLD],
            )?;
            continue;
        }
        // Mail that could not be uploaded stays here, it must not get lost.
        tx.execute(
            "UPDATE mails SET role = f.role, unread = server & 1, starred = (server >> 1) & 1, answered = (server >> 2) & 1
             FROM mail_folders f WHERE f.id = mails.folder AND mails.id = ?1",
            [job.mail],
        )?;
    }
    Ok(undone)
}

/// The server is in trouble with everything in the folder of this mail, so the others do not have to ask as well.
/// They come first the next time, in case it only was about the ones that did.
pub fn put_off(tx: &Transaction<'_>, id: MailId, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE mail_queue SET due = (SELECT due - 1 FROM mail_queue WHERE mail = ?1)
         WHERE since > 0 AND tries = 0 AND due <= ?2
           AND mail IN (SELECT o.id FROM mails m JOIN mails o ON o.folder = m.folder WHERE m.id = ?1)",
        params![id, now],
    )?;
    Ok(())
}

/// Copies that moves left behind in the old folder.
pub fn leftovers(tx: &Transaction<'_>, account: &str, now: i64) -> Result<Option<(Folder, Vec<u32>)>> {
    for folder in store::folders(tx, account)? {
        let uids: Vec<u32> = tx
            .prepare_cached("SELECT uid FROM mail_rest WHERE folder = ?1 AND state = ?2 AND due <= ?3 LIMIT 500")?
            .query_map(params![folder.id, rest::LEFT, now], |row| row.get(0))?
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
