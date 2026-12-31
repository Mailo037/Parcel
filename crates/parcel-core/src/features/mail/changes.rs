//! What a person does with mail. Everything shows at once and is in the queue for the server afterwards.

use std::collections::BTreeSet;

use parcel_model::{AccountId, FolderRole, MailId, MarkMail, View};
use rusqlite::{OptionalExtension, Result, Transaction, params, params_from_iter};

use super::content::Envelope;
use super::lists::filter;
use super::queue::settle;
use super::store::{NewMail, insert};
use super::wire::Flags;

/// The mailboxes in which something changed.
pub type Touched = BTreeSet<AccountId>;

/// Mailbox and folder of a mail that shows somewhere.
fn shown(tx: &Transaction<'_>, id: MailId) -> Result<Option<(AccountId, FolderRole)>> {
    tx.prepare_cached("SELECT account, role FROM mails WHERE id = ?1 AND role IS NOT NULL")?
        .query_row([id], |row| Ok((row.get(0)?, row.get::<_, String>(1)?)))
        .optional()
        .map(|found| found.and_then(|(account, role)| Some((account, FolderRole::parse(&role)?))))
}

/// Whether none of these mails exists anymore. Then the person has to hear that nothing happened.
pub fn all_gone(tx: &Transaction<'_>, ids: &[MailId]) -> Result<bool> {
    for id in ids {
        if shown(tx, *id)?.is_some() {
            return Ok(false);
        }
    }
    Ok(!ids.is_empty())
}

pub fn mark(tx: &Transaction<'_>, change: &MarkMail) -> Result<Touched> {
    let mut touched = Touched::new();
    for id in &change.ids {
        // Mail that is gone in the meantime needs no mark.
        let Some((account, _)) = shown(tx, *id)? else { continue };
        tx.prepare_cached("UPDATE mails SET unread = coalesce(?2, unread), starred = coalesce(?3, starred) WHERE id = ?1")?
            .execute(params![id, change.unread, change.starred])?;
        settle(tx, *id)?;
        touched.insert(account);
    }
    Ok(touched)
}

pub fn mark_answered(tx: &Transaction<'_>, id: MailId) -> Result<Touched> {
    let Some((account, _)) = shown(tx, id)? else { return Ok(Touched::new()) };
    tx.execute("UPDATE mails SET answered = 1 WHERE id = ?1", [id])?;
    settle(tx, id)?;
    Ok([account].into())
}

pub fn shift(tx: &Transaction<'_>, ids: &[MailId], to: FolderRole) -> Result<Touched> {
    let mut touched = Touched::new();
    for id in ids {
        let Some((account, _)) = shown(tx, *id)? else { continue };
        // A mail that waits is done with it, also when it stays in its folder.
        let moved = "UPDATE mails SET role = ?2, snoozed = NULL WHERE id = ?1 AND (role <> ?2 OR snoozed IS NOT NULL)";
        if tx.prepare_cached(moved)?.execute(params![id, to.as_str()])? == 0 {
            continue;
        }
        settle(tx, *id)?;
        touched.insert(account);
    }
    Ok(touched)
}

/// Erases for good. The caller made sure that this is allowed.
pub fn erase(tx: &Transaction<'_>, ids: &[MailId]) -> Result<Touched> {
    let mut touched = Touched::new();
    for id in ids {
        let Some((account, _)) = shown(tx, *id)? else { continue };
        // A mail that never left this computer is simply gone, unless it is on its way right now.
        let only_here = "SELECT folder IS NULL AND NOT EXISTS (SELECT 1 FROM mail_queue WHERE mail = ?1 AND sent = 1)
                         FROM mails WHERE id = ?1";
        if tx.prepare_cached(only_here)?.query_row([id], |row| row.get(0))? {
            tx.prepare_cached("DELETE FROM mails WHERE id = ?1")?.execute([id])?;
        } else {
            tx.prepare_cached("UPDATE mails SET role = NULL WHERE id = ?1")?.execute([id])?;
            settle(tx, *id)?;
        }
        touched.insert(account);
    }
    Ok(touched)
}

/// Erases an older version of a draft.
pub fn erase_draft(tx: &Transaction<'_>, id: MailId) -> Result<Touched> {
    match shown(tx, id)? {
        Some((_, FolderRole::Drafts)) => erase(tx, &[id]),
        _ => Ok(Touched::new()),
    }
}

/// The mails of these that are not in the bin or in spam.
pub fn not_erasable(tx: &Transaction<'_>, ids: &[MailId]) -> Result<usize> {
    let mut count = 0;
    for id in ids {
        if let Some((_, role)) = shown(tx, *id)? {
            count += usize::from(!matches!(role, FolderRole::Bin | FolderRole::Spam));
        }
    }
    Ok(count)
}

pub fn read_all(tx: &Transaction<'_>, view: View, account: Option<&AccountId>) -> Result<(Vec<MailId>, Touched)> {
    let (filter, values) = filter(view, account, true);
    let ids: Vec<MailId> = tx
        .prepare_cached(&format!("SELECT m.id FROM mails m WHERE {filter}"))?
        .query_map(params_from_iter(values), |row| row.get(0))?
        .collect::<Result<_>>()?;
    let touched = mark(tx, &MarkMail { ids: ids.clone(), unread: Some(false), starred: None })?;
    Ok((ids, touched))
}

/// Erases everything in the bin or in spam, also what was not loaded yet.
pub fn empty(tx: &Transaction<'_>, view: View, account: Option<&AccountId>) -> Result<Touched> {
    let (filter, values) = filter(view, account, false);
    let ids: Vec<MailId> = tx
        .prepare_cached(&format!("SELECT m.id FROM mails m WHERE {filter}"))?
        .query_map(params_from_iter(values), |row| row.get(0))?
        .collect::<Result<_>>()?;
    let mut touched = erase(tx, &ids)?;
    let role = if view == View::Bin { FolderRole::Bin } else { FolderRole::Spam };
    let folders: Vec<(i64, AccountId)> = tx
        .prepare_cached("SELECT id, account FROM mail_folders WHERE role = ?1 AND (?2 IS NULL OR account = ?2)")?
        .query_map(params![role.as_str(), account], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_>>()?;
    for (folder, account) in folders {
        let hidden: Vec<u32> = tx
            .prepare_cached("SELECT uid FROM mail_rest WHERE folder = ?1 AND state < 2")?
            .query_map([folder], |row| row.get(0))?
            .collect::<Result<_>>()?;
        for uid in hidden {
            let row = NewMail {
                account: &account,
                address: "",
                role,
                flags: Flags::default(),
                place: Some((folder, uid)),
                key: " ",
                gmail: None,
                date: 0,
                outgoing: false,
                peeked: true,
                size: 0,
            };
            let id = insert(tx, &row, &Envelope::default())?;
            tx.execute("DELETE FROM mail_rest WHERE folder = ?1 AND uid = ?2", params![folder, uid])?;
            tx.execute("UPDATE mails SET role = NULL WHERE id = ?1", [id])?;
            settle(tx, id)?;
        }
        touched.insert(account);
    }
    Ok(touched)
}
