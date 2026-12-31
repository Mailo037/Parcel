//! The task of one mailbox: connects, keeps the connection busy with what matters most, connects again.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::convert::Infallible;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::FutureExt;
use parcel_model::{AccountId, AccountState, ApiError, ApiResult, ErrorCode, MailId};
use tokio::sync::{Notify, mpsc, oneshot};
use tokio::time::{Instant, sleep, sleep_until, timeout};

use super::keeper::{Ask, Load, Pace, Shared, now};
use super::store::{self, Folder};
use super::wire::{self, Can, Opened};
use super::{queue, watch};
use crate::net::imap::{Session, exec};

/// After so many steps of the queue it is time for a look.
const STEPS: u32 = 20;

/// Pauses that get longer, with a little randomness so that not everybody comes back at the same time.
pub struct Pause {
    first: Duration,
    longest: Duration,
    current: Duration,
}

impl Pause {
    pub fn new(first: Duration, longest: Duration) -> Self {
        Self { first, longest, current: first }
    }

    /// After a lost connection.
    pub fn to_connect(pace: &Pace) -> Self {
        Self::new(pace.pause, pace.longest_pause)
    }

    pub fn next(&mut self) -> Duration {
        let pause = self.current;
        self.current = (pause * 2).min(self.longest);
        let dice = f64::from(getrandom::u32().unwrap_or(u32::MAX / 2)) / f64::from(u32::MAX);
        pause.mul_f64(0.75 + dice / 2.0)
    }

    pub fn reset(&mut self) {
        self.current = self.first;
    }
}

/// What a mailbox still has to do. It survives a lost connection.
#[derive(Default)]
pub struct Todo {
    /// Pieces of mails that somebody waits for, and whether they were tried before.
    pub loads: VecDeque<(Load, bool)>,
    /// The same, for mails whose number is not known right now. Their turn comes after the next look.
    pub later: Vec<Load>,
    pub look: bool,
    /// Who wants to know when the look is over.
    pub lookers: Vec<oneshot::Sender<ApiResult<()>>>,
    pub peeks: BTreeSet<MailId>,
    /// Mails whose text the server does not hand out.
    pub unreadable: HashSet<MailId>,
    /// Mails with a change that was given up, and that nobody was told about yet.
    pub refused: Vec<MailId>,
}

impl Todo {
    pub fn note(&mut self, ask: Ask) {
        match ask {
            // The queue is always looked at.
            Ask::Send => {}
            Ask::Look(looker) => {
                self.look = true;
                self.lookers.extend(looker);
            }
            Ask::Peek(mails) => self.peeks.extend(mails),
            Ask::Load(load) => self.loads.push_back((load, false)),
        }
    }

    /// Nobody has to wait for something that does not come.
    fn fail(&mut self, error: &ApiError) {
        for load in self.loads.drain(..).map(|(load, _)| load).chain(self.later.drain(..)) {
            load.fail(error.clone());
        }
        for looker in self.lookers.drain(..) {
            let _ = looker.send(Err(error.clone()));
        }
        self.peeks.clear();
    }
}

pub async fn run(
    shared: Arc<Shared>,
    account: AccountId,
    line: mpsc::UnboundedSender<Ask>,
    mut asks: mpsc::UnboundedReceiver<Ask>,
) {
    let mut todo = Todo::default();
    let mut pause = Pause::to_connect(&shared.pace);
    // Failures since the last good connection.
    let mut failures = 0;
    loop {
        let started = Instant::now();
        let mut signed_in = false;
        let session = session(&shared, &account, &line, &mut asks, &mut todo, &mut signed_in);
        // An answer can be so odd that the parser gives up with a panic. Then the connection is broken, no more.
        let error = match AssertUnwindSafe(session).catch_unwind().await {
            Ok(Err(error)) => error,
            Err(_) => ApiError::internal("the sync of a mailbox panicked"),
        };
        tracing::debug!(%account, %error, signed_in, "the connection ended");
        if signed_in && started.elapsed() >= shared.pace.steady {
            pause.reset();
            failures = 0;
        }
        failures += 1;
        if signed_in && failures == 1 {
            // Providers end a connection when its token runs out. That is nothing to tell anybody.
            continue;
        }
        let give_up = sign_in_refused(&error);
        set_state(&shared, &account, state_after(&error)).await;
        todo.fail(&error);
        let mut wait = std::pin::pin!(sleep(pause.next()));
        loop {
            tokio::select! {
                () = &mut wait, if !give_up => break,
                Some(ask) = asks.recv() => {
                    todo.note(ask);
                    if give_up || todo.lookers.is_empty() {
                        // Another try with a refused password could lock the account. Only a new sign-in helps.
                        todo.fail(&error);
                    } else {
                        break;
                    }
                }
            }
        }
    }
}

/// Whether only the person can help, with a new sign-in.
pub fn sign_in_refused(error: &ApiError) -> bool {
    state_after(error) == AccountState::SignInNeeded
}

fn state_after(error: &ApiError) -> AccountState {
    match error.code {
        ErrorCode::SignInFailed | ErrorCode::AppPasswordNeeded | ErrorCode::OauthFailed => AccountState::SignInNeeded,
        // Without a network it is mostly the name of the server that cannot be found.
        ErrorCode::Offline | ErrorCode::ServerUnreachable | ErrorCode::Timeout => AccountState::Offline,
        code => AccountState::Failed { code },
    }
}

async fn set_state(shared: &Shared, account: &AccountId, state: AccountState) {
    if let Err(error) = shared.mailboxes.set_state(account, state).await {
        tracing::warn!(%account, %error, "the state of a mailbox was not saved");
    }
}

/// One connection from beginning to end. It only ends with an error.
async fn session(
    shared: &Arc<Shared>,
    account: &AccountId,
    line: &mpsc::UnboundedSender<Ask>,
    asks: &mut mpsc::UnboundedReceiver<Ask>,
    todo: &mut Todo,
    signed_in: &mut bool,
) -> ApiResult<Infallible> {
    let (access, mut session) = shared.sign_in(account).await?;
    let can = wire::greet(&mut session, access.needs_id).await?;
    *signed_in = true;
    let watching = AtomicBool::new(false);
    let ready = Notify::new();
    let host = access.servers.imap.host.as_str();
    let mut worker = Worker {
        shared,
        account,
        address: access.account.address.clone(),
        keeps_sent: can.gmail || ["outlook.office365.com", "imap-mail.outlook.com"].contains(&host),
        session,
        can,
        asks,
        todo,
        watching: &watching,
        ready: &ready,
        state: None,
        open: None,
        renewed: None,
        closed: vec![],
        trouble: Pause::new(shared.pace.refusal, shared.pace.round),
        strikes: 0,
        sent: 0,
        round: VecDeque::new(),
        round_started: 0,
        next_round: Instant::now(),
        next_look: Instant::now(),
        untidy: false,
        untold: None,
        checking: None,
        odd: HashMap::new(),
    };
    let news = async {
        // The first look at the inbox is more important than a second connection.
        ready.notified().await;
        let (mut worked, mut refusals) = (false, 0);
        loop {
            let started = Instant::now();
            if watch::watch(shared, account, line, &watching).await.is_ok() {
                break;
            }
            if started.elapsed() >= shared.pace.steady {
                (worked, refusals) = (true, 0);
            }
            refusals += 1;
            match (refusals, worked) {
                // Many servers use the same words when they are in trouble, and the first connection still works.
                (1, _) => sleep(shared.pace.round).await,
                // The password may have changed. This connection does not notice, but a new one does.
                (_, true) => return Err(ApiError::with(ErrorCode::Offline, "the second connection was refused")),
                // The same sign-in worked for this connection, so the server only wants one.
                (_, false) => break,
            }
        }
        std::future::pending().await
    };
    tokio::select! {
        end = worker.serve() => end,
        end = news => end,
    }
}

/// Whether a folder is ready for commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    Open,
    /// The numbers of its mails changed. What was planned for it is void.
    Renewed,
    /// The server does not open it.
    Closed,
}

pub struct Worker<'a> {
    pub shared: &'a Arc<Shared>,
    pub account: &'a AccountId,
    pub address: String,
    /// The provider puts sent mail into its folder by itself.
    pub keeps_sent: bool,
    pub session: Session,
    pub can: Can,
    asks: &'a mut mpsc::UnboundedReceiver<Ask>,
    pub todo: &'a mut Todo,
    watching: &'a AtomicBool,
    ready: &'a Notify,
    state: Option<AccountState>,
    /// The folder that is open.
    pub open: Option<i64>,
    /// A folder in which all numbers changed. It has to be read again before anything else.
    renewed: Option<i64>,
    /// Folders that the server does not open, or does not hand out mail from. The next look tries it again.
    pub closed: Vec<i64>,
    /// Until that look.
    pub trouble: Pause,
    /// How many changes in a row were refused because the server is in trouble.
    pub strikes: u32,
    /// How many steps of the queue were sent since the last look between them.
    pub sent: u32,
    /// Folders that still have to be looked at.
    pub round: VecDeque<i64>,
    /// When all folders were started to be looked at, in milliseconds since 1970.
    pub round_started: i64,
    pub next_round: Instant,
    pub next_look: Instant,
    /// Folders were looked at, and lost mail may have to be deleted.
    pub untidy: bool,
    /// Since when the interface was not told about older mail that came in.
    pub untold: Option<Instant>,
    /// The folder whose flags are compared one by one, and how far that got.
    pub checking: Option<(i64, u32)>,
    /// Folders in which the server counts differently, and by how much.
    pub odd: HashMap<i64, i64>,
}

impl Worker<'_> {
    async fn serve(&mut self) -> ApiResult<Infallible> {
        self.find_folders().await?;
        self.start_round().await?;
        loop {
            while let Ok(ask) = self.asks.try_recv() {
                self.todo.note(ask);
            }
            // What a person waits for comes first, what nobody notices comes last.
            let busy = self.read_again().await?
                || self.answer().await?
                || self.look_between().await?
                || self.send_change().await?
                || self.look().await?
                || self.load().await?
                || self.peek().await?
                || self.load_text_ahead().await?
                || self.check_flags().await?;
            if !busy {
                self.wait().await?;
            }
        }
    }

    /// A long queue must hold up neither new mail nor somebody who asks for it.
    async fn look_between(&mut self) -> ApiResult<bool> {
        if self.sent < STEPS {
            return Ok(false);
        }
        self.sent = 0;
        self.todo.look |= !self.watching.load(Ordering::Relaxed) && Instant::now() >= self.next_look;
        self.look().await
    }

    async fn read_again(&mut self) -> ApiResult<bool> {
        let Some(folder) = self.renewed.take() else { return Ok(false) };
        self.look_at(folder).await?;
        Ok(true)
    }

    pub fn inbox_is_watched(&self) {
        self.ready.notify_one();
    }

    pub async fn set_state(&mut self, state: AccountState) {
        if self.state.as_ref() != Some(&state) {
            self.state = Some(state.clone());
            set_state(self.shared, self.account, state).await;
        }
    }

    async fn wait(&mut self) -> ApiResult<()> {
        let (account, closed) = (self.account.clone(), self.closed.clone());
        let due = self.shared.db(move |tx| Ok([queue::next_due(tx, &account)?, store::next_due(tx, &account, &closed)?]));
        let mut until = self.next_round;
        if !self.watching.load(Ordering::Relaxed) {
            until = until.min(self.next_look);
        }
        if let Some(due) = due.await?.into_iter().flatten().min() {
            until = until.min(Instant::now() + Duration::from_millis(due.saturating_sub(now()).max(0) as u64));
        }
        let since = Instant::now();
        tokio::select! {
            () = sleep_until(until) => {
                if !self.watching.load(Ordering::Relaxed) && Instant::now() >= self.next_look {
                    self.todo.look = true;
                }
            }
            Some(ask) = self.asks.recv() => self.todo.note(ask),
        }
        if since.elapsed() > Duration::from_secs(20) {
            // The connection may be dead without anybody noticing, after the computer slept for example.
            // Better to find out now than while somebody waits for a mail.
            timeout(Duration::from_secs(8), exec(&mut self.session, "NOOP", |_| {}))
                .await
                .map_err(|_| ApiError::new(ErrorCode::Timeout))??;
        }
        Ok(())
    }

    /// Asks the server to open a folder. None when it does not want to.
    pub async fn open_folder(&mut self, folder: &Folder) -> ApiResult<Option<Opened>> {
        self.open = None;
        match wire::open(&mut self.session, &folder.name, self.can).await? {
            Ok(opened) => {
                self.closed.retain(|id| *id != folder.id);
                if folder.validity == Some(opened.validity) {
                    self.open = Some(folder.id);
                }
                Ok(Some(opened))
            }
            Err(refusal) if folder.name.eq_ignore_ascii_case("INBOX") => Err(refusal.error),
            Err(refusal) => {
                tracing::warn!(account = %self.account, folder = folder.role.as_str(), error = %refusal.error, "a folder does not open");
                self.leave_out(folder.id);
                Ok(None)
            }
        }
    }

    /// Goes on without this folder for a while.
    pub fn leave_out(&mut self, folder: i64) {
        if !self.closed.contains(&folder) {
            self.closed.push(folder);
        }
        self.next_round = self.next_round.min(Instant::now() + self.trouble.next());
    }

    /// Like [`Worker::at`], but also tries a folder again that did not open before.
    pub async fn at_last(&mut self, folder: &Folder) -> ApiResult<At> {
        self.closed.retain(|id| *id != folder.id);
        self.at(folder).await
    }

    /// Makes sure that commands with numbers of this folder mean what they should.
    pub async fn at(&mut self, folder: &Folder) -> ApiResult<At> {
        if self.open == Some(folder.id) {
            return Ok(At::Open);
        }
        if self.closed.contains(&folder.id) {
            return Ok(At::Closed);
        }
        match self.open_folder(folder).await? {
            None => Ok(At::Closed),
            Some(_) if self.open == Some(folder.id) => Ok(At::Open),
            Some(_) => {
                self.renewed = Some(folder.id);
                Ok(At::Renewed)
            }
        }
    }

    pub async fn folders(&mut self) -> ApiResult<Vec<Folder>> {
        let account = self.account.clone();
        self.shared.db(move |tx| store::folders(tx, &account)).await
    }

    pub async fn folder(&mut self, id: i64) -> ApiResult<Folder> {
        self.shared.db(move |tx| store::folder(tx, id)).await
    }

    /// Loads a piece of a mail that somebody waits for.
    async fn answer(&mut self) -> ApiResult<bool> {
        let Some((load, tried)) = self.todo.loads.pop_front() else { return Ok(false) };
        let mail = load.mail();
        let found = self.shared.db(move |tx| {
            let place = store::place_of(tx, mail)?;
            let waits = matches!(place, Some((folder, None)) if store::waits(tx, folder, now())?);
            Ok((place, waits))
        });
        let (place, waits) = found.await?;
        let (folder, uid) = match place {
            Some((folder, Some(uid))) => (folder, uid),
            Some((folder, None)) if waits || self.closed.contains(&folder) => {
                load.fail(ApiError::with(ErrorCode::Timeout, "the folder does not open right now"));
                return Ok(true);
            }
            Some((_, None)) => {
                self.wait_for_number(load);
                return Ok(true);
            }
            None => {
                load.fail(ApiError::not_found(format!("mail {mail} is not at the server")));
                return Ok(true);
            }
        };
        let folder = self.folder(folder).await?;
        let at = match self.at_last(&folder).await {
            Ok(at) => at,
            Err(error) => {
                // Probably an old connection. One more try with a new one.
                self.try_again(load, tried, &error);
                return Err(error);
            }
        };
        match at {
            At::Open => {}
            At::Renewed => {
                self.wait_for_number(load);
                return Ok(true);
            }
            At::Closed => {
                load.fail(ApiError::with(ErrorCode::Timeout, "the folder does not open right now"));
                return Ok(true);
            }
        }
        match load {
            Load::Section { section, from, length, reply, .. } => {
                match wire::section(&mut self.session, uid, &section, from, length).await {
                    Ok(Ok(Some(piece))) => drop(reply.send(Ok(piece))),
                    Ok(Ok(None)) => drop(reply.send(Err(ApiError::not_found(format!("mail {mail} has no such part"))))),
                    Ok(Err(refusal)) => drop(reply.send(Err(refusal.error))),
                    Err(error) => {
                        self.try_again(Load::Section { mail, section, from, length, reply }, tried, &error);
                        return Err(error);
                    }
                }
            }
            Load::Structure { reply, .. } => match wire::structure(&mut self.session, uid).await {
                Ok(structure) => drop(reply.send(Ok(structure))),
                Err(error) => {
                    // The same answer would break the next connection too.
                    let _ = reply.send(Ok(None));
                    return Err(error);
                }
            },
        }
        Ok(true)
    }

    fn wait_for_number(&mut self, load: Load) {
        self.todo.later.push(load);
        // Then there is an end to the waiting, whatever the server says.
        self.untidy = true;
    }

    fn try_again(&mut self, load: Load, tried: bool, error: &ApiError) {
        if tried {
            load.fail(error.clone());
        } else {
            self.todo.loads.push_front((load, true));
        }
    }
}
