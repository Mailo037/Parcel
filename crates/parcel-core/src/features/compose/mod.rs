//! Writing mail: drafts, files, answers, and the finished message on its way to the provider.
//!
//! When a mail leaves is the business of `schedule`. It asks here for the message and hands it over.

use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use parcel_model::{
    Account, AccountId, Answer, ApiError, ApiResult, AttachFile, ClosedDraft, DetachFile, Draft, DraftContent, DraftFile,
    DraftId, DraftRef, ErrorCode, FILES_LIMIT, FileInMail, FileKind, FindPeople, FolderRole, MailId, OpenDraft, OriginalMail,
    Person, SaveDraft, StartDraft, UploadPiece,
};
use serde_json::Value;
use tokio::task::JoinHandle;

use self::desk::Desk;
use self::message::{Bcc, Outgoing, OutgoingFile, Quoted};
use self::store::{NewDraft, Original, Row, State, Thread};
use super::accounts::{Access, Proof};
use super::{Feature, answer, read, unknown_method};
use crate::Context;
use crate::net::graph;
use crate::net::smtp::{self, Letter, Parting, Refusal};

mod address;
pub mod desk;
mod message;
mod store;
#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;

/// Looks for forgotten drafts this often.
const TIDY: Duration = Duration::from_secs(300);
/// A draft that nobody touched for so long goes to the drafts folder, for example because the browser was closed.
const FORGOTTEN: i64 = 10 * 60_000;
/// How long something thrown away can be brought back.
const GONE: i64 = 60 * 60_000;
/// The drafts folder has these too, so they do not need to stay here forever.
const KEPT: i64 = 30 * 24 * 60 * 60_000;
const PIECE_LIMIT: usize = 1 << 20;

/// Milliseconds since 1970.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_millis() as i64)
}

pub struct Compose {
    me: Weak<Self>,
    context: Context,
    desk: Arc<dyn Desk>,
    /// Only one at a time puts something into the drafts folder, so that no draft lands there twice.
    keeping: tokio::sync::Mutex<()>,
    tidying: Mutex<Option<JoinHandle<()>>>,
}

/// What `schedule` shows of a mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub account: AccountId,
    pub to: Vec<Person>,
    pub subject: String,
    pub snippet: String,
    pub has_files: bool,
    pub remind_days: Option<u32>,
    pub message_id: String,
}

impl Compose {
    pub fn new(context: Context, desk: Arc<dyn Desk>) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            context,
            desk,
            keeping: tokio::sync::Mutex::new(()),
            tidying: Mutex::new(None),
        })
    }

    async fn account(&self, id: &AccountId) -> ApiResult<Account> {
        let accounts = self.desk.accounts().await?;
        accounts.into_iter().find(|account| account.id == *id).ok_or_else(|| ApiError::not_found("no such mailbox"))
    }

    async fn row(&self, id: DraftId) -> ApiResult<Row> {
        let row = self.context.db.run(move |tx| store::load(tx, id)).await?;
        row.filter(|row| row.state != State::Gone).ok_or_else(|| ApiError::not_found(format!("no such draft: {id}")))
    }

    async fn get(&self, id: DraftId) -> ApiResult<Draft> {
        let row = self.row(id).await?;
        // Whoever opens a draft again cannot go on with a half uploaded file.
        let (files, broken): (Vec<_>, Vec<_>) = row.files.into_iter().partition(|file| file.is_complete());
        if !broken.is_empty() {
            let remove =
                move |tx: &rusqlite::Transaction<'_>| broken.iter().try_for_each(|file| store::remove_file(tx, file.shown.id));
            self.context.db.run(remove).await?;
        }
        Ok(Draft {
            id,
            content: row.content,
            files: files.into_iter().map(|file| file.shown).collect(),
            original: row.thread.original.map(|original| original.shown),
        })
    }

    async fn begin(&self, start: StartDraft) -> ApiResult<Draft> {
        let accounts = self.desk.accounts().await?;
        let mut content = DraftContent { to: start.to.unwrap_or_default(), ..DraftContent::default() };
        let mut thread = Thread::default();
        let mut files = start.files.unwrap_or_default();
        let mut account = start.account;
        if let Some(how) = start.answer {
            let mail = self.desk.mail(how.mail).await?;
            let own: Vec<String> = accounts.iter().map(|account| account.address.clone()).collect();
            let (to, cc) = address::answer(&mail, how.how, &own);
            (content.to, content.cc) = (to, cc);
            content.subject = address::subject(&mail.row.subject, how.how);
            account = account.or(Some(mail.row.account.clone()));
            if how.how == Answer::Forward {
                files.extend(mail.files.iter().map(|file| FileInMail { mail: how.mail, part: file.part }));
            } else {
                let (id, references) = self.desk.message_ids(how.mail).await?;
                thread.references = references.into_iter().chain(id.clone()).collect();
                thread.in_reply_to = id;
            }
            thread.original = Some(Original {
                mail: how.mail,
                html: mail.body.html.as_deref().and_then(|html| message::for_sending(html, how.how)),
                shown: OriginalMail {
                    how: how.how,
                    from: mail.row.from,
                    to: mail.row.to,
                    subject: mail.row.subject,
                    date: mail.row.date,
                    text: mail.body.text,
                },
            });
        } else if let Some(id) = start.follows {
            thread.references = vec![id.clone()];
            thread.in_reply_to = Some(id);
        }
        if let Some(subject) = start.subject {
            content.subject = subject;
        }
        content.account = account
            .filter(|id| accounts.iter().any(|account| account.id == *id))
            .or_else(|| accounts.first().map(|account| account.id.clone()))
            .ok_or_else(|| ApiError::not_found("no mailbox to write from"))?;
        let files = self.fetch(&files).await?;
        self.insert(NewDraft { state: State::Open, content, thread, mail: None, token: token()?, files }).await
    }

    /// Goes on with a mail from the drafts folder.
    async fn open(&self, mail: MailId) -> ApiResult<Draft> {
        if let Some(id) = self.context.db.run(move |tx| store::find_by_mail(tx, mail)).await? {
            return self.get(id).await;
        }
        let draft = self.desk.mail(mail).await?;
        if draft.row.folder != FolderRole::Drafts {
            return Err(ApiError::bad_request("this mail is not a draft"));
        }
        let (_, references) = self.desk.message_ids(mail).await?;
        let files: Vec<_> = draft.files.iter().map(|file| FileInMail { mail, part: file.part }).collect();
        let content = DraftContent {
            account: draft.row.account,
            to: draft.row.to,
            cc: draft.cc,
            subject: draft.row.subject,
            text: draft.body.text.trim_end().to_owned(),
            ..DraftContent::default()
        };
        let thread = Thread { in_reply_to: references.last().cloned(), references, original: None };
        let files = self.fetch(&files).await?;
        self.insert(NewDraft { state: State::Kept, content, thread, mail: Some(mail), token: token()?, files }).await
    }

    async fn insert(&self, draft: NewDraft) -> ApiResult<Draft> {
        let id = self.context.db.run(move |tx| store::insert(tx, &draft, now())).await?;
        self.get(id).await
    }

    async fn fetch(&self, files: &[FileInMail]) -> ApiResult<Vec<OutgoingFile>> {
        let mut result = vec![];
        let mut size = 0;
        for file in files {
            let content = self.desk.file(file.mail, file.part).await?;
            size += content.bytes.len() as u64;
            if size > FILES_LIMIT {
                return Err(ErrorCode::TooLarge.into());
            }
            result.push(OutgoingFile { name: content.name, mime: content.mime, bytes: content.bytes });
        }
        Ok(result)
    }

    async fn save(&self, id: DraftId, content: DraftContent) -> ApiResult<()> {
        self.change(id, move |tx, row| {
            if row.content != content {
                store::save(tx, id, &content, edited(row.state), now())?;
            }
            Ok(Ok(()))
        })
        .await
    }

    /// Runs `work` if the mail can still be changed.
    async fn change<T: Send + 'static>(
        &self,
        id: DraftId,
        work: impl FnOnce(&rusqlite::Transaction<'_>, &Row) -> rusqlite::Result<ApiResult<T>> + Send + 'static,
    ) -> ApiResult<T> {
        let run = move |tx: &rusqlite::Transaction<'_>| match store::load(tx, id)? {
            None | Some(Row { state: State::Gone, .. }) => Ok(Err(ApiError::not_found(format!("no such draft: {id}")))),
            Some(Row { state: State::Planned, .. }) => Ok(Err(ErrorCode::AlreadySent.into())),
            Some(row) => work(tx, &row),
        };
        self.context.db.run(run).await?
    }

    async fn attach(&self, file: AttachFile) -> ApiResult<DraftFile> {
        let name = file.name.rsplit(['/', '\\']).next().unwrap_or_default().to_owned();
        self.change(file.id, move |tx, row| {
            if row.files.iter().map(|file| file.shown.size).sum::<u64>().saturating_add(file.size) > FILES_LIMIT {
                return Ok(Err(ErrorCode::TooLarge.into()));
            }
            let id = store::add_file(tx, file.id, &name, &file.mime, file.size)?;
            store::set_state(tx, file.id, edited(row.state), now())?;
            let kind = if file.mime.starts_with("image/") { FileKind::Image } else { FileKind::Document };
            Ok(Ok(DraftFile { id, name, mime: file.mime, size: file.size, kind }))
        })
        .await
    }

    async fn upload(&self, piece: UploadPiece) -> ApiResult<()> {
        let data = BASE64.decode(&piece.data).map_err(|_| ApiError::bad_request("the piece is not base64"))?;
        if data.is_empty() || data.len() > PIECE_LIMIT {
            return Err(ApiError::bad_request("a piece has 1 byte to 1 MB"));
        }
        self.of_file(piece.file, move |tx, _, (size, received)| {
            let end = piece.offset.saturating_add(data.len() as u64);
            if end <= received {
                // The answer to this piece got lost and it came again.
                return Ok(Ok(()));
            }
            if piece.offset != received || end > size {
                return Ok(Err(ApiError::bad_request("the piece does not fit")));
            }
            store::add_piece(tx, piece.file, piece.offset, &data)?;
            Ok(Ok(()))
        })
        .await
    }

    async fn detach(&self, file: i64) -> ApiResult<()> {
        self.of_file(file, move |tx, row, _| {
            store::remove_file(tx, file)?;
            store::set_state(tx, row.id, edited(row.state), now())?;
            Ok(Ok(()))
        })
        .await
    }

    async fn of_file(
        &self,
        file: i64,
        work: impl FnOnce(&rusqlite::Transaction<'_>, &Row, (u64, u64)) -> rusqlite::Result<ApiResult<()>> + Send + 'static,
    ) -> ApiResult<()> {
        let found = self.context.db.run(move |tx| store::file(tx, file)).await?;
        let (draft, size, received) = found.ok_or_else(|| ApiError::not_found(format!("no such file: {file}")))?;
        self.change(draft, move |tx, row| work(tx, row, (size, received))).await
    }

    /// The person closed the window. An empty mail goes away, everything else into the drafts folder.
    async fn close(&self, id: DraftId) -> ApiResult<ClosedDraft> {
        let _one = self.keeping.lock().await;
        let mut row = self.row(id).await?;
        match row.state {
            State::Kept => Ok(ClosedDraft { kept: true }),
            State::Open if row.is_untouched() => {
                self.context.db.run(move |tx| store::delete(tx, id)).await?;
                Ok(ClosedDraft { kept: false })
            }
            State::Open => {
                let files: Vec<i64> = row.files.iter().map(|file| file.shown.id).collect();
                let (content, old) = (row.content.clone(), row.mail);
                // A mailbox may be gone while its drafts are still here.
                let accounts = self.desk.accounts().await?;
                if !accounts.iter().any(|account| account.id == content.account) {
                    row.content.account = accounts.first().ok_or_else(|| ApiError::not_found("no mailbox"))?.id.clone();
                }
                let account = row.content.account.clone();
                let raw = message::build(&self.outgoing(row, now(), true).await?, Bcc::Shown)?;
                let mail = self.desk.store(&account, FolderRole::Drafts, raw, old).await?;
                self.context.db.run(move |tx| store::set_kept(tx, id, mail, &content, &files)).await?;
                Ok(ClosedDraft { kept: true })
            }
            _ => Err(ApiError::bad_request("a planned mail is not a draft")),
        }
    }

    async fn outgoing(&self, row: Row, date: i64, draft: bool) -> ApiResult<Outgoing> {
        let account = self.account(&row.content.account).await?;
        let from = match address::clean(&account.address) {
            Some(from) => from,
            // Such a mailbox cannot send, but nothing that somebody wrote gets lost.
            None if draft => account.address,
            None => return Err(ErrorCode::SenderRefused.into()),
        };
        let message_id = message_id(&row.token, &from, draft);
        let files: Vec<_> = row.files.into_iter().filter(|file| file.is_complete()).collect();
        let files = self.context.db.run(move |tx| store::contents(tx, &files)).await?;
        // A draft may still have a wrong address in it. It is kept as the person typed it.
        let people = |people: Vec<Person>| if draft { Ok(people) } else { address::clean_all(&people) };
        let content = row.content;
        Ok(Outgoing {
            from: Person { name: account.sender_name, address: from },
            to: people(content.to)?,
            cc: people(content.cc)?,
            bcc: people(content.bcc)?,
            subject: content.subject,
            text: content.text,
            original: row.thread.original.zip(content.original_intro).map(|(original, intro)| Quoted {
                how: original.shown.how,
                intro,
                text: original.shown.text,
                html: original.html,
            }),
            files,
            message_id,
            in_reply_to: row.thread.in_reply_to,
            references: row.thread.references,
            date,
        })
    }

    /// Notes that the mail is planned and takes the copy out of the drafts folder.
    async fn leave_drafts(&self, id: DraftId) -> ApiResult<()> {
        let _one = self.keeping.lock().await;
        let mail = self.context.db.run(move |tx| {
            let mail = store::load(tx, id)?.and_then(|row| row.mail);
            store::set_state(tx, id, State::Planned, now())?;
            store::set_mail(tx, id, None)?;
            Ok(mail)
        });
        if let Some(mail) = mail.await?
            && let Err(error) = self.desk.erase(mail).await
        {
            tracing::warn!(%error, "an old draft stays in the drafts folder");
        }
        Ok(())
    }

    async fn people(&self, words: &str) -> ApiResult<Vec<Person>> {
        match words.trim() {
            "" => Ok(vec![]),
            words => self.desk.people(words, 8).await,
        }
    }

    /// Puts drafts that nobody touched since `forgotten` into the drafts folder and clears away what nobody needs.
    async fn tidy(&self, forgotten: i64) {
        let time = now();
        let found = self.context.db.run(move |tx| {
            for (state, age) in [(State::Gone, GONE), (State::Kept, KEPT)] {
                for id in store::in_state(tx, state, time - age)? {
                    store::delete(tx, id)?;
                }
            }
            store::in_state(tx, State::Open, forgotten)
        });
        match found.await {
            Ok(ids) => {
                for id in ids {
                    if let Err(error) = self.close(id).await {
                        tracing::warn!(id, %error, "a draft could not be kept yet");
                    }
                }
            }
            Err(error) => tracing::warn!(%error, "drafts could not be tidied"),
        }
    }
}

/// For `schedule`.
impl Compose {
    /// The mail is finished: checks it and takes it out of the drafts folder.
    pub async fn plan(&self, id: DraftId) -> ApiResult<Summary> {
        let row = self.context.db.run(move |tx| store::load(tx, id)).await?;
        let row = row.ok_or_else(|| ApiError::not_found(format!("no such draft: {id}")))?;
        let content = &row.content;
        if content.to.is_empty() && content.cc.is_empty() && content.bcc.is_empty() {
            return Err(ErrorCode::RecipientMissing.into());
        }
        for people in [&content.to, &content.cc, &content.bcc] {
            address::clean_all(people)?;
        }
        if !row.files.iter().all(|file| file.is_complete()) {
            return Err(ApiError::bad_request("a file is still on its way"));
        }
        let account = self.account(&content.account).await?;
        let summary = Summary {
            account: content.account.clone(),
            to: [&content.to, &content.cc, &content.bcc]
                .into_iter()
                .find(|people| !people.is_empty())
                .cloned()
                .unwrap_or_default(),
            subject: content.subject.clone(),
            snippet: content.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect(),
            has_files: !row.files.is_empty(),
            remind_days: content.remind_days.filter(|days| (1..=365).contains(days)),
            message_id: message_id(&row.token, &address::clean(&account.address).ok_or(ErrorCode::SenderRefused)?, false),
        };
        self.leave_drafts(id).await?;
        Ok(summary)
    }

    /// Somebody opened the planned mail to change it.
    pub async fn pause(&self, id: DraftId) -> ApiResult<()> {
        self.set_state(id, State::Paused).await
    }

    /// The mail is a draft again.
    pub async fn free(&self, id: DraftId) -> ApiResult<()> {
        self.set_state(id, State::Open).await
    }

    /// Thrown away, but [`Compose::plan`] brings it back for a while.
    pub async fn throw_away(&self, id: DraftId) -> ApiResult<()> {
        self.set_state(id, State::Gone).await
    }

    async fn set_state(&self, id: DraftId, state: State) -> ApiResult<()> {
        self.context.db.run(move |tx| store::set_state(tx, id, state, now())).await
    }

    /// Planned mails of which `schedule` knows nothing, because Parcel ended at a bad moment, become drafts again.
    pub async fn free_all_but(&self, known: Vec<DraftId>) -> ApiResult<()> {
        let free = move |tx: &rusqlite::Transaction<'_>| {
            for state in [State::Planned, State::Paused] {
                for id in store::in_state(tx, state, i64::MAX)?.into_iter().filter(|id| !known.contains(id)) {
                    store::set_state(tx, id, State::Open, now())?;
                }
            }
            Ok(())
        };
        self.context.db.run(free).await
    }

    /// Hands the mail to the provider, except for the last word. True when Microsoft Graph takes it,
    /// which says nothing about a delivery.
    pub async fn hand_over(&self, id: DraftId, date: i64) -> Result<(Parting, bool), Refusal> {
        let refused = |error: ApiError| Refusal { error, recipients: vec![] };
        let row = self.row(id).await.map_err(refused)?;
        let account = row.content.account.clone();
        let mail = self.outgoing(row, date, false).await.map_err(refused)?;
        let to: Vec<String> =
            [&mail.to, &mail.cc, &mail.bcc].into_iter().flatten().map(|person| person.address.clone()).collect();
        let raw = message::build(&mail, Bcc::Left).map_err(refused)?;
        let letter = Letter { from: &mail.from.address, to: &to, raw: &raw };
        let mut access = self.desk.access(&account).await.map_err(refused)?;
        let mut result = give(&access, letter).await;
        // A token can end before its time, for example after a new password.
        if matches!(&result, Err(refusal) if refusal.error.code == ErrorCode::SignInFailed)
            && matches!(access.proof, Proof::Token(_))
        {
            self.desk.forget_token(&account).await;
            access = self.desk.access(&account).await.map_err(refused)?;
            result = give(&access, letter).await;
        }
        match result {
            Err(refusal) if refusal.error.code == ErrorCode::SendingDisabled => {
                let token = self.desk.graph_token(&account).await.map_err(refused)?.ok_or(refusal)?;
                let raw = message::build(&mail, Bcc::Shown).map_err(refused)?;
                Ok((graph::hand_over(&token, &raw)?, true))
            }
            other => other.map(|parting| (parting, false)),
        }
    }

    /// The mail has left: puts the own copy into the sent folder and forgets the draft.
    pub async fn file_sent(&self, id: DraftId, date: i64) -> ApiResult<Option<MailId>> {
        let Some(row) = self.context.db.run(move |tx| store::load(tx, id)).await? else { return Ok(None) };
        let (account, answers) = (row.content.account.clone(), row.thread.answers());
        let raw = message::build(&self.outgoing(row, date, false).await?, Bcc::Shown)?;
        let mail = self.desk.store(&account, FolderRole::Sent, raw, None).await?;
        self.context.db.run(move |tx| store::delete(tx, id)).await?;
        if let Some(original) = answers
            && let Err(error) = self.desk.mark_answered(original).await
        {
            tracing::warn!(%error, "a mail could not be marked as answered");
        }
        Ok(Some(mail))
    }
}

async fn give(access: &Access, letter: Letter<'_>) -> Result<Parting, Refusal> {
    smtp::hand_over(&access.servers, &access.proof, access.trusted_certificate.as_deref(), letter).await
}

/// The state after the person changed something.
fn edited(state: State) -> State {
    if state == State::Kept { State::Open } else { state }
}

fn token() -> ApiResult<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(ApiError::internal)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// A draft has another one than the mail that leaves, so that no provider takes the two for the same.
fn message_id(token: &str, address: &str, draft: bool) -> String {
    let domain = address.rsplit_once('@').map_or("localhost", |(_, domain)| domain);
    if draft { format!("draft.{token}@{domain}") } else { format!("{token}@{domain}") }
}

#[async_trait]
impl Feature for Compose {
    fn name(&self) -> &'static str {
        "compose"
    }

    fn migrations(&self) -> &'static [&'static str] {
        store::MIGRATIONS
    }

    async fn call(&self, method: &str, params: Value) -> ApiResult<Value> {
        match method {
            "start" => answer(self.begin(read(params)?).await?),
            "open" => answer(self.open(read::<OpenDraft>(params)?.mail).await?),
            "get" => answer(self.get(read::<DraftRef>(params)?.id).await?),
            "save" => {
                let SaveDraft { id, content } = read(params)?;
                answer(self.save(id, content).await?)
            }
            "close" => answer(self.close(read::<DraftRef>(params)?.id).await?),
            "attach" => answer(self.attach(read(params)?).await?),
            "upload" => answer(self.upload(read(params)?).await?),
            "detach" => answer(self.detach(read::<DetachFile>(params)?.file).await?),
            "people" => answer(self.people(&read::<FindPeople>(params)?.words).await?),
            _ => Err(unknown_method(self.name(), method)),
        }
    }

    async fn start(&self) -> ApiResult<()> {
        let compose = self.me.clone();
        // Nobody can be writing yet, so everything that is open was left behind.
        let mut forgotten = now();
        let task = tokio::spawn(async move {
            while let Some(compose) = compose.upgrade() {
                compose.tidy(forgotten).await;
                drop(compose);
                tokio::time::sleep(TIDY).await;
                forgotten = now() - FORGOTTEN;
            }
        });
        *self.tidying.lock().unwrap() = Some(task);
        Ok(())
    }

    async fn stop(&self) {
        if let Some(task) = self.tidying.lock().unwrap().take() {
            task.abort();
        }
    }
}
