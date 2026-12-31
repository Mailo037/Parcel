//! The outbox: every mail leaves through here, at its time or right away.
//!
//! A mail that leaves right away waits a few seconds first, so that "Undo" really undoes it. When the
//! provider cannot be reached, the mail stays here and leaves later. `store::Step` makes sure that it leaves once.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use async_trait::async_trait;
use parcel_model::{
    Account, AccountId, AccountState, ApiError, ApiResult, DismissReminder, DraftId, ErrorCode, Event, ListOutbox, Outbox,
    PlanMail, Planned, PlannedRef, PlannedState, RemindAt, ScheduleEvent,
};
use serde_json::Value;
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, broadcast};
use tokio::task::JoinHandle;
use tokio::time::sleep;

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
const UNDO: i64 = if cfg!(test) { 1_000 } else { 22_000 };
/// So many mails may be on their way at the same time.
const SLOTS: u32 = 4;
/// Looks at the clock at least this often, because a computer may sleep or change its time.
const IDLE: i64 = 30_000;
/// Rests this long after something went wrong here, for example because the disk is full.
const TROUBLE: i64 = if cfg!(test) { 50 } else { 5_000 };
/// Looks this often for sent mails whose own copy is missing.
const LEFTOVERS: i64 = 5 * 60_000;
/// A mail gets some rest after a try, also when its mailbox says that it has a connection again.
const REST: i64 = 20_000;
/// When the system ended Parcel while a mail was on its way, it looks after it this much later.
const CHECK_BACK: i64 = 10 * 60_000;
/// How long Parcel waits for mails that are on their way before it ends. After the time for the phone, Android
/// ends it by force.
const FAREWELL: Duration = Duration::from_secs(15);
const FAREWELL_PHONE: Duration = Duration::from_secs(7);
/// Minutes until the next try. The last one repeats.
const PAUSES: [i64; 6] = [1, 2, 5, 15, 30, 60];
/// About two days with these pauses. A connection that comes and goes uses its tries up faster, and a mail whose time
/// came while the device was off is old at its first try. So Parcel gives up only when both are over.
const MOST_TRIES: u32 = 50;
const LONGEST: i64 = 48 * 60 * 60_000;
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
    /// The mailboxes that had a connection when they last said something about it.
    reached: Mutex<HashSet<AccountId>>,
    /// Only one own copy at a time goes to the sent folder, so that none goes there twice.
    filing: tokio::sync::Mutex<()>,
}

/// What happens to a mail that is taken out of the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    /// Somebody changes it, and it stays in the list.
    Pause,
    /// It is a draft again.
    TakeBack,
    Remove,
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
            reached: Mutex::default(),
            filing: tokio::sync::Mutex::new(()),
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
        let put = self.compose.plan(id, move |tx, mail| {
            let time = now();
            let later = plan.at.filter(|at| *at > time);
            let send_at = later.unwrap_or(time + UNDO);
            let put = store::put(tx, id, &mail, later.is_none(), send_at)?;
            Ok(if put { Ok((mail, send_at)) } else { Err(ErrorCode::AlreadySent.into()) })
        });
        let (mail, send_at) = put.await.map_err(|error| match error.code {
            // A sent mail is not here any more.
            ErrorCode::NotFound => ApiError::with(ErrorCode::AlreadySent, error),
            _ => error,
        })?;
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

    /// Takes the mail out of the line, unless it is too late. A power cut must not put it back there.
    async fn stop_mail(&self, id: DraftId, how: Stop) -> ApiResult<()> {
        let stopped = self.context.db.run_synced(move |tx| {
            let Some(step @ (Step::Waiting | Step::Paused | Step::Failed)) = store::step(tx, id)? else { return Ok(false) };
            match how {
                Stop::Pause => {
                    store::advance(tx, id, step, Step::Paused)?;
                    Compose::pause(tx, id)?;
                }
                Stop::TakeBack => {
                    store::remove(tx, id)?;
                    Compose::free(tx, id)?;
                }
                Stop::Remove => {
                    store::remove(tx, id)?;
                    Compose::throw_away(tx, id)?;
                }
            }
            Ok(true)
        });
        if !stopped.await? {
            return Err(ErrorCode::AlreadySent.into());
        }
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
        let mut seen = now();
        let mut leftovers = 0;
        loop {
            let mut rest = 0;
            if let Err(error) = self.send_due().await {
                tracing::warn!(%error, "the outbox could not be read");
                rest = TROUBLE;
            }
            let time = now();
            // The clock may have been set back.
            if !(leftovers..leftovers + LEFTOVERS).contains(&time) {
                self.file_leftovers().await;
                leftovers = time;
            }
            if let Err(error) = self.look_for_answers(seen).await {
                tracing::warn!(%error, "answers could not be looked for");
            }
            seen = time;
            let next = self.context.db.run(move |tx| store::next(tx, time)).await.ok().flatten();
            let pause = next.map_or(IDLE, |at| (at - now()).clamp(rest, IDLE));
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
                    // One of the changes may have been about a connection.
                    if let Err(error) = self.is_back().await {
                        tracing::warn!(%error, "waiting mails could not be moved up");
                    }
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

    /// Moves mails up whose mailbox has a connection again. A mailbox that had one all the time says nothing new:
    /// some networks let people read their mail, but not send any.
    async fn is_back(&self) -> ApiResult<bool> {
        let accounts = self.desk.accounts().await?;
        let back: Vec<AccountId> = {
            let mut reached = self.reached.lock().unwrap();
            let mut is_back = |account: &Account| match account.state {
                AccountState::Ready => reached.insert(account.id.clone()),
                // It is only looking for new mail.
                AccountState::Syncing => false,
                AccountState::Offline | AccountState::SignInNeeded | AccountState::Failed { .. } => {
                    reached.remove(&account.id);
                    false
                }
            };
            accounts.into_iter().filter(|account| is_back(account)).map(|account| account.id).collect()
        };
        let changed = self.context.db.run(move |tx| {
            back.iter().try_fold(0, |sum, account| Ok(sum + store::try_again(tx, account, &NO_CONNECTION, REST, now())?))
        });
        Ok(changed.await? > 0)
    }

    /// Sends everything whose time has come. The mails are on their way when this returns, not yet there.
    async fn send_due(&self) -> ApiResult<()> {
        let due = self.context.db.run(|tx| {
            store::mend_times(tx, now(), UNDO)?;
            store::due(tx, now())
        });
        for id in due.await? {
            let slot = self.slots.clone().acquire_owned().await.map_err(ApiError::internal)?;
            let Some(me) = self.me.upgrade() else { return Ok(()) };
            // In a task of its own: whoever waits here may be stopped, but a mail that was claimed has to go on.
            let claim = tokio::spawn(async move {
                let time = now();
                if me.context.db.run(move |tx| store::claim(tx, id, time)).await? {
                    tokio::spawn(async move { me.send(id, time, slot).await });
                }
                ApiResult::Ok(())
            });
            claim.await.map_err(ApiError::internal)??;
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
        let result = self.deliver(id, time).await;
        // Until this is written down, nobody else touches the mail. So it has to work some time, also on a full disk.
        while let Err(error) = match &result {
            Ok((new_id, by_graph)) => self.is_sent(id, new_id.clone(), *by_graph).await,
            Err(refusal) => self.is_refused(id, refusal).await,
        } {
            tracing::error!(id, %error, "the outbox could not note how a mail went");
            sleep(Duration::from_millis(TROUBLE as u64)).await;
        }
        if result.is_ok() {
            if let Err(error) = self.file(id).await {
                tracing::warn!(id, %error, "the copy of a sent mail could not be stored yet");
            }
            self.tell(ScheduleEvent::Changed);
        }
    }

    /// The new Message-ID if the provider gave it one, and whether Microsoft Graph took it.
    async fn deliver(&self, id: DraftId, time: i64) -> Result<(Option<String>, bool), Refusal> {
        let broken = |error: ApiError| Refusal { error, recipients: vec![] };
        let (parting, by_graph) = self.compose.hand_over(id, time).await?;
        let leaving =
            self.context.db.run_synced(move |tx| store::advance(tx, id, Step::Sending, Step::Leaving)).await.map_err(broken)?;
        if !leaving {
            return Err(broken(ApiError::internal("the mail is not in the outbox any more")));
        }
        Ok((parting.finish().await?, by_graph))
    }

    async fn is_sent(&self, id: DraftId, new_id: Option<String>, by_graph: bool) -> ApiResult<()> {
        let account = self.context.db.run_synced(move |tx| {
            if store::has_left(tx, id, new_id.as_deref(), by_graph)? {
                store::remember(tx, id)?;
            }
            store::account(tx, id)
        });
        if let Some(account) = account.await? {
            self.tell(ScheduleEvent::Sent { id, account, unconfirmed: by_graph });
        }
        self.wake.notify_one();
        Ok(())
    }

    /// The own copy goes to the sent folder, and the mail out of here.
    async fn file(&self, id: DraftId) -> ApiResult<()> {
        let _one = self.filing.lock().await;
        let Some(sent) = self.context.db.run(move |tx| store::sent(tx, id)).await? else { return Ok(()) };
        let mail = self.compose.file_sent(id, sent).await?;
        let done = move |tx: &rusqlite::Transaction<'_>| {
            if let Some(mail) = mail {
                store::set_mail(tx, id, mail)?;
            }
            store::remove(tx, id)
        };
        self.context.db.run(done).await
    }

    /// Mails that had left when Parcel ended, or whose copy could not be stored.
    async fn file_leftovers(&self) {
        for id in self.context.db.run(store::all_sent).await.unwrap_or_default() {
            if let Err(error) = self.file(id).await {
                tracing::warn!(id, %error, "the copy of a sent mail is still missing");
            }
        }
    }

    async fn is_refused(&self, id: DraftId, refusal: &Refusal) -> ApiResult<()> {
        let code = refusal.error.code;
        tracing::warn!(id, error = %refusal.error, "a mail could not leave");
        let (time, recipients) = (now(), refusal.recipients.clone());
        let noted = self.context.db.run(move |tx| {
            let Some(account) = store::account(tx, id)? else { return Ok(None) };
            let (right_away, tries, send_at) = store::tries(tx, id)?;
            let next = pause(code, tries, time - send_at).map(|pause| time + pause);
            store::fail(tx, id, code, &recipients, next)?;
            Ok(Some((account, right_away, tries, next.is_some())))
        });
        let Some((account, right_away, tries, again)) = noted.await? else { return Ok(()) };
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

/// Milliseconds until the next try, if trying again can help at all. `late` is how long the mail should be gone.
fn pause(code: ErrorCode, tries: u32, late: i64) -> Option<i64> {
    let passing = NO_CONNECTION.contains(&code)
        || matches!(
            code,
            // A hotel that wants a click first looks like a wrong certificate.
            ErrorCode::ProviderBusy | ErrorCode::BridgeNotRunning | ErrorCode::TlsFailed | ErrorCode::CertificateUntrusted
            // The disk is full.
            | ErrorCode::Storage
        );
    let pause = PAUSES.get(tries.saturating_sub(1) as usize).or(PAUSES.last())?;
    (passing && (tries < MOST_TRIES || late < LONGEST)).then_some(pause * 60_000)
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
            "pause" => answer(self.stop_mail(read::<PlannedRef>(params)?.id, Stop::Pause).await?),
            "take_back" => answer(self.stop_mail(read::<PlannedRef>(params)?.id, Stop::TakeBack).await?),
            "remove" => answer(self.stop_mail(read::<PlannedRef>(params)?.id, Stop::Remove).await?),
            "dismiss" => answer(self.dismiss(read::<DismissReminder>(params)?.id).await?),
            "remind" => answer(self.remind(read(params)?).await?),
            _ => Err(unknown_method(self.name(), method)),
        }
    }

    async fn start(&self) -> ApiResult<()> {
        self.context.db.run(|tx| store::recover(tx, now())).await?;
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
        if let Err(error) = farewell.await {
            tracing::warn!(%error, "the outbox could not be emptied");
        }
    }

    fn farewell(&self) -> Duration {
        if self.context.platform == Platform::Phone { FAREWELL_PHONE } else { FAREWELL }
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
        self.context
            .db
            .run(|tx| {
                let time = now();
                let back = store::is_moving(tx)?.then_some(time + CHECK_BACK);
                Ok([store::next(tx, time)?, back].into_iter().flatten().min())
            })
            .await
    }
}
