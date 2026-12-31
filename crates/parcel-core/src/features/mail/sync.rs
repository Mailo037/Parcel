//! Brings what is new at the server into the lists.
//!
//! A look at a folder only notes the numbers of new mail in `mail_rest`. Their headers are loaded
//! afterwards in small groups, the newest first, so that a big mailbox is usable at once and an
//! interrupted download goes on where it was.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use parcel_model::{AccountState, ApiError, ApiResult, Event, FolderRole, MailId};
use rusqlite::params;
use tokio::task::spawn_blocking;
use tokio::time::Instant;

use super::keeper::now;
use super::mailbox::{At, Worker};
use super::store::{self, Batch, Fetched, Folder, Kind};
use super::wire::{self, Head, Which};
use super::{content, folders, load, queue, search};

/// Without CONDSTORE the flags of so many of the newest mails are compared at every look, and of all
/// others once a day.
const WINDOW: u32 = 300;
const DAY: i64 = 86_400_000;
/// How many numbers go into one question about a whole folder.
const SLICE: u32 = 2000;

impl Worker<'_> {
    /// Asks for the folders and what they are for.
    pub async fn find_folders(&mut self) -> ApiResult<Vec<folders::Listed>> {
        let listed = wire::list(&mut self.session).await?;
        let mut found = folders::assign(&listed, self.can.gmail);
        for old in self.folders().await? {
            if found.iter().any(|new| new.role == old.role) {
                continue;
            }
            // All its mail would go. Better ask twice.
            self.open = None;
            if wire::open(&mut self.session, &old.name, self.can).await?.map_or_else(|refusal| refusal.for_now, |_| true) {
                found.push(folders::Found { role: old.role, name: old.name, all: old.everything });
            }
        }
        let account = self.account.clone();
        self.shared.db(move |tx| store::set_folders(tx, &account, &found, now())).await?;
        // The ones with a new name are read again before anybody waits for a mail in there.
        let fresh = self.folders().await?.into_iter().filter(Folder::fresh).map(|folder| folder.id);
        let fresh: Vec<i64> = fresh.filter(|id| !self.round.contains(id) && !self.closed.contains(id)).collect();
        self.round.extend(fresh);
        Ok(listed)
    }

    pub async fn start_round(&mut self) -> ApiResult<()> {
        let mut folders = self.folders().await?;
        if folders.iter().any(|folder| folder.fresh() && !self.closed.contains(&folder.id)) {
            self.set_state(AccountState::Syncing).await;
        }
        if self.closed.is_empty() {
            self.trouble.reset();
        }
        // Gmail's folder with everything goes first. Whatever is new there and not in the other folders,
        // which are looked at later, really is only in the archive.
        folders.sort_by_key(|folder| !(folder.everything && !folder.fresh()));
        self.round = folders.iter().map(|folder| folder.id).collect();
        self.round_started = now();
        self.next_round = Instant::now() + self.shared.pace.round;
        Ok(())
    }

    /// Looks at the next folder. Answers false when there is nothing to look at.
    pub async fn look(&mut self) -> ApiResult<bool> {
        if self.todo.look {
            self.todo.look = false;
            let inbox = self.folders().await?.into_iter().find(|folder| folder.role == FolderRole::Inbox);
            let inbox = inbox.ok_or_else(|| ApiError::internal("no inbox"))?;
            self.look_at(inbox.id).await?;
            if !self.todo.lookers.is_empty() {
                for looker in self.todo.lookers.drain(..) {
                    let _ = looker.send(Ok(()));
                }
                // Somebody wants to know, so the other folders follow, and what had to wait.
                let account = self.account.clone();
                self.shared.db(move |tx| queue::hurry(tx, &account, now())).await?;
                self.start_round().await?;
            }
            return Ok(true);
        }
        if let Some(id) = self.round.pop_front() {
            self.look_at(id).await?;
            return Ok(true);
        }
        if Instant::now() >= self.next_round {
            self.start_round().await?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Compares a folder with the server. New mail in the inbox is in the list afterwards.
    pub async fn look_at(&mut self, id: i64) -> ApiResult<()> {
        let mut folder = self.folder(id).await?;
        self.next_look = Instant::now() + self.shared.pace.poll;
        let Some(opened) = self.open_folder(&folder).await? else { return Ok(()) };
        if folder.validity != Some(opened.validity) {
            // Also when the first reading was interrupted, because nobody knows which numbers it saw.
            self.shared.db(move |tx| store::reset(tx, id)).await?;
            folder = self.folder(id).await?;
        }
        let first = folder.fresh();
        let mut changed = false;

        if first && !folder.everything && opened.exists > 0 {
            // Something to see before the whole folder is counted.
            let newest = Which::Last(opened.exists.saturating_sub(49).max(1));
            if let Ok(heads) = wire::heads(&mut self.session, &newest, Some(wire::START), self.can).await? {
                self.add(&folder, heads, true, false).await?;
            }
        }
        let mut next_uid = opened.next_uid.unwrap_or(1).max(folder.next_uid);
        if opened.exists > 0 && opened.next_uid.is_none_or(|next| next > folder.next_uid) {
            let found = wire::uids(&mut self.session, folder.next_uid, self.can).await?;
            for slice in found.chunks(5000) {
                let (account, folder, slice) = (self.account.clone(), folder.clone(), slice.to_vec());
                changed |= self.shared.db(move |tx| store::note(tx, &account, &folder, &slice, !first)).await?;
            }
            next_uid = found.iter().map(|(uid, _)| uid.saturating_add(1)).max().unwrap_or(1).max(next_uid);
        }
        self.shared
            .db(move |tx| {
                store::finish_reading(tx, id, opened.validity, next_uid)?;
                if first {
                    store::set_modseq(tx, id, opened.modseq)?;
                    set_checked(tx, id, now())?;
                }
                Ok(())
            })
            .await?;
        self.open = Some(id);
        self.untidy = true;

        if !first {
            changed |= self.look_at_flags(&folder, opened.modseq).await?;
        }
        let known = self.shared.db(move |tx| store::known(tx, id)).await?;
        if known != opened.exists && self.compare(&folder, opened.exists, next_uid).await? {
            changed = true;
            if folder.role == FolderRole::Inbox {
                // What left the inbox is probably in another folder now.
                self.next_round = Instant::now();
            }
        }
        if changed {
            self.shared.changed(self.account).await;
        }
        if folder.role == FolderRole::Inbox {
            while let Some(mut batch) = self.next_batch().await?
                && batch.kind == Kind::New
                && batch.folder.id == id
            {
                // The newest ones come first. That does not make the others old.
                batch.folder.newest = folder.newest;
                if !self.load_batch(batch).await? {
                    break;
                }
            }
            self.inbox_is_watched();
        }
        Ok(())
    }

    async fn next_batch(&mut self) -> ApiResult<Option<Batch>> {
        let (account, settled, closed) = (self.account.clone(), self.round.is_empty(), self.closed.clone());
        self.shared.db(move |tx| store::next_batch(tx, &account, settled, &closed, now())).await
    }

    /// Takes over flags that somebody changed elsewhere.
    async fn look_at_flags(&mut self, folder: &Folder, modseq: Option<u64>) -> ApiResult<bool> {
        let id = folder.id;
        let heads = match (folder.modseq, modseq) {
            (Some(before), Some(after)) if after <= before => return Ok(false),
            (Some(before), Some(_)) => wire::flags(&mut self.session, 1, None, Some(before)).await?,
            _ => {
                let newest = self.shared.db(move |tx| store::known_uids(tx, id, u32::MAX, WINDOW)).await?;
                let Some(from) = newest.last() else { return Ok(false) };
                wire::flags(&mut self.session, *from, None, None).await?
            }
        };
        let changed = self.set_flags(folder, heads).await?;
        // Only now, so that an interrupted comparison is repeated.
        self.shared.db(move |tx| store::set_modseq(tx, id, modseq)).await?;
        Ok(changed)
    }

    async fn set_flags(&mut self, folder: &Folder, heads: Vec<Head>) -> ApiResult<bool> {
        let mut changed = false;
        for slice in heads.chunks(2000) {
            let (folder, slice) = (folder.clone(), slice.to_vec());
            changed |= self.shared.db(move |tx| store::set_flags(tx, &folder, &slice, now())).await?;
        }
        Ok(changed)
    }

    /// Finds out which mails are gone, and which ones were missed. Goes from new to old and stops as soon
    /// as the numbers fit, because mostly new mail is deleted.
    async fn compare(&mut self, folder: &Folder, exists: u32, next_uid: u32) -> ApiResult<bool> {
        let id = folder.id;
        let difference = |known: u32| i64::from(known) - i64::from(exists);
        let before = self.shared.db(move |tx| store::known(tx, id)).await?;
        if self.odd.get(&id) == Some(&difference(before)) {
            return Ok(false);
        }
        let mut changed = false;
        let mut below = next_uid;
        while below > 1 {
            let mine: BTreeSet<u32> =
                self.shared.db(move |tx| store::known_uids(tx, id, below, SLICE)).await?.into_iter().collect();
            let from = if mine.len() < SLICE as usize { 1 } else { mine.first().copied().unwrap_or(1) };
            let there = wire::existing(&mut self.session, from, below - 1).await?;
            let gone: Vec<u32> = mine.difference(&there).copied().collect();
            let missed: Vec<u32> = there.difference(&mine).copied().collect();
            let mut found = vec![];
            for slice in missed.chunks(500) {
                found.extend(wire::ids(&mut self.session, slice, self.can).await?);
            }
            let (account, folder) = (self.account.clone(), folder.clone());
            let (news, known) = self
                .shared
                .db(move |tx| {
                    let news = store::gone(tx, &folder, &gone, now())? | store::note(tx, &account, &folder, &found, false)?;
                    Ok((news, store::known(tx, id)?))
                })
                .await?;
            changed |= news;
            below = from;
            if known == exists {
                self.odd.remove(&id);
                return Ok(changed);
            }
        }
        let after = self.shared.db(move |tx| store::known(tx, id)).await?;
        match self.open_folder(folder).await? {
            // Everything was compared, so the server counts something that it does not show.
            Some(opened) if opened.exists == exists => drop(self.odd.insert(id, difference(after))),
            // Something happened meanwhile.
            Some(_) => self.round.push_front(id),
            None => {}
        }
        Ok(changed)
    }

    /// Loads the next headers. Answers false when everything is here.
    pub async fn load(&mut self) -> ApiResult<bool> {
        if let Some(batch) = self.next_batch().await? {
            let state = if batch.kind == Kind::Recent { AccountState::Syncing } else { AccountState::Ready };
            if batch.kind != Kind::New {
                self.set_state(state).await;
            }
            self.load_batch(batch).await?;
            return Ok(true);
        }
        if self.untold.take().is_some() {
            self.shared.changed(self.account).await;
        }
        if self.untidy {
            self.untidy = false;
            let (account, before) = (self.account.clone(), self.round_started);
            let mut folders = self.folders().await?;
            folders.retain(|folder| !folder.fresh() && !self.closed.contains(&folder.id));
            let changed = self
                .shared
                .db(move |tx| {
                    let mut changed = store::sweep(tx, &account, before, now())?;
                    for folder in &folders {
                        changed |= store::lose_expected(tx, folder, now())?;
                    }
                    load::prune(tx, &account)?;
                    Ok(changed)
                })
                .await?;
            if changed {
                self.shared.changed(self.account).await;
            }
        }
        self.set_state(AccountState::Ready).await;
        let later = std::mem::take(&mut self.todo.later);
        let waited = !later.is_empty();
        self.todo.loads.extend(later.into_iter().map(|load| (load, false)));
        Ok(waited)
    }

    /// Answers false when nothing can be loaded from this folder right now.
    async fn load_batch(&mut self, batch: Batch) -> ApiResult<bool> {
        let Batch { folder, uids, kind } = batch;
        if self.at(&folder).await? != At::Open {
            return Ok(false);
        }
        let start = (kind != Kind::Older).then_some(wire::START);
        let (id, since) = (folder.id, Instant::now());
        let mut refused = vec![];
        let heads = match wire::heads(&mut self.session, &Which::Uids(uids.clone()), start, self.can).await? {
            Ok(heads) => heads,
            Err(refusal) => {
                tracing::warn!(account = %self.account, error = %refusal.error, "the server refused to hand out headers");
                // Is it one of these mails, or the server? A mail that it handed out before can tell.
                let readable = self.shared.db(move |tx| store::readable(tx, id)).await?;
                if let Some(uid) = readable
                    && wire::heads(&mut self.session, &Which::Uids(vec![uid]), start, self.can).await?.is_err()
                {
                    self.leave_out(id);
                    return Ok(false);
                }
                // One mail that the server cannot read must not keep all others away.
                let mut heads = vec![];
                for uid in &uids {
                    match wire::heads(&mut self.session, &Which::Uids(vec![*uid]), start, self.can).await? {
                        Ok(head) => heads.extend(head),
                        Err(_) => refused.push(*uid),
                    }
                }
                if readable.is_none() && heads.is_empty() {
                    self.leave_out(id);
                }
                heads
            }
        };
        let answered: BTreeSet<u32> = heads.iter().map(|head| head.uid).collect();
        let silent: Vec<u32> = uids.into_iter().filter(|uid| !answered.contains(uid) && !refused.contains(uid)).collect();
        let (any, pause) = (!heads.is_empty(), self.shared.pace.refusal.as_millis() as i64);
        self.shared
            .db(move |tx| {
                if any && store::readable(tx, id)?.is_none() {
                    // The first one from this folder, so before it was the server and not the mails.
                    tx.execute("UPDATE mail_rest SET since = 0, due = 0 WHERE folder = ?1 AND due > 0", [id])?;
                }
                store::put_off(tx, id, &refused, now(), pause)?;
                // Deleted since the folder was looked at. The next comparison finds that out.
                store::skip(tx, id, &silent)
            })
            .await?;
        if kind == Kind::New {
            self.add_new(&folder, heads, since).await?;
        } else {
            self.add(&folder, heads, start.is_some(), false).await?;
        }
        Ok(true)
    }

    /// Short mails go into the lists at once. Of long ones in the inbox more is loaded first, because their code
    /// should be there when they are announced. That happens in small groups and only for a while: on a slow line
    /// all mail has to be here before the phone goes back to sleep.
    async fn add_new(&mut self, folder: &Folder, heads: Vec<Head>, since: Instant) -> ApiResult<()> {
        let (mut long, short): (Vec<Head>, Vec<Head>) = heads.into_iter().partition(|head| {
            folder.role == FolderRole::Inbox
                && head.start.len() >= wire::START as usize
                && !head.deleted
                && head.flags.is_none_or(|flags| flags.unread)
        });
        self.add(folder, short, true, true).await?;
        long.sort_by_key(|head| std::cmp::Reverse(head.uid));
        let mut group = 1;
        while !long.is_empty() {
            let mut some: Vec<Head> = long.drain(..group.min(long.len())).collect();
            // Putting mail into the lists can lead to another folder.
            if since.elapsed() < self.shared.pace.haste && self.at(folder).await? == At::Open {
                let which = Which::Uids(some.iter().map(|head| head.uid).collect());
                let more = wire::heads(&mut self.session, &which, Some(wire::LONG_START), self.can).await?;
                for longer in more.unwrap_or_default() {
                    if let Some(head) = some.iter_mut().find(|head| head.uid == longer.uid) {
                        *head = longer;
                    }
                }
            } else {
                some.append(&mut long);
            }
            self.add(folder, some, true, true).await?;
            group *= 2;
        }
        Ok(())
    }

    /// Reads headers and puts the mails into the lists.
    async fn add(&mut self, folder: &Folder, heads: Vec<Head>, peeked: bool, new: bool) -> ApiResult<()> {
        let mails = tokio::task::spawn_blocking(move || {
            let read = |head: Head| {
                let envelope = content::envelope(&head.header, &head.start);
                Fetched { head: Head { header: vec![], start: vec![], ..head }, envelope, peeked }
            };
            heads.into_iter().map(read).collect::<Vec<_>>()
        })
        .await
        .map_err(ApiError::internal)?;
        if new {
            self.find_moved(folder, &mails).await?;
        }
        let (account, address, place) = (self.account.clone(), self.address.clone(), folder.clone());
        let added = self.shared.db(move |tx| store::add(tx, &account, &address, &place, &mails, now())).await?;
        if added.changed {
            // Old mail comes in all the time during the first download. The lists follow at a calm pace.
            let since = self.untold.get_or_insert_with(Instant::now);
            if peeked || since.elapsed() > Duration::from_secs(2) {
                self.untold = None;
                self.shared.changed(self.account).await;
            }
        }
        if !added.arrived.is_empty() {
            self.shared.context.emit(Event::MailArrived { account: self.account.clone(), ids: added.arrived });
        }
        Ok(())
    }

    /// Mail that is new in one folder may have been moved there by another program. Then it is not in the
    /// old folder anymore, and keeps its place in the lists.
    async fn find_moved(&mut self, folder: &Folder, mails: &[Fetched]) -> ApiResult<()> {
        let keys: Vec<String> = mails.iter().map(|mail| store::key(&mail.head, &mail.envelope)).collect();
        let (account, id) = (self.account.clone(), folder.id);
        let same = self.shared.db(move |tx| store::same_elsewhere(tx, &account, id, &keys)).await?;
        let mut places: BTreeMap<i64, Vec<u32>> = BTreeMap::new();
        for (folder, uid) in same {
            places.entry(folder).or_default().push(uid);
        }
        for (other, uids) in places {
            let other = self.folder(other).await?;
            // Mail in the folder with everything never leaves it by a move.
            if other.everything || self.at(&other).await? != At::Open {
                continue;
            }
            let there = wire::still_there(&mut self.session, &uids).await?;
            let gone: Vec<u32> = uids.into_iter().filter(|uid| !there.contains(uid)).collect();
            self.shared.db(move |tx| store::gone(tx, &other, &gone, now())).await?;
        }
        Ok(())
    }

    /// Loads the first words of mails that are on screen without them.
    pub async fn peek(&mut self) -> ApiResult<bool> {
        if self.todo.peeks.is_empty() {
            return Ok(false);
        }
        let mails: Vec<MailId> = self.todo.peeks.iter().copied().collect();
        self.todo.peeks.clear();
        let places = self
            .shared
            .db(move |tx| {
                let mut places: BTreeMap<i64, Vec<u32>> = BTreeMap::new();
                let mut query =
                    tx.prepare_cached("SELECT folder, uid FROM mails WHERE id = ?1 AND uid IS NOT NULL AND peeked = 0")?;
                for id in mails {
                    for row in query.query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))? {
                        let (folder, uid) = row?;
                        places.entry(folder).or_default().push(uid);
                    }
                }
                Ok(places)
            })
            .await?;
        for (id, uids) in places {
            let folder = self.folder(id).await?;
            if self.at(&folder).await? != At::Open {
                continue;
            }
            for uids in uids.chunks(50) {
                let Ok(heads) = wire::heads(&mut self.session, &Which::Uids(uids.to_vec()), Some(wire::START), self.can).await?
                else {
                    continue;
                };
                if heads.len() < uids.len() && self.round.front() != Some(&id) {
                    // Some are gone. The list asks for them again and again until that is noticed.
                    self.round.push_front(id);
                }
                if heads.is_empty() {
                    continue;
                }
                self.shared
                    .db(move |tx| {
                        for head in heads {
                            let envelope = content::envelope(&head.header, &head.start);
                            tx.prepare_cached(
                                "UPDATE mails SET snippet = ?3, has_files = ?4, code = CASE WHEN outgoing = 0 THEN ?5 END, peeked = 1
                                 WHERE folder = ?1 AND uid = ?2",
                            )?
                            .execute(params![id, head.uid, envelope.snippet, envelope.has_files, envelope.code])?;
                        }
                        Ok(())
                    })
                    .await?;
                self.shared.changed(self.account).await;
            }
        }
        Ok(true)
    }

    /// Loads one text of the newest mails in the inbox, so that they open without a connection.
    pub async fn load_text_ahead(&mut self) -> ApiResult<bool> {
        let account = self.account.clone();
        let missing = self.shared.db(move |tx| load::missing_ahead(tx, &account)).await?;
        let Some((id, folder, uid, size)) = missing.into_iter().find(|(id, ..)| !self.todo.unreadable.contains(id)) else {
            return Ok(false);
        };
        let folder = self.folder(folder).await?;
        // Not again and again when it does not work.
        self.todo.unreadable.insert(id);
        if self.at(&folder).await? != At::Open {
            return Ok(true);
        }
        // A little more than announced, some servers count wrong. If that is still not all of it, leave it.
        let length = size + 1024;
        if let Ok(Some(raw)) = wire::section(&mut self.session, uid, "", 0, length).await?
            && raw.len() < length as usize
        {
            // Read away from the async threads, so that the text can be found by its words without being opened.
            let (raw, words) = spawn_blocking(move || {
                let words = search::words(&content::content(&raw));
                (raw, words)
            })
            .await
            .map_err(ApiError::internal)?;
            self.shared
                .db(move |tx| {
                    load::save(tx, id, &raw, false, now())?;
                    search::note(tx, id, &words)
                })
                .await?;
        }
        Ok(true)
    }

    /// Compares the flags of a slice of mail, when the server does not tell what changed.
    pub async fn check_flags(&mut self) -> ApiResult<bool> {
        let (id, below) = match self.checking {
            Some(checking) => checking,
            None => {
                let day_ago = now() - DAY;
                let due = self.folders().await?.into_iter().find(|folder| {
                    folder.modseq.is_none() && !folder.fresh() && folder.checked < day_ago && !self.closed.contains(&folder.id)
                });
                let Some(folder) = due else { return Ok(false) };
                (folder.id, u32::MAX)
            }
        };
        let folder = self.folder(id).await?;
        self.checking = None;
        if self.at(&folder).await? != At::Open {
            return Ok(true);
        }
        let uids = self.shared.db(move |tx| store::known_uids(tx, id, below, SLICE)).await?;
        if let (Some(to), Some(from)) = (uids.first(), uids.last()) {
            let heads = wire::flags(&mut self.session, *from, Some(*to), None).await?;
            if self.set_flags(&folder, heads).await? {
                self.shared.changed(self.account).await;
            }
        }
        if uids.len() < SLICE as usize {
            self.shared.db(move |tx| set_checked(tx, id, now())).await?;
        } else {
            self.checking = uids.last().map(|from| (id, *from));
        }
        Ok(true)
    }
}

fn set_checked(tx: &rusqlite::Transaction<'_>, folder: i64, now: i64) -> rusqlite::Result<()> {
    tx.execute("UPDATE mail_folders SET checked = ?2 WHERE id = ?1", params![folder, now])?;
    Ok(())
}
