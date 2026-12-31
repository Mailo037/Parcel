//! Received mail: sync with the servers, lists across all mailboxes, reading, moving, marking.
//!
//! | Module    | Job                                                                     |
//! | --------- | ----------------------------------------------------------------------- |
//! | `schema`  | The tables, and how a change and a sync live side by side               |
//! | `lists`   | What the interface reads                                                |
//! | `changes` | What a person does                                                      |
//! | `snooze`  | Mail that comes back later                                              |
//! | `queue`   | Which changes the server does not know yet                              |
//! | `store`   | What the sync writes                                                    |
//! | `keeper`  | One task for every mailbox                                              |
//! | `mailbox` | The task: connects, decides what is next, connects again                |
//! | `sync`    | Its work that brings mail from the server                               |
//! | `send`    | Its work that brings changes to the server                              |
//! | `watch`   | The second connection that waits for new mail                           |
//! | `load`    | The text and the files of a mail                                        |
//! | `wire`    | The IMAP commands                                                       |
//! | `folders` | Which folder has which job                                              |
//! | `people`  | Suggestions for addresses                                               |
//! | `search`  | Finding mail by its words                                               |
//! | `content` | What is inside a mail                                                   |

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use parcel_model::{
    AccountId, ApiError, ApiResult, EraseMail, FolderRole, GetMail, ListMail, Mail, MailId, MailPage, MarkMail, MoveMail, Person,
    RefreshMail, SearchMail, SnoozeMail, View, WholeView,
};
use rusqlite::{OptionalExtension, params};
use serde_json::Value;
use tokio::task::{JoinHandle, spawn_blocking};

use super::{Feature, answer, read, unknown_method};
use crate::{Context, FileContent};

mod changes;
pub mod content;
mod folders;
mod keeper;
mod lists;
mod load;
mod mailbox;
mod people;
mod queue;
mod schema;
mod search;
mod send;
mod snooze;
mod store;
mod sync;
mod watch;
mod wire;
mod words;

pub use keeper::{Mailboxes, Pace};

use changes::Touched;
use content::Envelope;
use keeper::{Ask, Shared, now};
use wire::Flags;

pub struct MailFeature {
    shared: Arc<Shared>,
    /// What runs as long as Parcel does.
    work: Mutex<Vec<JoinHandle<()>>>,
}

impl MailFeature {
    pub fn new(context: Context, mailboxes: Arc<dyn Mailboxes>) -> Arc<Self> {
        Self::with_pace(context, mailboxes, Pace::default())
    }

    /// For tests, which do not want to wait.
    pub fn with_pace(context: Context, mailboxes: Arc<dyn Mailboxes>, pace: Pace) -> Arc<Self> {
        Arc::new(Self { shared: Shared::new(context, mailboxes, pace), work: Mutex::default() })
    }

    pub async fn list(&self, params: ListMail) -> ApiResult<MailPage> {
        let cursor = params.cursor.as_deref().map(lists::Cursor::parse).transpose()?;
        let (page, bare) = self.shared.db(move |tx| lists::page(tx, &params, cursor)).await?;
        self.peek(&bare);
        Ok(page)
    }

    /// Mail from every folder but the bin that has all the words.
    pub async fn search(&self, params: SearchMail) -> ApiResult<MailPage> {
        let cursor = params.cursor.as_deref().map(lists::Cursor::parse).transpose()?;
        let (page, bare) = self.shared.db(move |tx| search::page(tx, &params, cursor)).await?;
        self.peek(&bare);
        Ok(page)
    }

    /// Older mail only has a header so far. The list comes again when its first words are here.
    fn peek(&self, bare: &[(AccountId, MailId)]) {
        let mut accounts: Vec<&AccountId> = bare.iter().map(|(account, _)| account).collect();
        accounts.sort();
        accounts.dedup();
        for account in accounts {
            let mails = bare.iter().filter(|(owner, _)| owner == account).map(|(_, id)| *id).collect();
            self.shared.ask(account, Ask::Peek(mails));
        }
    }

    /// An open mail. Loads its text from the provider when it is not here yet.
    pub async fn get(&self, id: MailId) -> ApiResult<Mail> {
        let missing = move || ApiError::not_found(format!("no such mail: {id}"));
        let before = self.shared.db(move |tx| lists::mail(tx, id)).await?.ok_or_else(missing)?;
        let text = self.shared.text(id).await?;
        let content = spawn_blocking(move || load::read(&text)).await.map_err(ApiError::internal)?;
        let words = search::words(&content);
        let Envelope { snippet, has_files, code, cc, bcc, reply_to, .. } = content.envelope;
        let row = self.shared.db(move |tx| {
            search::note(tx, id, &words)?;
            // The whole mail knows better than its first words.
            tx.execute(
                "UPDATE mails SET snippet = CASE WHEN peeked = 1 THEN snippet ELSE ?2 END, has_files = ?3,
                                  code = CASE WHEN outgoing = 0 THEN ?4 END, peeked = 1 WHERE id = ?1",
                params![id, snippet, has_files, code],
            )?;
            lists::mail(tx, id)
        });
        let row = row.await?.ok_or_else(missing)?;
        if row.code != before.code {
            // The beginning of the mail was not enough to find it. The lists show it, too.
            self.shared.changed(&row.account).await;
        }
        Ok(Mail { row, cc, bcc, reply_to, body: content.body, files: content.files })
    }

    /// A file from a mail, for saving and forwarding.
    pub async fn file(&self, id: MailId, part: u32) -> ApiResult<FileContent> {
        self.shared.file(id, part).await?.ok_or_else(|| ApiError::not_found(format!("no such file: {id}/{part}")))
    }

    /// The Message-ID and the References of a mail, without angle brackets. For answers that stay in their thread.
    pub async fn message_ids(&self, id: MailId) -> ApiResult<(Option<String>, Vec<String>)> {
        let found: Option<(String, String)> = self
            .shared
            .db(move |tx| {
                tx.query_row("SELECT key, refs FROM mails WHERE id = ?1", [id], |row| Ok((row.get(0)?, row.get(1)?))).optional()
            })
            .await?;
        let (key, refs) = found.ok_or_else(|| ApiError::not_found(format!("no such mail: {id}")))?;
        Ok((store::message_id(&key).map(str::to_owned), refs.split_whitespace().map(str::to_owned).collect()))
    }

    /// Puts a finished message into drafts or sent mail. It shows at once and is uploaded in the background.
    /// `replaces` is an older version of a draft that goes away.
    pub async fn store(
        &self,
        account: &AccountId,
        folder: FolderRole,
        raw: Vec<u8>,
        replaces: Option<MailId>,
    ) -> ApiResult<MailId> {
        if !matches!(folder, FolderRole::Drafts | FolderRole::Sent) {
            return Err(ApiError::bad_request("only drafts and sent mail are written here"));
        }
        if !self.shared.has(account) {
            return Err(ApiError::not_found(format!("no such mailbox: {account}")));
        }
        let owner = account.clone();
        let (id, mut touched) = {
            let (raw, content) = spawn_blocking(move || load::with_message_id(raw)).await.map_err(ApiError::internal)?;
            self.shared
                .db(move |tx| {
                    let words = search::words(&content);
                    let mut envelope = content.envelope;
                    envelope.has_files |= !content.files.is_empty();
                    let head = wire::Head { size: raw.len() as u32, ..wire::Head::default() };
                    let mail = store::NewMail {
                        account: &owner,
                        address: "",
                        role: folder,
                        flags: Flags::default(),
                        place: None,
                        key: &store::key(&head, &envelope),
                        gmail: None,
                        date: envelope.date.unwrap_or_else(now),
                        outgoing: true,
                        peeked: true,
                        size: head.size,
                    };
                    let id = store::insert(tx, &mail, &envelope)?;
                    load::save_own(tx, id, &raw, now())?;
                    search::note(tx, id, &words)?;
                    queue::settle(tx, id)?;
                    let old = match replaces {
                        Some(old) => changes::erase_draft(tx, old)?,
                        None => Touched::new(),
                    };
                    Ok((id, old))
                })
                .await?
        };
        touched.insert(account.clone());
        self.shared.sent_later(touched).await;
        Ok(id)
    }

    /// Erases a draft for good, here and at the provider. Mail in any other folder stays.
    pub async fn erase(&self, draft: MailId) -> ApiResult<()> {
        let touched = self.shared.db(move |tx| changes::erase_draft(tx, draft)).await?;
        self.shared.sent_later(touched).await;
        Ok(())
    }

    /// Notes that the person answered a mail, here and at the provider.
    pub async fn mark_answered(&self, id: MailId) -> ApiResult<()> {
        let touched = self.shared.db(move |tx| changes::mark_answered(tx, id)).await?;
        self.shared.sent_later(touched).await;
        Ok(())
    }

    /// People from received and sent mail whose name or address has a word that starts like this, most used first.
    pub async fn people(&self, words: &str, limit: u32) -> ApiResult<Vec<Person>> {
        let words = words.to_owned();
        self.shared.db(move |tx| people::find(tx, &words, limit)).await
    }

    /// Whether somebody answered the mail with this Message-ID.
    pub async fn has_reply(&self, message_id: &str) -> ApiResult<bool> {
        let hash = store::hash(message_id.trim().trim_start_matches('<').trim_end_matches('>'));
        self.shared
            .db(move |tx| {
                tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM mail_refs r JOIN mails m ON m.id = r.mail WHERE r.ref = ?1 AND m.outgoing = 0)",
                    [hash],
                    |row| row.get(0),
                )
            })
            .await
    }

    async fn mark(&self, change: MarkMail) -> ApiResult<()> {
        let touched = self.shared.db(move |tx| changes::mark(tx, &change)).await?;
        self.shared.sent_later(touched).await;
        Ok(())
    }

    async fn shift(&self, MoveMail { ids, to }: MoveMail) -> ApiResult<()> {
        let result = self.shared.db(move |tx| {
            if changes::all_gone(tx, &ids)? {
                return Ok(Err(gone()));
            }
            changes::shift(tx, &ids, to).map(Ok)
        });
        self.shared.sent_later(result.await??).await;
        Ok(())
    }

    async fn snooze(&self, SnoozeMail { ids, until }: SnoozeMail) -> ApiResult<()> {
        if until.is_some_and(|until| until <= now()) {
            return Err(ApiError::bad_request("mail cannot come back at a time that is over"));
        }
        let result = self.shared.db(move |tx| {
            if changes::all_gone(tx, &ids)? {
                return Ok(Err(gone()));
            }
            snooze::set(tx, &ids, until).map(Ok)
        });
        self.shared.sent_later(result.await??).await;
        self.shared.snoozed.notify_one();
        Ok(())
    }

    async fn erase_all(&self, EraseMail { ids }: EraseMail) -> ApiResult<()> {
        let result = self.shared.db(move |tx| {
            if changes::not_erasable(tx, &ids)? > 0 {
                return Ok(Err(ApiError::bad_request("only mail in the bin or in spam is erased")));
            }
            if changes::all_gone(tx, &ids)? {
                return Ok(Err(gone()));
            }
            changes::erase(tx, &ids).map(Ok)
        });
        self.shared.sent_later(result.await??).await;
        Ok(())
    }

    async fn read_all(&self, WholeView { view, account }: WholeView) -> ApiResult<Vec<MailId>> {
        let (ids, touched) = self.shared.db(move |tx| changes::read_all(tx, view, account.as_ref())).await?;
        self.shared.sent_later(touched).await;
        Ok(ids)
    }

    async fn empty(&self, WholeView { view, account }: WholeView) -> ApiResult<()> {
        if !matches!(view, View::Bin | View::Spam) {
            return Err(ApiError::bad_request("only the bin and spam are emptied"));
        }
        let touched = self.shared.db(move |tx| changes::empty(tx, view, account.as_ref())).await?;
        self.shared.sent_later(touched).await;
        Ok(())
    }
}

fn gone() -> ApiError {
    ApiError::not_found("none of these mails exists anymore")
}

#[async_trait]
impl Feature for MailFeature {
    fn name(&self) -> &'static str {
        "mail"
    }

    fn migrations(&self) -> &'static [&'static str] {
        schema::STEPS
    }

    async fn call(&self, method: &str, params: Value) -> ApiResult<Value> {
        match method {
            "list" => answer(self.list(read(params)?).await?),
            "search" => answer(self.search(read(params)?).await?),
            "get" => answer(self.get(read::<GetMail>(params)?.id).await?),
            "mark" => answer(self.mark(read(params)?).await?),
            "move" => answer(self.shift(read(params)?).await?),
            "snooze" => answer(self.snooze(read(params)?).await?),
            "erase" => answer(self.erase_all(read(params)?).await?),
            "read_all" => answer(self.read_all(read(params)?).await?),
            "empty" => answer(self.empty(read(params)?).await?),
            "refresh" => answer(self.shared.look(read::<RefreshMail>(params)?.account.as_ref()).await?),
            "counts" => answer(self.shared.db(lists::counts).await?),
            _ => Err(unknown_method(self.name(), method)),
        }
    }

    async fn start(&self) -> ApiResult<()> {
        let keeper = self.shared.clone().keep().await;
        let returns = tokio::spawn(self.shared.clone().bring_back_in_time());
        self.work.lock().unwrap().extend([keeper, returns]);
        Ok(())
    }

    async fn stop(&self) {
        let work = std::mem::take(&mut *self.work.lock().unwrap());
        for task in work {
            task.abort();
            let _ = task.await;
        }
        self.shared.stop().await;
    }

    async fn catch_up(&self) -> ApiResult<()> {
        // Mail comes back first. That needs no server, and the phone may end this before every server has answered.
        let back = self.shared.bring_back().await;
        let looked = self.shared.look(None).await;
        // The time of some mail may have come meanwhile, or a lost one turned up again.
        let later = self.shared.bring_back().await;
        back.and(looked).and(later)
    }

    async fn wake_at(&self) -> ApiResult<Option<i64>> {
        self.shared.next_back().await
    }

    async fn file(&self, mail: i64, part: u32) -> ApiResult<Option<FileContent>> {
        match self.shared.file(mail, part).await {
            // Another feature may own it.
            Err(error) if error.code == parcel_model::ErrorCode::NotFound => Ok(None),
            result => result,
        }
    }
}
