//! What only Android needs. The Kotlin half is in `native/gen/android/app/src/main/java/app/parcel/mail`.
//!
//! Android ends the process of Parcel soon after the person leaves it. `CatchUp.kt` then wakes it from time to
//! time without a window and calls [`catchUp`]. Window and background share one engine, so that no mail is
//! fetched or sent twice.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use parcel_core::model::{
    Account, AccountId, ApiError, ApiResult, Call, ErrorCode, Event, ListMail, MailId, MailPage, MailRow, View,
};
use parcel_core::{Config, Engine, FileContent, Vault};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tauri::plugin::{PluginHandle, TauriPlugin};
use tauri::tao::platform::android::prelude::{JClass, JNIEnv, JString, android_fn};
use tauri::{AppHandle, Manager, Wry};
use tokio::sync::Mutex;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::{RecvError, TryRecvError};
use tokio::time::Instant;

/// Android guarantees an urgent job three minutes. What is not done by then waits for the next run.
const BACKGROUND_LIMIT: Duration = Duration::from_secs(2 * 60);
/// After a run in the background a mail may just be on its way again, and then come the goodbyes. A server that does
/// not answer must not hold it up.
const RUN_END_LIMIT: Duration = Duration::from_secs(10);
/// What is left for the goodbyes when the window closes while a run in the background is still at work.
const GOODBYE_LIMIT: Duration = Duration::from_secs(2);
/// When the window closes, mail that could still be undone goes out first. A window that is opened again in this
/// time ends together with the process, so it can not be long.
const CLOSING_LIMIT: Duration = Duration::from_secs(8);
/// As many mails as the largest widget on the home screen has room for.
const GLANCE_MAILS: u32 = 6;
/// Marking or moving many mails sends one event after the other. The widgets are drawn once after them.
const GLANCE_SETTLE: Duration = Duration::from_millis(300);

android_fn!(app_parcel, mail, Native, unlock, [JString<'local>, JString<'local>]);
android_fn!(app_parcel, mail, Native, catchUp, [], JString<'local>);

/// Where the data of Parcel lies and the key of its vault. Kotlin gets the key from the Android Keystore.
struct Home {
    folder: PathBuf,
    key: String,
}
static HOME: OnceLock<Home> = OnceLock::new();

/// `Native.unlock` in Kotlin. It has to run once in every process, before anything else.
fn unlock(mut env: JNIEnv, _: JClass, folder: JString, key: JString) {
    let mut text = |value: &JString| env.get_string(value).map(String::from).unwrap_or_default();
    let home = Home { folder: text(&folder).into(), key: text(&key) };
    HOME.get_or_init(|| home);
}

/// The passwords. Waits until Kotlin has the key, which takes a moment on the first start.
pub fn vault(folder: &Path) -> ApiResult<Vault> {
    Ok(Vault::new(folder.join("vault"), Vault::parse_key(&HOME.wait().key)?))
}

struct Shared {
    engine: Engine,
    window: bool,
    /// What happens after a run that took too long. Nobody listens then, and the next run has to tell of new mail.
    unheard: Option<Receiver<Event>>,
}
static SHARED: Mutex<Option<Shared>> = Mutex::const_new(None);

/// Held during a run in the background.
static RUN: Mutex<()> = Mutex::const_new(());

/// The one engine of this process. It is opened when it does not run yet.
pub async fn engine(config: Config, window: bool) -> ApiResult<Engine> {
    let mut shared = SHARED.lock().await;
    let (engine, had_window, unheard) = match shared.take() {
        Some(running) => (running.engine, running.window, running.unheard),
        None => (Engine::open(config).await?, false, None),
    };
    let window = window || had_window;
    *shared = Some(Shared { engine: engine.clone(), window, unheard: unheard.filter(|_| !window) });
    Ok(engine)
}

async fn stop(engine: &Engine, limit: Duration) {
    if tokio::time::timeout(limit, engine.stop()).await.is_err() {
        tracing::warn!("the engine did not stop in time");
    }
}

/// The window is closed, and Tauri ends the process with it. A background run may finish first.
pub async fn leave(engine: &Engine) {
    let end = Instant::now() + CLOSING_LIMIT;
    let _run = tokio::time::timeout_at(end - GOODBYE_LIMIT, RUN.lock()).await;
    stop(engine, end - Instant::now()).await;
}

/// `Native.catchUp` in Kotlin: does what waited while Parcel was closed. Blocks until it is done.
/// The answer is a [`Report`] as JSON, or empty when Parcel could not even start.
#[allow(non_snake_case)]
fn catchUp<'local>(env: JNIEnv<'local>, _: JClass<'local>) -> JString<'local> {
    // A crash in here must not take a window down that is open at the same time.
    let report = catch_unwind(AssertUnwindSafe(|| tauri::async_runtime::block_on(catch_up())));
    let text = match report {
        Ok(Ok(report)) => serde_json::to_string(&report).unwrap_or_default(),
        Ok(Err(error)) => {
            tracing::warn!(%error, "catching up failed");
            String::new()
        }
        Err(_) => String::new(),
    };
    env.new_string(text).unwrap_or_default()
}

/// What Kotlin has to do after a background run.
#[derive(Serialize)]
struct Report {
    news: Vec<News>,
    /// Left out when the engine could not say it. The last one stays valid then.
    #[serde(skip_serializing_if = "Option::is_none")]
    plan: Option<Plan>,
    /// Left out when the engine could not say it. The widgets keep what they show then.
    #[serde(skip_serializing_if = "Option::is_none")]
    glance: Option<Glance>,
    /// Something did not work, for example because the network went away. Android tries again soon.
    again: bool,
}

/// New mail of one mailbox, newest first.
#[derive(Serialize)]
struct News {
    account: AccountId,
    mailbox: String,
    mails: Vec<Headline>,
}

/// What a notification or a widget shows of a mail.
#[derive(Clone, PartialEq, Serialize)]
struct Headline {
    id: MailId,
    from: String,
    subject: String,
    snippet: String,
    /// When it arrived, or when it came back.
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

/// What Android has to know to wake Parcel at the right time.
#[derive(Clone, PartialEq, Serialize)]
struct Plan {
    mailboxes: Vec<Mailbox>,
    /// Milliseconds since 1970.
    wake_at: Option<i64>,
}

/// What the widgets on the home screen show: the unread mail in the inbox of all mailboxes, newest first.
#[derive(Clone, PartialEq, Serialize)]
struct Glance {
    unread: u32,
    mails: Vec<Headline>,
}

#[derive(Clone, PartialEq, Serialize)]
struct Mailbox {
    id: AccountId,
    name: String,
}

async fn catch_up() -> ApiResult<Report> {
    let _run = RUN.lock().await;
    let config = crate::config(HOME.wait().folder.clone())?;
    let engine = engine(config, false).await?;
    let unheard = SHARED.lock().await.as_mut().and_then(|shared| shared.unheard.take());
    let mut events = unheard.unwrap_or_else(|| engine.events());
    let mut arrived = BTreeMap::<AccountId, Vec<MailId>>::new();
    let mut note = |event| {
        if let Ok(Event::MailArrived { account, ids }) = event {
            arrived.entry(account).or_default().extend(ids);
        }
    };

    let work = tokio::time::timeout(BACKGROUND_LIMIT, engine.catch_up());
    tokio::pin!(work);
    let result = loop {
        tokio::select! {
            result = &mut work => break result,
            event = events.recv() => note(event.map_err(|_| ())),
        }
    };
    loop {
        match events.try_recv() {
            Ok(event) => note(Ok(event)),
            Err(TryRecvError::Lagged(_)) => {}
            Err(_) => break,
        }
    }
    // From here on nothing may return early. The person has to hear about mail that is here already.
    let late = result.is_err();
    let mut again = !matches!(result, Ok(Ok(())));
    let mut failed = |error: ApiError| {
        tracing::warn!(%error, "not everything was caught up");
        again = true;
    };
    if let Ok(Err(error)) = result {
        failed(error);
    }
    let mut news = vec![];
    for (account, ids) in arrived {
        match headlines(&engine, account, &ids).await {
            Ok(found) => news.extend(found),
            Err(error) => failed(error),
        }
    }
    let glance = glance(&engine).await.inspect_err(|error| tracing::warn!(%error, "the widgets stay as they are")).ok();
    let plan = plan(&engine).await.map_err(failed).ok();

    // Nobody looks at Parcel, so its connections close. An open window keeps them, and so does a run that took too
    // long: a mail is still on its way then. The next run or the window goes on with the same engine. A second one
    // beside it would take that mail for lost.
    let mut shared = SHARED.lock().await;
    if let Some(running) = shared.as_mut().filter(|running| !running.window) {
        if late {
            running.unheard = Some(events);
        } else {
            *shared = None;
            stop(&engine, RUN_END_LIMIT).await;
        }
    }
    Ok(Report { news, plan, glance, again })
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

async fn glance(engine: &Engine) -> ApiResult<Glance> {
    let accounts: Vec<Account> = ask(engine, "accounts.list", json!({})).await?;
    let list = ListMail { view: View::Inbox, account: None, unread_only: true, cursor: None, limit: Some(GLANCE_MAILS) };
    let page: MailPage = ask(engine, "mail.list", list).await?;
    let unread = accounts.iter().map(|account| account.unread).sum();
    Ok(Glance { unread, mails: page.mails.into_iter().map(Headline::from).collect() })
}

/// The Kotlin class `PhonePlugin`, for as long as there is a window.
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
            app.manage(Phone(api.register_android_plugin("app.parcel.mail", "PhonePlugin")?));
            Ok(())
        })
        .build()
}

/// Keeps Android up to date while there is a window: new mail for notifications, when to wake Parcel, and what the
/// widgets show.
pub fn follow(app: &AppHandle, engine: &Engine) {
    let phone = app.state::<Phone>().inner().clone();
    follow_glance(phone.clone(), engine.clone());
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
                tracing::warn!(%error, "Android does not know when to wake Parcel");
            }
            // Until something happens that can change the plan.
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
                    // Mail that is snoozed, moved or deleted counts too.
                    Ok(Event::AccountsChanged | Event::MailChanged { .. } | Event::Feature { .. })
                    | Err(RecvError::Lagged(_)) => break,
                    Ok(_) => {}
                    Err(RecvError::Closed) => return,
                }
            }
        }
    });
}

/// Draws the widgets again whenever the inbox may look different, for example after a mail was read.
fn follow_glance(phone: Phone, engine: Engine) {
    let mut events = engine.events();
    tauri::async_runtime::spawn(async move {
        let mut told = None;
        loop {
            let result = async {
                let now = glance(&engine).await?;
                if told.as_ref() != Some(&now) {
                    phone.run("glance", &now).await?;
                    told = Some(now);
                }
                ApiResult::Ok(())
            };
            if let Err(error) = result.await {
                tracing::warn!(%error, "the widgets stay as they are");
            }
            loop {
                match events.recv().await {
                    Ok(Event::MailChanged { .. } | Event::MailArrived { .. } | Event::AccountsChanged)
                    | Err(RecvError::Lagged(_)) => break,
                    Ok(_) => {}
                    Err(RecvError::Closed) => return,
                }
            }
            // The rest of a burst counts as one.
            tokio::time::sleep(GLANCE_SETTLE).await;
            loop {
                match events.try_recv() {
                    Ok(_) | Err(TryRecvError::Lagged(_)) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Closed) => return,
                }
            }
        }
    });
}

/// Puts a file from a mail into the Downloads folder that every app can see. Only Kotlin can reach it.
pub async fn save(app: &AppHandle, file: FileContent) -> ApiResult<()> {
    let folder = app.path().app_cache_dir().map_err(ApiError::storage)?.join("saving");
    tokio::fs::create_dir_all(&folder).await.map_err(ApiError::storage)?;
    static NUMBER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let path = folder.join(NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_string());
    tokio::fs::write(&path, &file.bytes).await.map_err(ApiError::storage)?;
    let phone = app.state::<Phone>().inner().clone();
    let result = phone.run("save", json!({ "path": path, "name": crate::files::clean(&file.name) })).await;
    let _ = tokio::fs::remove_file(&path).await;
    result
}

/// Opens a PDF in the app of Android for it. The file lies in the cache, where the FileProvider of Parcel lends it
/// to that app for reading. Each one gets a folder of its own, so that two files of the same name both open.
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

/// Hands a new version of Parcel to the installer of Android, which asks the person. Answers false when Android
/// first showed the page where Parcel may be allowed to install apps.
pub async fn install(app: &AppHandle, file: &Path) -> ApiResult<bool> {
    #[derive(serde::Deserialize)]
    struct Started {
        started: bool,
    }
    let phone = app.state::<Phone>().inner().clone();
    let answer = phone.0.run_mobile_plugin_async::<Started>("install", json!({ "path": file })).await;
    answer.map(|answer| answer.started).map_err(|error| ApiError::with(ErrorCode::Storage, error))
}
