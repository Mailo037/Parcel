//! The outbox: every mail leaves through here, at its time or right away.
//!
//! A mail that leaves right away waits a few seconds first, so that "Undo" really undoes it. When the
//! provider cannot be reached, the mail stays here and leaves later. `store::Step` makes sure that it leaves once.

use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use async_trait::async_trait;
use parcel_model::{
    AccountState, ApiError, ApiResult, DismissReminder, DraftId, ErrorCode, Event, ListOutbox, Outbox, PlanMail, Planned,
    PlannedRef, PlannedState, RemindAt, ScheduleEvent,
};
use serde_json::Value;
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, broadcast};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use self::store::Step;
use super::compose::desk::Desk;
use super::compose::{Compose, now};
use super::{Feature, answer, read, unknown_method};
use crate::net::smtp::Refusal;
use crate::{Context, Platform};

mod store;
#[cfg(test)]
mod tests;

/// Time for "Undo" after "Send". A little longer than the interface offers it.
const UNDO: i64 = if cfg!(test) { 1_000 } else { 8_000 };
/// So many mails may be on their way at the same time.
const SLOTS: u32 = 4;
/// Looks at the clock at least this often, because a computer may sleep or change its time.
const IDLE: i64 = 30_000;
/// How long Parcel waits for mails that are on their way before it ends. Android ends it by force soon after.
const FAREWELL: Duration = Duration::from_secs(15);
const FAREWELL_PHONE: Duration = Duration::from_secs(7);
/// Minutes until the next try. The last one repeats.
const PAUSES: [i64; 6] = [1, 2, 5, 15, 30, 60];
/// About two days.
const MOST_TRIES: u32 = 50;
/// These go away when the connection comes back.
const NO_CONNECTION: [ErrorCode; 3] = [ErrorCode::Offline, ErrorCode::Timeout, ErrorCode::ServerUnreachable];

pub struct Schedule {
    me: Weak<Self>,
    context: Context,
    compose: Arc<Compose>,
    desk: Arc<dyn Desk>,
    slots: Arc<Semaphore>,
    wake: Notify,
    work: Mutex<Option<JoinHandle<()>>>,
}

impl Schedule {
    pub fn new(context: Context, compose: Arc<Compose>, desk: Arc<dyn Desk>) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            context,
            compose,
            desk,
            slots: Arc::new(Semaphore::new(SLOTS as usize)),
            wake: Notify::new(),
            work: Mutex::new(None),
        })
    }

    fn tell(&self, event: ScheduleEvent) {
        let data = serde_json::to_value(event).unwrap_or_default();
        self.context.emit(Event::Feature { name: self.name().into(), data });
    }

    async fn add(&self, plan: PlanMail) -> ApiResult<Planned> {
        let id = plan.id;
        if let Some(Step::Sending | Step::Leaving | Step::Sent) = self.context.db.run(move |tx| store::step(tx, id)).await? {
            return Err(ErrorCode::AlreadySent.into());
        }
        let mail = self.compose.plan(id).await.map_err(|error| match error.code {
            // A sent mail is not here any more.
            ErrorCode::NotFound => ApiError::with(ErrorCode::AlreadySent, error),
            _ => error,
        })?;
        let time = now();
        let later = plan.at.filter(|at| *at > time);
        let send_at = later.unwrap_or(time + UNDO);
        let summary = mail.clone();
        if !self.context.db.run(move |tx| store::put(tx, id, &summary, later.is_none(), send_at)).await? {
            return Err(ErrorCode::AlreadySent.into());
        }
        self.wake.notify_one();
        self.tell(ScheduleEvent::Changed);
        Ok(Planned {
            id,
            account: mail.account,
            to: mail.to,
            subject: mail.subject,
            snippet: mail.snippet,
            has_files: mail.has_files,
            send_at,
            state: PlannedState::Waiting,
        })
    }

    async fn list(&self, list: ListOutbox) -> ApiResult<Outbox> {
        let time = now();
        let load = move |tx: &rusqlite::Transaction<'_>| {
            Ok(Outbox {
                planned: store::planned(tx, list.account.as_ref())?,
                unanswered: store::unanswered(tx, list.account.as_ref(), time)?,
            })
        };
        self.context.db.run(load).await
    }

    /// Takes the mail out of the line, unless it is too late.
    async fn stop_mail(&self, id: DraftId, pause: bool) -> ApiResult<()> {
        let stopped = self.context.db.run(move |tx| {
            let Some(step @ (Step::Waiting | Step::Paused | Step::Failed)) = store::step(tx, id)? else { return Ok(false) };
            if pause { store::advance(tx, id, step, Step::Paused) } else { store::remove(tx, id).map(|()| true) }
        });
        if !stopped.await? {
            return Err(ErrorCode::AlreadySent.into());
        }
        Ok(())
    }

    async fn pause(&self, id: DraftId) -> ApiResult<()> {
        self.stop_mail(id, true).await?;
        self.compose.pause(id).await?;
        self.tell(ScheduleEvent::Changed);
        Ok(())
    }

    async fn take_back(&self, id: DraftId) -> ApiResult<()> {
        self.stop_mail(id, false).await?;
        self.compose.free(id).await?;
        self.tell(ScheduleEvent::Changed);
        Ok(())
    }

    async fn remove(&self, id: DraftId) -> ApiResult<()> {
        self.stop_mail(id, false).await?;
        self.compose.throw_away(id).await?;
        self.tell(ScheduleEvent::Changed);
        Ok(())
    }

    async fn dismiss(&self, id: i64) -> ApiResult<()> {
        self.reminder_changed(self.context.db.run(move |tx| store::dismiss(tx, id)).await?)
    }

    async fn remind(&self, RemindAt { id, at }: RemindAt) -> ApiResult<()> {
        self.reminder_changed(self.context.db.run(move |tx| store::remind(tx, id, at)).await?)
    }

    fn reminder_changed(&self, found: bool) -> ApiResult<()> {
        if !found {
            return Err(ApiError::not_found("no such reminder"));
        }
        self.wake.notify_one();
        self.tell(ScheduleEvent::Changed);
        Ok(())
    }

    /// Runs as long as Parcel does.
    async fn work(self: Arc<Self>) {
        let mut events = self.context.events();
        self.file_leftovers().await;
        let mut seen = now();
        loop {
            if let Err(error) = self.send_due().await {
                tracing::warn!(%error, "the outbox could not be read");
            }
            let time = now();
            if let Err(error) = self.look_for_answers(seen).await {
                tracing::warn!(%error, "answers could not be looked for");
            }
            seen = time;
            let next = self.context.db.run(move |tx| store::next(tx, time)).await.ok().flatten();
            let pause = next.map_or(IDLE, |at| (at - now()).clamp(0, IDLE));
            tokio::select! {
                () = sleep(Duration::from_millis(pause as u64)) => {}
                () = self.wake.notified() => {}
                () = self.news(&mut events) => {}
            }
        }
    }

    /// Comes back when something happened that waiting mails care about: a mailbox has a connection again, or mail came.
    async fn news(&self, events: &mut broadcast::Receiver<Event>) {
        use broadcast::error::RecvError;
        loop {
            match events.recv().await {
                Ok(Event::MailChanged { .. }) | Err(RecvError::Lagged(_)) => {
                    // A sync reports many changes in a row.
                    sleep(Duration::from_secs(2)).await;
                    *events = events.resubscribe();
                    return;
                }
                Ok(Event::AccountsChanged) => {
                    if self.is_back().await.unwrap_or(false) {
                        return;
                    }
                }
                Ok(_) => {}
                Err(RecvError::Closed) => std::future::pending().await,
            }
        }
    }

    async fn is_back(&self) -> ApiResult<bool> {
        let accounts = self.desk.accounts().await?;
        let ready: Vec<_> =
            accounts.into_iter().filter(|account| account.state == AccountState::Ready).map(|account| account.id).collect();
        let time = now();
        let changed = self.context.db.run(move |tx| {
            ready.iter().try_fold(0, |sum, account| Ok(sum + store::try_again(tx, account, &NO_CONNECTION, time - 20_000, time)?))
        });
        Ok(changed.await? > 0)
    }

    /// Sends everything whose time has come. The mails are on their way when this returns, not yet there.
    async fn send_due(&self) -> ApiResult<()> {
        for id in self.context.db.run(|tx| store::due(tx, now())).await? {
            let slot = self.slots.clone().acquire_owned().await.map_err(ApiError::internal)?;
            let time = now();
            if self.context.db.run(move |tx| store::claim(tx, id, time)).await?
                && let Some(me) = self.me.upgrade()
            {
                tokio::spawn(async move { me.send(id, time, slot).await });
            }
        }
        Ok(())
    }

    /// Everything that is due and everything that is on its way, until the end.
    async fn send_all(&self) -> ApiResult<()> {
        self.send_due().await?;
        let _all = self.slots.acquire_many(SLOTS).await.map_err(ApiError::internal)?;
        Ok(())
    }

    async fn send(&self, id: DraftId, time: i64, _slot: OwnedSemaphorePermit) {
        self.tell(ScheduleEvent::Changed);
        let result = match self.deliver(id, time).await {
            Ok(unconfirmed) => self.is_sent(id, time, unconfirmed).await,
            Err(refusal) => self.is_refused(id, refusal).await,
        };
        if let Err(error) = result {
            tracing::error!(id, %error, "the outbox could not note how a mail went");
        }
    }

    async fn deliver(&self, id: DraftId, time: i64) -> Result<bool, Refusal> {
        let broken = |error: ApiError| Refusal { error, recipients: vec![] };
        let (parting, unconfirmed) = self.compose.hand_over(id, time).await?;
        let leaving =
            self.context.db.run(move |tx| store::advance(tx, id, Step::Sending, Step::Leaving)).await.map_err(broken)?;
        if !leaving {
            return Err(broken(ApiError::internal("the mail is not in the outbox any more")));
        }
        parting.finish().await?;
        Ok(unconfirmed)
    }

    async fn is_sent(&self, id: DraftId, time: i64, unconfirmed: bool) -> ApiResult<()> {
        let account = self.context.db.run(move |tx| {
            store::advance(tx, id, Step::Leaving, Step::Sent)?;
            store::remember(tx, id)?;
            store::account(tx, id)
        });
        self.tell(ScheduleEvent::Sent { id, account: account.await?, unconfirmed });
        self.wake.notify_one();
        self.file(id, time).await?;
        self.tell(ScheduleEvent::Changed);
        Ok(())
    }

    /// The own copy goes to the sent folder, and the mail out of here.
    async fn file(&self, id: DraftId, time: i64) -> ApiResult<()> {
        let mail = self.compose.file_sent(id, time).await?;
        let done = move |tx: &rusqlite::Transaction<'_>| {
            if let Some(mail) = mail {
                store::set_mail(tx, id, mail)?;
            }
            store::remove(tx, id)
        };
        self.context.db.run(done).await
    }

    /// Parcel ended after a mail had left and before its copy was in the sent folder.
    async fn file_leftovers(&self) {
        for (id, time) in self.context.db.run(store::sent).await.unwrap_or_default() {
            if let Err(error) = self.file(id, time).await {
                tracing::warn!(id, %error, "the copy of a sent mail is still missing");
            }
        }
    }

    async fn is_refused(&self, id: DraftId, refusal: Refusal) -> ApiResult<()> {
        let code = refusal.error.code;
        tracing::warn!(id, error = %refusal.error, "a mail could not leave");
        let time = now();
        let (account, right_away, tries, again) = self
            .context
            .db
            .run(move |tx| {
                let (right_away, tries) = store::tries(tx, id)?;
                let next = pause(code, tries).map(|pause| time + pause);
                store::fail(tx, id, code, &refusal.recipients, next)?;
                Ok((store::account(tx, id)?, right_away, tries, next.is_some()))
            })
            .await?;
        self.tell(ScheduleEvent::Changed);
        if !again {
            self.tell(ScheduleEvent::Failed { id, account, code });
        } else if right_away && tries == 1 {
            self.tell(ScheduleEvent::Delayed { id, account, code });
        }
        self.wake.notify_one();
        Ok(())
    }

    /// Reminders about mails that have been answered go away. New ones, due since `seen`, are announced.
    async fn look_for_answers(&self, seen: i64) -> ApiResult<()> {
        let due = self.context.db.run(|tx| store::unanswered(tx, None, now())).await?;
        let mut changed = false;
        for reminder in due {
            changed |= reminder.due_at > seen;
            if self.desk.has_reply(&reminder.message_id).await? {
                self.context.db.run(move |tx| store::dismiss(tx, reminder.id)).await?;
                changed = true;
            }
        }
        if changed {
            self.tell(ScheduleEvent::Changed);
        }
        Ok(())
    }
}

/// Milliseconds until the next try, if trying again can help at all.
fn pause(code: ErrorCode, tries: u32) -> Option<i64> {
    let passing = NO_CONNECTION.contains(&code)
        || matches!(
            code,
            // A hotel that wants a click first looks like a wrong certificate.
            ErrorCode::ProviderBusy | ErrorCode::BridgeNotRunning | ErrorCode::TlsFailed | ErrorCode::CertificateUntrusted
        );
    let pause = PAUSES.get(tries.saturating_sub(1) as usize).or(PAUSES.last())?;
    (passing && tries < MOST_TRIES).then_some(pause * 60_000)
}

#[async_trait]
impl Feature for Schedule {
    fn name(&self) -> &'static str {
        "schedule"
    }

    fn migrations(&self) -> &'static [&'static str] {
        store::MIGRATIONS
    }

    async fn call(&self, method: &str, params: Value) -> ApiResult<Value> {
        match method {
            "add" => answer(self.add(read(params)?).await?),
            "list" => answer(self.list(read(params)?).await?),
            "pause" => answer(self.pause(read::<PlannedRef>(params)?.id).await?),
            "take_back" => answer(self.take_back(read::<PlannedRef>(params)?.id).await?),
            "remove" => answer(self.remove(read::<PlannedRef>(params)?.id).await?),
            "dismiss" => answer(self.dismiss(read::<DismissReminder>(params)?.id).await?),
            "remind" => answer(self.remind(read(params)?).await?),
            _ => Err(unknown_method(self.name(), method)),
        }
    }

    async fn start(&self) -> ApiResult<()> {
        let known = self.context.db.run(|tx| {
            store::recover(tx, now())?;
            store::drafts(tx)
        });
        self.compose.free_all_but(known.await?).await?;
        if let Some(me) = self.me.upgrade() {
            *self.work.lock().unwrap() = Some(tokio::spawn(me.work()));
        }
        Ok(())
    }

    /// Nobody can press "Undo" any more, so mails that wait for that leave now.
    async fn stop(&self) {
        if let Some(work) = self.work.lock().unwrap().take() {
            work.abort();
        }
        let farewell = async {
            self.context.db.run(|tx| store::end_undo(tx, now())).await?;
            self.send_all().await
        };
        let limit = if self.context.platform == Platform::Phone { FAREWELL_PHONE } else { FAREWELL };
        match timeout(limit, farewell).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::warn!(%error, "the outbox could not be emptied"),
            Err(_) => tracing::warn!("a mail takes too long, it goes on at the next start"),
        }
    }

    async fn catch_up(&self) -> ApiResult<()> {
        self.send_due().await?;
        // Android calls this when the person leaves right after "Send". "Undo" still works until its time is over.
        let time = now();
        if let Some(end) = self.context.db.run(move |tx| store::undo_ends(tx, time)).await? {
            sleep(Duration::from_millis((end - time).clamp(0, UNDO) as u64 + 20)).await;
        }
        self.send_all().await?;
        self.look_for_answers(now()).await
    }

    async fn wake_at(&self) -> ApiResult<Option<i64>> {
        self.context.db.run(|tx| store::next(tx, now())).await
    }
}
