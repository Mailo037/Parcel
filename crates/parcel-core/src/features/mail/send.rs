//! Tells the server what a person changed.

use std::collections::HashMap;

use parcel_model::{ApiResult, FolderRole, MailId};
use rusqlite::OptionalExtension;

use super::keeper::now;
use super::mailbox::{At, Worker};
use super::queue::{self, Action, Job, Step};
use super::store::{self, Folder};
use super::wire::{self, Flags};
use super::{folders, load};

impl Worker<'_> {
    /// Sends the next change. Answers false when the server knows everything.
    pub async fn send_change(&mut self) -> ApiResult<bool> {
        let account = self.account.clone();
        if let Some((folder, uids)) = self.shared.db(move |tx| queue::leftovers(tx, &account)).await? {
            self.clean_up(folder, uids).await?;
            return Ok(true);
        }
        let (account, gmail) = (self.account.clone(), self.can.gmail);
        let Some(step) = self.shared.db(move |tx| queue::next(tx, &account, gmail, now())).await? else { return Ok(false) };
        match step.action {
            Action::Upload { to } => self.upload(&step, to).await?,
            Action::Flag { folder, from, to } => self.flag(&step, folder, from, to).await?,
            Action::Move { folder, to } => self.move_mails(&step, folder, to).await?,
            Action::Erase { folder } => self.erase(&step, folder).await?,
        }
        Ok(true)
    }

    async fn refuse(&mut self, jobs: Vec<Job>) -> ApiResult<()> {
        if jobs.is_empty() {
            return Ok(());
        }
        tracing::warn!(account = %self.account, mails = jobs.len(), tries = jobs[0].tries, "the server refused a change");
        let pause = self.shared.pace.refusal.as_millis() as i64;
        if self.shared.db(move |tx| queue::refused(tx, &jobs, now(), pause)).await? {
            self.shared.changed(self.account).await;
        }
        Ok(())
    }

    /// Opens the folder of a step. False when the step cannot go on, and then it is taken care of.
    async fn ready(&mut self, step: &Step, folder: &Folder) -> ApiResult<bool> {
        match self.at(folder).await? {
            At::Open => Ok(true),
            // The mails get new numbers first and stay in the queue.
            At::Renewed => Ok(false),
            At::Closed => {
                self.refuse(step.jobs.clone()).await?;
                Ok(false)
            }
        }
    }

    async fn flag(&mut self, step: &Step, folder: i64, from: Flags, to: Flags) -> ApiResult<()> {
        let folder = self.folder(folder).await?;
        if !self.ready(step, &folder).await? {
            return Ok(());
        }
        for change in to.steps(from) {
            if wire::store(&mut self.session, &uids(&step.jobs), &change).await?.is_err() {
                return self.refuse(step.jobs.clone()).await;
            }
        }
        let mails = ids(&step.jobs);
        self.shared.db(move |tx| mails.into_iter().try_for_each(|mail| queue::flagged(tx, mail, to))).await
    }

    async fn erase(&mut self, step: &Step, folder: i64) -> ApiResult<()> {
        let folder = self.folder(folder).await?;
        if !self.ready(step, &folder).await? {
            return Ok(());
        }
        let for_good = self.can.uidplus;
        if !self.delete(&uids(&step.jobs)).await? {
            return self.refuse(step.jobs.clone()).await;
        }
        let jobs = step.jobs.clone();
        self.shared.db(move |tx| queue::erased(tx, &folder, &jobs, for_good)).await
    }

    /// Deletes mails in the open folder. Without UIDPLUS they are only marked, because a plain EXPUNGE
    /// would also delete what other programs have marked.
    async fn delete(&mut self, uids: &[u32]) -> ApiResult<bool> {
        if wire::store(&mut self.session, uids, "+FLAGS.SILENT (\\Deleted)").await?.is_err() {
            return Ok(false);
        }
        Ok(!self.can.uidplus || wire::expunge(&mut self.session, uids).await?.is_ok())
    }

    /// Deletes the copies that a move without MOVE leaves in the old folder.
    async fn clean_up(&mut self, folder: Folder, uids: Vec<u32>) -> ApiResult<()> {
        let done = match self.at(&folder).await? {
            At::Open => self.delete(&uids).await?,
            At::Renewed => return Ok(()),
            At::Closed => false,
        };
        let for_good = done && self.can.uidplus;
        self.shared.db(move |tx| queue::cleaned(tx, &folder, &uids, for_good)).await
    }

    async fn move_mails(&mut self, step: &Step, from: i64, to: FolderRole) -> ApiResult<()> {
        let Some(target) = self.folder_for(to).await? else { return self.refuse(step.jobs.clone()).await };
        let from = self.folder(from).await?;
        if !self.ready(step, &from).await? {
            return Ok(());
        }
        // Mail never leaves Gmail's folder with everything. A copy in another folder is all it takes.
        let copy = !self.can.moves || from.everything;
        let mut jobs = step.jobs.clone();
        if step.again {
            // The connection broke before the answer came. What is not here anymore has arrived.
            let there = wire::still_there(&mut self.session, &uids(&jobs)).await?;
            let (left, arrived): (Vec<Job>, Vec<Job>) = jobs.into_iter().partition(|job| there.contains(&job.uid));
            self.arrived(&from, &target, arrived.into_iter().map(|job| (job, None)).collect(), false).await?;
            jobs = if copy { self.without_copied(&from, &target, left).await? } else { left };
            if jobs.is_empty() || !self.ready(step, &from).await? {
                return Ok(());
            }
        }
        let verb = if copy { "COPY" } else { "MOVE" };
        let moved = match wire::transfer(&mut self.session, verb, &uids(&jobs), &target.name).await? {
            Ok(moved) => moved,
            Err(refusal) => {
                if refusal.no_folder {
                    // Somebody renamed or deleted it.
                    self.find_folders().await?;
                }
                return self.refuse(jobs).await;
            }
        };
        let numbers: HashMap<u32, u32> = match moved {
            Some((validity, pairs)) if target.validity == Some(validity) => pairs.into_iter().collect(),
            _ => HashMap::new(),
        };
        let mut unsure = vec![];
        let mut sure = vec![];
        for job in jobs {
            match numbers.get(&job.uid) {
                Some(uid) => sure.push((job, Some(*uid))),
                None => unsure.push(job),
            }
        }
        if !copy && !unsure.is_empty() {
            // The server said OK, but did not say to which of them.
            let there = wire::still_there(&mut self.session, &uids(&unsure)).await?;
            let (left, arrived): (Vec<Job>, Vec<Job>) = unsure.into_iter().partition(|job| there.contains(&job.uid));
            self.refuse(left).await?;
            unsure = arrived;
        }
        sure.extend(unsure.into_iter().map(|job| (job, None)));
        self.arrived(&from, &target, sure, copy).await
    }

    /// Notes where mails went. The ones without a new number are found by a look at the folder.
    async fn arrived(&mut self, from: &Folder, to: &Folder, mails: Vec<(Job, Option<u32>)>, copied: bool) -> ApiResult<()> {
        if mails.iter().any(|(_, uid)| uid.is_none()) {
            self.round.push_front(to.id);
        }
        let (from, to) = (from.clone(), to.clone());
        self.shared
            .db(move |tx| {
                for (job, uid) in mails {
                    queue::done(tx, job.mail)?;
                    store::moved(tx, job.mail, &from, &to, uid, copied)?;
                }
                Ok(())
            })
            .await
    }

    /// After a broken connection a copy may be in the target already. A second one must not follow.
    async fn without_copied(&mut self, from: &Folder, target: &Folder, jobs: Vec<Job>) -> ApiResult<Vec<Job>> {
        let mut left = vec![];
        let mut copied = vec![];
        for job in jobs {
            let uid = if self.at(target).await? == At::Open { self.find(target.id, &job.key).await? } else { None };
            match uid {
                Some(uid) => copied.push((job, Some(uid))),
                None => left.push(job),
            }
        }
        self.arrived(from, target, copied, true).await?;
        Ok(left)
    }

    /// A mail with this key in the open folder that does not belong to any other mail here.
    async fn find(&mut self, folder: i64, key: &str) -> ApiResult<Option<u32>> {
        let Some(id) = store::message_id(key) else { return Ok(None) };
        let found: Vec<u32> = wire::with_message_id(&mut self.session, id).await?.into_iter().collect();
        self.shared.db(move |tx| store::unclaimed(tx, folder, &found)).await
    }

    async fn upload(&mut self, step: &Step, to: Option<FolderRole>) -> ApiResult<()> {
        let Some(job) = step.jobs.first() else { return Ok(()) };
        let mail = job.mail;
        // Only drafts are erased while they are on their way.
        let role = to.unwrap_or(FolderRole::Drafts);
        let Some(target) = self.folder_for(role).await? else { return self.refuse(step.jobs.clone()).await };
        if !self.ready(step, &target).await? {
            return Ok(());
        }
        if step.again || role == FolderRole::Sent {
            // An interrupted upload may have worked, and some providers keep what they send by themselves.
            if let Some(uid) = self.find(target.id, &job.key).await? {
                return self.uploaded(mail, &target, Some(uid)).await;
            }
        }
        if to.is_none() {
            return self.shared.db(move |tx| tx.execute("DELETE FROM mails WHERE id = ?1", [mail]).map(|_| ())).await;
        }
        if role == FolderRole::Sent && self.keeps_sent && !job.waited {
            let due = now() + self.shared.pace.own_copy.as_millis() as i64;
            return self.shared.db(move |tx| queue::postpone(tx, mail, due)).await;
        }
        let found = self
            .shared
            .db(move |tx| {
                tx.query_row(
                    "SELECT t.raw, m.date, m.unread | (m.starred << 1) | (m.answered << 2)
                     FROM mails m JOIN mail_texts t ON t.mail = m.id WHERE m.id = ?1",
                    [mail],
                    |row| Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?)),
                )
                .optional()
            })
            .await?;
        // Erased a moment ago.
        let Some((raw, date, flags)) = found else { return Ok(()) };
        let flags = Flags::from_bits(flags);
        let names = if role == FolderRole::Drafts { format!("\\Draft {}", flags.names()) } else { flags.names() };
        let place = match wire::append(&mut self.session, &target.name, names.trim(), date, &raw).await? {
            Ok(place) => place,
            Err(_) => return self.refuse(step.jobs.clone()).await,
        };
        self.shared.db(move |tx| queue::flagged(tx, mail, flags)).await?;
        let uid = place.filter(|(validity, _)| target.validity == Some(*validity)).map(|(_, uid)| uid);
        self.uploaded(mail, &target, uid).await
    }

    async fn uploaded(&mut self, mail: MailId, folder: &Folder, uid: Option<u32>) -> ApiResult<()> {
        let mut gmail = None;
        match uid {
            // Its id tells it apart from the copy that Gmail has in the folder with everything.
            Some(uid) if self.can.gmail => {
                gmail = wire::ids(&mut self.session, &[uid], self.can).await?.first().and_then(|(_, id)| *id);
            }
            Some(_) => {}
            None => self.round.push_front(folder.id),
        }
        let folder = folder.clone();
        self.shared
            .db(move |tx| {
                queue::done(tx, mail)?;
                load::trim(tx, mail)?;
                store::place(tx, mail, &folder, uid, gmail.map(|id| id as i64))
            })
            .await
    }

    /// The folder for a job. Creates it when somebody needs it for the first time.
    async fn folder_for(&mut self, role: FolderRole) -> ApiResult<Option<Folder>> {
        let mut found = self.folders().await?.into_iter().find(|folder| folder.role == role);
        if found.is_none() {
            let listed = self.find_folders().await?;
            found = self.folders().await?.into_iter().find(|folder| folder.role == role);
            if found.is_none() {
                let name = folders::new_name(&listed, role);
                if let Err(refusal) = wire::create(&mut self.session, &name, role, self.can).await? {
                    tracing::warn!(account = %self.account, error = %refusal.error, "a folder could not be created");
                    return Ok(None);
                }
                self.find_folders().await?;
                found = self.folders().await?.into_iter().find(|folder| folder.role == role);
            }
        }
        let Some(folder) = found else { return Ok(None) };
        if folder.fresh() {
            self.look_at(folder.id).await?;
            return self.folder(folder.id).await.map(Some);
        }
        Ok(Some(folder))
    }
}

fn uids(jobs: &[Job]) -> Vec<u32> {
    jobs.iter().map(|job| job.uid).collect()
}

fn ids(jobs: &[Job]) -> Vec<MailId> {
    jobs.iter().map(|job| job.mail).collect()
}
