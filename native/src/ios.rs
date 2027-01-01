//! What only iOS needs. The Swift half is in `native/gen/apple/Sources/parcel-app`.
//!
//! iOS suspends Parcel soon after the person leaves it. A background task then wakes the app, the engine
//! starts with it, and [`follow`] tells of new mail.

use std::path::Path;

use parcel_core::model::{
    Account, AccountId, ApiError, ApiResult, Call, ErrorCode, Event, ListMail, MailId, MailPage, MailRow, View,
};
use parcel_core::{Engine, FileContent};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tauri::plugin::{PluginHandle, TauriPlugin};
use tauri::{AppHandle, Manager, Wry};
use tokio::sync::broadcast::error::RecvError;

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_phone);

/// The Swift class `PhonePlugin`, for as long as there is a window.
#[derive(Clone)]
struct Phone(PluginHandle<Wry>);

impl Phone {
    async fn run(&self, command: &str, params: impl Serialize) -> ApiResult<()> {
        self.0
            .run_mobile_plugin_async::<Value>(command, params)
            .await
            .map(drop)
            .map_err(|error| ApiError::with(ErrorCode::Storage, error))
    }
}

/// The interface calls `PhonePlugin` directly, see `ui/src/lib/api/android.ts`.
pub fn plugin() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("phone")
        .setup(|app, api| {
            #[cfg(target_os = "ios")]
            app.manage(Phone(api.register_ios_plugin(init_plugin_phone)?));
            #[cfg(not(target_os = "ios"))]
            let _ = (app, api);
            Ok(())
        })
        .build()
}

/// New mail of one mailbox, newest first.
#[derive(Serialize)]
struct News {
    account: AccountId,
    mailbox: String,
    mails: Vec<Headline>,
}

/// What a notification shows of a mail.
#[derive(Clone, PartialEq, Serialize)]
struct Headline {
    id: MailId,
    from: String,
    subject: String,
    snippet: String,
    date: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
}

impl From<MailRow> for Headline {
    fn from(mail: MailRow) -> Self {
        let from = if mail.from.name.is_empty() { mail.from.address } else { mail.from.name };
        let date = mail.back.unwrap_or(mail.date);
        Self { id: mail.id, from, subject: mail.subject, snippet: mail.snippet, date, code: mail.code }
    }
}

/// What iOS has to know to wake Parcel at the right time.
#[derive(Clone, PartialEq, Serialize)]
struct Plan {
    mailboxes: Vec<Mailbox>,
    /// Milliseconds since 1970.
    wake_at: Option<i64>,
}

#[derive(Clone, PartialEq, Serialize)]
struct Mailbox {
    id: AccountId,
    name: String,
}

async fn ask<T: DeserializeOwned>(engine: &Engine, method: &str, params: impl Serialize) -> ApiResult<T> {
    let params = serde_json::to_value(params).map_err(ApiError::internal)?;
    let answer = engine.call(Call { method: method.into(), params }).await?;
    serde_json::from_value(answer).map_err(ApiError::internal)
}

/// Sender and subject of new mail. Mail that was read or moved in the meantime is left out.
async fn headlines(engine: &Engine, account: AccountId, ids: &[MailId]) -> ApiResult<Option<News>> {
    let accounts: Vec<Account> = ask(engine, "accounts.list", json!({})).await?;
    let Some(mailbox) = accounts.into_iter().find(|entry| entry.id == account) else { return Ok(None) };
    let list = ListMail { view: View::Inbox, account: Some(account.clone()), unread_only: true, cursor: None, limit: Some(200) };
    let page: MailPage = ask(engine, "mail.list", list).await?;
    let mails: Vec<Headline> = page.mails.into_iter().filter(|mail| ids.contains(&mail.id)).map(Headline::from).collect();
    Ok((!mails.is_empty()).then_some(News { account, mailbox: mailbox.name, mails }))
}

async fn plan(engine: &Engine) -> ApiResult<Plan> {
    let accounts: Vec<Account> = ask(engine, "accounts.list", json!({})).await?;
    let mailboxes = accounts.into_iter().map(|account| Mailbox { id: account.id, name: account.name }).collect();
    Ok(Plan { mailboxes, wake_at: engine.wake_at().await? })
}

/// Keeps iOS up to date while there is a window: new mail for notifications, and when to wake Parcel.
pub fn follow(app: &AppHandle, engine: &Engine) {
    let phone = app.state::<Phone>().inner().clone();
    let engine = engine.clone();
    let mut events = engine.events();
    tauri::async_runtime::spawn(async move {
        let mut told = None;
        loop {
            let result = async {
                let now = plan(&engine).await?;
                if told.as_ref() != Some(&now) {
                    phone.run("plan", &now).await?;
                    told = Some(now);
                }
                ApiResult::Ok(())
            };
            if let Err(error) = result.await {
                tracing::warn!(%error, "iOS does not know when to wake Parcel");
            }
            loop {
                match events.recv().await {
                    Ok(Event::MailArrived { account, ids }) => {
                        let result = async {
                            match headlines(&engine, account, &ids).await? {
                                Some(news) => phone.run("notify", json!({ "news": [news] })).await,
                                None => Ok(()),
                            }
                        };
                        if let Err(error) = result.await {
                            tracing::warn!(%error, "no notification for new mail");
                        }
                    }
                    Ok(Event::AccountsChanged | Event::MailChanged { .. } | Event::Feature { .. })
                    | Err(RecvError::Lagged(_)) => break,
                    Ok(_) => {}
                    Err(RecvError::Closed) => return,
                }
            }
        }
    });
}

/// Puts a file from a mail where the person can keep it. Only Swift can show the share sheet of iOS.
pub async fn save(app: &AppHandle, file: FileContent) -> ApiResult<()> {
    let folder = app.path().app_cache_dir().map_err(ApiError::storage)?.join("saving");
    tokio::fs::create_dir_all(&folder).await.map_err(ApiError::storage)?;
    static NUMBER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let name = crate::files::clean(&file.name);
    let path = folder.join(format!("{}-{name}", NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    tokio::fs::write(&path, &file.bytes).await.map_err(ApiError::storage)?;
    let phone = app.state::<Phone>().inner().clone();
    let result = phone.run("save", json!({ "path": path, "name": name })).await;
    let _ = tokio::fs::remove_file(&path).await;
    result
}

/// Opens a PDF in the viewer of iOS. Each file gets a folder of its own, so that two of the same name both open.
pub async fn open(app: &AppHandle, folder: &Path, name: &str, bytes: &[u8]) -> ApiResult<()> {
    static NUMBER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let folder = folder.join(NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_string());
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

/// Hands a new version of Parcel to the share sheet, so that a sideload tool can install it.
/// iOS itself does not replace a sideloaded app.
pub async fn install(app: &AppHandle, file: &Path) -> ApiResult<bool> {
    #[derive(serde::Deserialize)]
    struct Started {
        started: bool,
    }
    let phone = app.state::<Phone>().inner().clone();
    let answer = phone.0.run_mobile_plugin_async::<Started>("install", json!({ "path": file })).await;
    answer.map(|answer| answer.started).map_err(|error| ApiError::with(ErrorCode::Storage, error))
}
