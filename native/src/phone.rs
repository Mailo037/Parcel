//! What Android and iOS share: what a notification says, when to wake Parcel, and the way to `PhonePlugin`.

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use parcel_core::Engine;
use parcel_core::model::{Account, AccountId, ApiError, ApiResult, Call, ErrorCode, ListMail, MailId, MailPage, MailRow, View};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tauri::plugin::PluginHandle;
use tauri::{AppHandle, Manager, Wry};

/// New mail of one mailbox, newest first.
#[derive(Serialize)]
pub struct News {
    pub account: AccountId,
    pub mailbox: String,
    pub mails: Vec<Headline>,
}

/// What a notification or a widget shows of a mail.
#[derive(Clone, PartialEq, Serialize)]
pub struct Headline {
    pub id: MailId,
    pub from: String,
    pub subject: String,
    pub snippet: String,
    /// When it arrived, or when it came back.
    pub date: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

impl From<MailRow> for Headline {
    fn from(mail: MailRow) -> Self {
        let from = if mail.from.name.is_empty() { mail.from.address } else { mail.from.name };
        let date = mail.back.unwrap_or(mail.date);
        Self { id: mail.id, from, subject: mail.subject, snippet: mail.snippet, date, code: mail.code }
    }
}

/// What the phone has to know to wake Parcel at the right time.
#[derive(Clone, PartialEq, Serialize)]
pub struct Plan {
    pub mailboxes: Vec<Mailbox>,
    /// Milliseconds since 1970.
    pub wake_at: Option<i64>,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct Mailbox {
    pub id: AccountId,
    pub name: String,
}

pub async fn ask<T: DeserializeOwned>(engine: &Engine, method: &str, params: impl Serialize) -> ApiResult<T> {
    let params = serde_json::to_value(params).map_err(ApiError::internal)?;
    let answer = engine.call(Call { method: method.into(), params }).await?;
    serde_json::from_value(answer).map_err(ApiError::internal)
}

/// Sender and subject of new mail. Mail that was read or moved in the meantime is left out.
pub async fn headlines(engine: &Engine, account: AccountId, ids: &[MailId]) -> ApiResult<Option<News>> {
    let accounts: Vec<Account> = ask(engine, "accounts.list", json!({})).await?;
    let Some(mailbox) = accounts.into_iter().find(|entry| entry.id == account) else { return Ok(None) };
    let list = ListMail { view: View::Inbox, account: Some(account.clone()), unread_only: true, cursor: None, limit: Some(200) };
    let page: MailPage = ask(engine, "mail.list", list).await?;
    let mails: Vec<Headline> = page.mails.into_iter().filter(|mail| ids.contains(&mail.id)).map(Headline::from).collect();
    Ok((!mails.is_empty()).then_some(News { account, mailbox: mailbox.name, mails }))
}

pub async fn plan(engine: &Engine) -> ApiResult<Plan> {
    let accounts: Vec<Account> = ask(engine, "accounts.list", json!({})).await?;
    let mailboxes = accounts.into_iter().map(|account| Mailbox { id: account.id, name: account.name }).collect();
    Ok(Plan { mailboxes, wake_at: engine.wake_at().await? })
}

/// The class `PhonePlugin` in Kotlin or Swift, for as long as there is a window.
#[derive(Clone)]
pub struct Phone(pub PluginHandle<Wry>);

impl Phone {
    pub async fn run(&self, command: &str, params: impl Serialize) -> ApiResult<()> {
        self.0
            .run_mobile_plugin_async::<Value>(command, params)
            .await
            .map(drop)
            .map_err(|error| ApiError::with(ErrorCode::Storage, error))
    }

    /// Says when Parcel has to wake up next, if that is something else than the last time.
    pub async fn tell_plan(&self, engine: &Engine, told: &mut Option<Plan>) {
        let result = async {
            let now = plan(engine).await?;
            if told.as_ref() != Some(&now) {
                self.run("plan", &now).await?;
                *told = Some(now);
            }
            ApiResult::Ok(())
        };
        if let Err(error) = result.await {
            tracing::warn!(%error, "the phone does not know when to wake Parcel");
        }
    }

    /// Shows notifications for new mail.
    pub async fn tell_news(&self, engine: &Engine, account: AccountId, ids: &[MailId]) {
        let result = async {
            match headlines(engine, account, ids).await? {
                Some(news) => self.run("notify", json!({ "news": [news] })).await,
                None => Ok(()),
            }
        };
        if let Err(error) = result.await {
            tracing::warn!(%error, "no notification for new mail");
        }
    }
}

/// Opens a PDF. Android has an app for it, to which the FileProvider of Parcel lends the file in the cache for reading.
/// iOS shows it in a viewer above Parcel. Each one gets a folder of its own, so that two files of the same name both open.
pub async fn open(app: &AppHandle, folder: &Path, name: &str, bytes: &[u8]) -> ApiResult<()> {
    static NUMBER: AtomicU32 = AtomicU32::new(0);
    let folder = folder.join(NUMBER.fetch_add(1, Ordering::Relaxed).to_string());
    tokio::fs::create_dir_all(&folder).await.map_err(ApiError::storage)?;
    let path = folder.join(name);
    tokio::fs::write(&path, bytes).await.map_err(ApiError::storage)?;
    let phone = app.state::<Phone>().inner().clone();
    let answer = phone.0.run_mobile_plugin_async::<Value>("open", json!({ "path": path })).await;
    answer.map(drop).map_err(|error| {
        let code = if error.to_string().contains("no_app") { ErrorCode::NoApp } else { ErrorCode::Storage };
        ApiError::with(code, error)
    })
}

/// Hands a new version of Parcel to the installer of Android, which asks the person, or to the share sheet of iOS, where
/// a sideload tool takes it. Answers false when Android first showed the page where Parcel may be allowed to install apps.
pub async fn install(app: &AppHandle, file: &Path) -> ApiResult<bool> {
    #[derive(serde::Deserialize)]
    struct Started {
        started: bool,
    }
    let phone = app.state::<Phone>().inner().clone();
    let answer = phone.0.run_mobile_plugin_async::<Started>("install", json!({ "path": file })).await;
    answer.map(|answer| answer.started).map_err(|error| ApiError::with(ErrorCode::Storage, error))
}
