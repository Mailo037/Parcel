//! Keeps one task running for every connected mailbox.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use parcel_model::{AccountId, AccountState, ApiError, ApiResult, ErrorCode, Event, MailId};
use rusqlite::{Transaction, params};
use tokio::sync::{Notify, mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::wire::Part;
use super::{lists, mailbox, store};
use crate::Context;
use crate::features::accounts::{Access, Accounts, Proof};
use crate::net::imap::{self, Session};

/// What the mail feature needs from whoever knows the mailboxes.
#[async_trait]
pub trait Mailboxes: Send + Sync {
    /// The mailboxes to keep in sync. The number changes when a connection has to be opened anew.
    async fn connected(&self) -> ApiResult<Vec<(AccountId, u64)>>;
    /// Wakes up when `connected` has a new answer.
    fn watch(&self) -> watch::Receiver<u64>;
    async fn access(&self, id: &AccountId) -> ApiResult<Access>;
    /// The server refused the token from `access`. The next one has to be a new one.
    async fn forget_token(&self, id: &AccountId);
    async fn set_state(&self, id: &AccountId, state: AccountState) -> ApiResult<()>;
    async fn set_unread(&self, id: &AccountId, unread: u32) -> ApiResult<()>;
}

#[async_trait]
impl Mailboxes for Accounts {
    async fn connected(&self) -> ApiResult<Vec<(AccountId, u64)>> {
        self.connected().await
    }
    fn watch(&self) -> watch::Receiver<u64> {
        self.watch()
    }
    async fn access(&self, id: &AccountId) -> ApiResult<Access> {
        self.access(id).await
    }
    async fn forget_token(&self, id: &AccountId) {
        self.forget_token(id).await;
    }
    async fn set_state(&self, id: &AccountId, state: AccountState) -> ApiResult<()> {
        self.set_state(id, state).await
    }
    async fn set_unread(&self, id: &AccountId, unread: u32) -> ApiResult<()> {
        self.set_unread(id, unread).await
    }
}

/// How long Parcel waits for what. Tests are less patient.
#[derive(Debug, Clone)]
pub struct Pace {
    /// How long one IDLE lasts. Servers allow 29 minutes, many routers forget a silent connection sooner.
    pub idle: Duration,
    /// How often the inbox is looked at when the server cannot tell about new mail.
    pub poll: Duration,
    /// How often all folders are looked at.
    pub round: Duration,
    /// The first pause after a lost connection. It doubles each time up to `longest_pause`.
    pub pause: Duration,
    pub longest_pause: Duration,
    /// A connection that lasted this long was a good one.
    pub steady: Duration,
    /// The pause after the server refused a change twice, and the first one while it is in trouble.
    pub refusal: Duration,
    /// How long the provider gets to put a sent mail into its folder by itself.
    pub own_copy: Duration,
    /// How long new mail waits for more of its text, in which there may be a code. After that it comes without.
    pub haste: Duration,
    /// How long after the start mail comes back whose time is over.
    pub greeting: Duration,
    /// How often somebody looks at the clock while snoozed mail waits.
    pub glance: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            idle: Duration::from_secs(9 * 60),
            poll: Duration::from_secs(60),
            round: Duration::from_secs(5 * 60),
            pause: Duration::from_secs(3),
            longest_pause: Duration::from_secs(5 * 60),
            steady: Duration::from_secs(60),
            refusal: Duration::from_secs(20),
            own_copy: Duration::from_secs(45),
            haste: Duration::from_secs(5),
            greeting: Duration::from_secs(1),
            glance: Duration::from_secs(30),
        }
    }
}

/// What the task of a mailbox can be asked to do.
pub enum Ask {
    /// There is something new in the queue.
    Send,
    /// Look for new mail. The answer comes when it is in the lists.
    Look(Option<oneshot::Sender<ApiResult<()>>>),
    /// Load the first words of these mails.
    Peek(Vec<MailId>),
    Load(Load),
}

/// A piece of a mail that somebody waits for.
pub enum Load {
    Section { mail: MailId, section: String, from: u32, length: u32, reply: oneshot::Sender<ApiResult<Vec<u8>>> },
    Structure { mail: MailId, reply: oneshot::Sender<ApiResult<Option<Part>>> },
}

impl Load {
    pub fn mail(&self) -> MailId {
        match self {
            Load::Section { mail, .. } | Load::Structure { mail, .. } => *mail,
        }
    }

    pub fn fail(self, error: ApiError) {
        match self {
            Load::Section { reply, .. } => drop(reply.send(Err(error))),
            Load::Structure { reply, .. } => drop(reply.send(Err(error))),
        }
    }
}

/// What all parts of the feature share.
pub struct Shared {
    pub context: Context,
    pub mailboxes: Arc<dyn Mailboxes>,
    pub pace: Pace,
    /// Snoozed mail has another time than before.
    pub snoozed: Notify,
    /// Held while mail comes back, until everybody was told.
    pub returning: tokio::sync::Mutex<()>,
    tasks: Mutex<HashMap<AccountId, Task>>,
    unread: Mutex<HashMap<AccountId, u32>>,
}

struct Task {
    number: u64,
    line: mpsc::UnboundedSender<Ask>,
    handle: JoinHandle<()>,
}

/// How long the interface waits for the server at most.
const PATIENCE: Duration = Duration::from_secs(90);

impl Shared {
    pub fn new(context: Context, mailboxes: Arc<dyn Mailboxes>, pace: Pace) -> Arc<Self> {
        Arc::new(Self {
            context,
            mailboxes,
            pace,
            snoozed: Notify::new(),
            returning: tokio::sync::Mutex::new(()),
            tasks: Mutex::default(),
            unread: Mutex::default(),
        })
    }

    pub async fn db<T, F>(&self, work: F) -> ApiResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    {
        self.context.db.run(work).await
    }

    pub async fn sign_in(&self, account: &AccountId) -> ApiResult<(Access, Session)> {
        let mut renewed = false;
        loop {
            let access = self.mailboxes.access(account).await?;
            match imap::sign_in(&access.servers, &access.proof, access.trusted_certificate.as_deref()).await {
                Ok(session) => return Ok((access, session)),
                // Providers end a token before its time, for example after a new password.
                Err(error) if error.code == ErrorCode::SignInFailed && matches!(access.proof, Proof::Token(_)) && !renewed => {
                    self.mailboxes.forget_token(account).await;
                    renewed = true;
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// Hands something to the task of a mailbox. Answers false when there is none.
    pub fn ask(&self, account: &str, ask: Ask) -> bool {
        self.tasks.lock().unwrap().get(account).is_some_and(|task| task.line.send(ask).is_ok())
    }

    /// Whether this mailbox is connected.
    pub fn has(&self, account: &str) -> bool {
        self.tasks.lock().unwrap().contains_key(account)
    }

    /// Asks for a piece of a mail and waits for it.
    pub async fn load<T>(&self, account: &str, ask: impl FnOnce(oneshot::Sender<ApiResult<T>>) -> Load) -> ApiResult<T> {
        let (reply, answer) = oneshot::channel();
        if !self.ask(account, Ask::Load(ask(reply))) {
            return Err(ErrorCode::Offline.into());
        }
        match timeout(PATIENCE, answer).await {
            Ok(Ok(result)) => result,
            // The task was replaced meanwhile.
            Ok(Err(_)) => Err(ErrorCode::Offline.into()),
            Err(_) => Err(ErrorCode::Timeout.into()),
        }
    }

    /// Looks for new mail now, in one mailbox or in all, and waits for it. The first error is returned
    /// after every mailbox had its turn.
    pub async fn look(&self, only: Option<&AccountId>) -> ApiResult<()> {
        let accounts: Vec<AccountId> = match only {
            Some(account) if !self.has(account) => {
                return Err(ApiError::not_found(format!("no such mailbox: {account}")));
            }
            Some(account) => vec![account.clone()],
            None => self.tasks.lock().unwrap().keys().cloned().collect(),
        };
        let mut answers = vec![];
        for account in accounts {
            let (reply, answer) = oneshot::channel();
            if self.ask(&account, Ask::Look(Some(reply))) {
                answers.push(answer);
            }
        }
        let end = tokio::time::Instant::now() + PATIENCE;
        let mut result = Ok(());
        for answer in answers {
            result = result.and(match tokio::time::timeout_at(end, answer).await {
                Ok(Ok(looked)) => looked,
                Ok(Err(_)) => Ok(()),
                Err(_) => Err(ErrorCode::Timeout.into()),
            });
        }
        result
    }

    /// Tells everybody that the mail of this mailbox changed.
    pub async fn changed(&self, account: &AccountId) {
        let owner = account.clone();
        match self.db(move |tx| lists::unread(tx, &owner)).await {
            Ok(unread) => {
                let before = self.unread.lock().unwrap().insert(account.clone(), unread);
                if before != Some(unread)
                    && let Err(error) = self.mailboxes.set_unread(account, unread).await
                {
                    tracing::warn!(%account, %error, "the number of unread mails was not saved");
                }
            }
            Err(error) => tracing::warn!(%account, %error, "unread mails could not be counted"),
        }
        self.context.emit(Event::MailChanged { account: account.clone() });
    }

    /// Something was changed here. Shows it and has it sent.
    pub async fn sent_later(&self, accounts: impl IntoIterator<Item = AccountId>) {
        for account in accounts {
            self.changed(&account).await;
            self.ask(&account, Ask::Send);
        }
    }

    /// Starts and ends tasks until they fit to the connected mailboxes.
    async fn fit(self: &Arc<Self>) -> ApiResult<()> {
        let connected = self.mailboxes.connected().await?;
        let numbers: HashMap<&AccountId, u64> = connected.iter().map(|(account, number)| (account, *number)).collect();
        let old: Vec<Task> = {
            let mut tasks = self.tasks.lock().unwrap();
            let outdated: Vec<AccountId> = tasks
                .iter()
                .filter(|(account, task)| numbers.get(account) != Some(&task.number))
                .map(|(account, _)| account.clone())
                .collect();
            outdated.iter().filter_map(|account| tasks.remove(account)).collect()
        };
        for task in old {
            end(task).await;
        }
        let mut accounts: Vec<AccountId> = vec![];
        for (account, number) in connected {
            accounts.push(account.clone());
            let mut tasks = self.tasks.lock().unwrap();
            tasks.entry(account.clone()).or_insert_with(|| {
                let (line, asks) = mpsc::unbounded_channel();
                let handle = tokio::spawn(mailbox::run(self.clone(), account, line.clone(), asks));
                Task { number, line, handle }
            });
        }
        let removed = self
            .db(move |tx| {
                for account in &accounts {
                    tx.execute("INSERT OR IGNORE INTO mail_boxes (account) VALUES (?1)", params![account])?;
                }
                let known: Vec<AccountId> = tx
                    .prepare("SELECT account FROM mail_boxes")?
                    .query_map([], |row| row.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                Ok(known.into_iter().filter(|account| !accounts.contains(account)).collect::<Vec<_>>())
            })
            .await?;
        let forgotten = !removed.is_empty();
        for account in removed {
            self.unread.lock().unwrap().remove(&account);
            let owner = account.clone();
            while self
                .db({
                    let owner = owner.clone();
                    move |tx| store::forget(tx, &owner)
                })
                .await?
            {}
            self.context.emit(Event::MailChanged { account });
        }
        if forgotten {
            self.context.db.empty_journal().await?;
        }
        Ok(())
    }

    /// Starts a task for every mailbox and stays to follow the changes.
    pub async fn keep(self: Arc<Self>) -> JoinHandle<()> {
        let mut changes = self.mailboxes.watch();
        changes.mark_unchanged();
        let mut result = self.fit().await;
        tokio::spawn(async move {
            loop {
                match &result {
                    Ok(()) => {
                        if changes.changed().await.is_err() {
                            return;
                        }
                    }
                    Err(error) => {
                        tracing::error!(%error, "the mailboxes could not be read");
                        let _ = timeout(self.pace.pause, changes.changed()).await;
                    }
                }
                changes.mark_unchanged();
                result = self.fit().await;
            }
        })
    }

    pub async fn stop(&self) {
        let tasks: Vec<Task> = self.tasks.lock().unwrap().drain().map(|(_, task)| task).collect();
        for task in tasks {
            end(task).await;
        }
    }
}

async fn end(task: Task) {
    task.handle.abort();
    let _ = task.handle.await;
}

/// Milliseconds since 1970.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as i64)
}
