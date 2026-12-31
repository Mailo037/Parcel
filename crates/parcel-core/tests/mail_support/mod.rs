//! What every test of the mail feature needs: Parcel with mailboxes that point to a server on this computer.
#![allow(dead_code, reason = "not every test file needs all of it")]

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use parcel_core::features::accounts::{Access, Proof};
use parcel_core::features::mail::{MailFeature, Mailboxes, Pace};
use parcel_core::model::{
    Account, AccountId, AccountState, ApiError, ApiResult, Color, Event, MailEvent, MailId, MailPage, MailRow, Stamp, View,
    ViewCount,
};
use parcel_core::{Context, Db, Feature, MemorySecrets, OauthClients, Platform};
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::{Instant, sleep};

pub const PASSWORD: &str = "s3cret";

/// Mailboxes without a database.
#[derive(Default)]
pub struct Boxes {
    list: Mutex<Vec<(AccountId, u64, u16)>>,
    changes: watch::Sender<u64>,
    states: Mutex<HashMap<AccountId, Vec<AccountState>>>,
    unread: Mutex<HashMap<AccountId, u32>>,
    /// Whether the provider wants to know who is asking.
    pub needs_id: AtomicBool,
    /// The mailboxes sign in with a token instead of the password.
    pub tokens: AtomicBool,
    /// How many tokens were thrown away.
    pub forgotten: AtomicUsize,
}

impl Boxes {
    /// Mailboxes on this computer. The name of a mailbox is also its user name.
    pub fn new(boxes: &[(&str, u16)]) -> Arc<Self> {
        let new = Self::default();
        *new.list.lock().unwrap() = boxes.iter().map(|(name, port)| (name.to_string(), 1, *port)).collect();
        Arc::new(new)
    }

    pub fn remove(&self, name: &str) {
        self.list.lock().unwrap().retain(|(id, ..)| id != name);
        self.changes.send_modify(|number| *number += 1);
    }

    /// The person signed in again.
    pub fn renew(&self, name: &str) {
        for (id, number, _) in self.list.lock().unwrap().iter_mut() {
            *number += u64::from(id == name);
        }
        self.changes.send_modify(|number| *number += 1);
    }

    /// How the mailbox was doing, in order.
    pub fn states(&self, name: &str) -> Vec<AccountState> {
        self.states.lock().unwrap().get(name).cloned().unwrap_or_default()
    }

    pub fn state(&self, name: &str) -> Option<AccountState> {
        self.states(name).pop()
    }

    pub fn unread(&self, name: &str) -> Option<u32> {
        self.unread.lock().unwrap().get(name).copied()
    }
}

#[async_trait]
impl Mailboxes for Boxes {
    async fn connected(&self) -> ApiResult<Vec<(AccountId, u64)>> {
        Ok(self.list.lock().unwrap().iter().map(|(id, number, _)| (id.clone(), *number)).collect())
    }

    fn watch(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    async fn access(&self, id: &AccountId) -> ApiResult<Access> {
        let port = self.list.lock().unwrap().iter().find(|(name, ..)| name == id).map(|(.., port)| *port);
        let port = port.ok_or_else(|| ApiError::not_found("no such mailbox"))?;
        let token = self.tokens.load(Ordering::Relaxed);
        let here = json!({ "host": "127.0.0.1", "port": port, "security": "none" });
        Ok(Access {
            account: Account {
                id: id.clone(),
                name: id.clone(),
                address: address(id),
                sender_name: String::new(),
                provider: "other".into(),
                stamp: Stamp::Home,
                color: Color::Blue,
                state: AccountState::Offline,
                unread: 0,
            },
            servers: serde_json::from_value(json!({ "imap": here, "smtp": here, "user_name": id })).unwrap(),
            proof: if token { Proof::Token("token".into()) } else { Proof::Password(PASSWORD.into()) },
            trusted_certificate: None,
            needs_id: self.needs_id.load(Ordering::Relaxed),
        })
    }

    async fn forget_token(&self, _id: &AccountId) {
        self.forgotten.fetch_add(1, Ordering::Relaxed);
    }

    async fn set_state(&self, id: &AccountId, state: AccountState) -> ApiResult<()> {
        let mut states = self.states.lock().unwrap();
        let states = states.entry(id.clone()).or_default();
        if states.last() != Some(&state) {
            states.push(state);
        }
        Ok(())
    }

    async fn set_unread(&self, id: &AccountId, unread: u32) -> ApiResult<()> {
        self.unread.lock().unwrap().insert(id.clone(), unread);
        Ok(())
    }
}

pub fn address(name: &str) -> String {
    format!("{name}@x.example")
}

/// Short pauses after a mistake, but nothing that finds a change only because time went by.
pub fn pace() -> Pace {
    let long = Duration::from_secs(600);
    Pace {
        idle: long,
        poll: long,
        round: long,
        pause: Duration::from_millis(30),
        longest_pause: Duration::from_millis(200),
        steady: Duration::from_secs(2),
        refusal: Duration::from_millis(30),
        own_copy: Duration::from_millis(300),
        haste: Duration::from_secs(60),
        greeting: Duration::from_millis(30),
        glance: long,
    }
}

/// A running mail feature.
pub struct Parcel {
    pub mail: Arc<MailFeature>,
    pub boxes: Arc<Boxes>,
    pub db: Db,
    events: Arc<Mutex<Vec<Event>>>,
}

impl Parcel {
    pub async fn open(boxes: &Arc<Boxes>) -> Self {
        Self::with(boxes, Db::in_memory().unwrap(), pace()).await
    }

    pub async fn with(boxes: &Arc<Boxes>, db: Db, pace: Pace) -> Self {
        let context = Context::new(db.clone(), Arc::new(MemorySecrets::default()), Platform::Desktop, OauthClients::default());
        let events = Arc::new(Mutex::new(vec![]));
        let (mut news, heard) = (context.events(), events.clone());
        tokio::spawn(async move {
            while let Ok(event) = news.recv().await {
                heard.lock().unwrap().push(event);
            }
        });
        let mail = MailFeature::with_pace(context, boxes.clone(), pace);
        db.migrate(mail.name(), mail.migrations()).unwrap();
        mail.start().await.unwrap();
        Self { mail, boxes: boxes.clone(), db, events }
    }

    pub async fn call(&self, method: &str, params: Value) -> ApiResult<Value> {
        self.mail.call(method, params).await
    }

    /// Every mail of a view, read page by page.
    pub async fn list(&self, view: View) -> Vec<MailRow> {
        let mut mails = vec![];
        let mut cursor = Value::Null;
        loop {
            let page = self.call("list", json!({ "view": view, "cursor": cursor, "limit": 200 })).await.unwrap();
            let page: MailPage = serde_json::from_value(page).unwrap();
            mails.extend(page.mails);
            match page.next {
                Some(next) => cursor = next.into(),
                None => return mails,
            }
        }
    }

    /// The numbers of the letters in a view, see [`letter`].
    pub async fn letters(&self, view: View) -> Vec<i64> {
        self.list(view).await.iter().map(number).collect()
    }

    /// Waits until exactly these letters are in the view.
    pub async fn shows(&self, view: View, letters: &[i64]) {
        until(&format!("{letters:?} in {view:?}"), async || self.letters(view).await == letters).await;
    }

    pub async fn row(&self, view: View, letter: i64) -> MailRow {
        let found = self.list(view).await.into_iter().find(|row| number(row) == letter);
        found.unwrap_or_else(|| panic!("letter {letter} is not in {view:?}"))
    }

    pub async fn id(&self, view: View, letter: i64) -> MailId {
        self.row(view, letter).await.id
    }

    pub async fn move_to(&self, id: MailId, to: &str) {
        self.call("move", json!({ "ids": [id], "to": to })).await.unwrap();
    }

    pub async fn count(&self, account: &str, view: View) -> (u32, u32) {
        let counts: Vec<ViewCount> = serde_json::from_value(self.call("counts", Value::Null).await.unwrap()).unwrap();
        let count = counts.iter().find(|count| count.account == account && count.view == view).unwrap();
        (count.total, count.unread)
    }

    /// Every mail that was announced as new, once for each time.
    pub fn arrived(&self) -> Vec<MailId> {
        self.arrivals().into_iter().flat_map(|(_, ids)| ids).collect()
    }

    /// The same, event by event.
    pub fn arrivals(&self) -> Vec<(AccountId, Vec<MailId>)> {
        let read = |event: &Event| match event {
            Event::MailArrived { account, ids } => Some((account.clone(), ids.clone())),
            _ => None,
        };
        self.events.lock().unwrap().iter().filter_map(read).collect()
    }

    /// Waits for the word about so many new mails. It comes a moment after the mails are in the lists.
    pub async fn announced(&self, count: usize) -> Vec<MailId> {
        until(&format!("the word about {count} new mails"), async || self.arrived().len() >= count).await;
        self.arrived()
    }

    /// Every mail with a change that the server refused for good, once for each time.
    pub fn refused(&self) -> Vec<MailId> {
        let read = |event: &Event| match event {
            Event::Feature { name, data } if name == "mail" => serde_json::from_value(data.clone()).unwrap(),
            _ => MailEvent::Refused { account: String::new(), ids: vec![] },
        };
        self.events.lock().unwrap().iter().map(read).flat_map(|MailEvent::Refused { ids, .. }| ids).collect()
    }

    /// Waits until the first download is over and the server knows every change.
    pub async fn settled(&self) {
        let open = "SELECT 'changes ' || count(*) || ', headers ' || (SELECT count(*) FROM mail_rest WHERE state IN (0, 1, 3))
                      || ', unread folders ' || (SELECT count(*) FROM mail_folders WHERE validity IS NULL)
                      || ', mails without a place ' || (SELECT count(*) FROM mails WHERE uid IS NULL)
                      || ', folders ' || EXISTS (SELECT 1 FROM mail_folders) FROM mail_queue";
        let end = Instant::now() + PATIENCE;
        loop {
            let boxes: Vec<AccountId> = self.boxes.list.lock().unwrap().iter().map(|(id, ..)| id.clone()).collect();
            let ready = boxes.iter().all(|id| self.boxes.state(id) == Some(AccountState::Ready));
            let open = self.db.run(move |tx| tx.query_row(open, [], |row| row.get::<_, String>(0))).await.unwrap();
            if ready && open == "changes 0, headers 0, unread folders 0, mails without a place 0, folders 1" {
                return;
            }
            assert!(Instant::now() < end, "still open: {open}. Ready: {ready}");
            sleep(Duration::from_millis(15)).await;
        }
    }

    pub async fn close(self) -> Db {
        self.mail.stop().await;
        self.db
    }
}

const PATIENCE: Duration = Duration::from_secs(20);

/// Waits for something that takes a moment.
pub async fn until(what: &str, mut check: impl AsyncFnMut() -> bool) {
    let end = Instant::now() + PATIENCE;
    while !check().await {
        assert!(Instant::now() < end, "waited too long for: {what}");
        sleep(Duration::from_millis(15)).await;
    }
}

/// Gives something time to happen that must not happen.
pub async fn a_moment() {
    sleep(Duration::from_millis(400)).await;
}

/// 5 January 2026.
const START: i64 = 1_767_571_200_000;

/// When a letter was written, as `05-Jan-2026 00:07:00 +0000`. Each one is a minute newer than the one before.
pub fn date(letter: i64) -> String {
    format!("{:02}-Jan-2026 {:02}:{:02}:00 +0000", 5 + letter / 1440, letter / 60 % 24, letter % 60)
}

/// A mail that is told apart by its date. That works in every list, also when nothing reads the mail itself.
pub fn letter(number: i64) -> Vec<u8> {
    mail(number, &format!("Message-ID: <{number}@y.example>\r\nFrom: Bea <bea@y.example>\r\nTo: ana@x.example\r\n"))
}

/// A mail with these lines in its header. No two have the same size, because without a Message-ID that is
/// what tells them apart.
pub fn mail(number: i64, header: &str) -> Vec<u8> {
    let mut mail = format!(
        "Date: {}\r\n{header}Subject: Letter {number}\r\n\r\nWords of letter {number}.\r\n",
        date(number).replace('-', " ")
    );
    let size = 600 + number as usize * 2;
    assert!(mail.len() + 2 <= size);
    while mail.len() + 2 < size {
        let line = (size - mail.len() - 2).min(72);
        mail.push_str(&".".repeat(line.saturating_sub(2)));
        mail.push_str(if line >= 2 { "\r\n" } else { "." });
    }
    mail.push_str("\r\n");
    mail.into_bytes()
}

pub fn number(row: &MailRow) -> i64 {
    (row.date - START) / 60_000
}
