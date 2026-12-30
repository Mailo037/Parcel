//! The native app: a window that shows the interface and hands its calls to the mail engine.
//! The other half is `ui/src/lib/api/native.ts`.

#[cfg(target_os = "android")]
mod android;
mod clients;
#[cfg_attr(target_os = "android", allow(dead_code))]
mod files;
#[cfg(desktop)]
mod notify;
#[cfg(desktop)]
mod secrets;
mod window;

use std::path::PathBuf;
use std::sync::Arc;
#[cfg(desktop)]
use std::time::Duration;

use parcel_core::model::{ApiError, ApiResult, Call};
use parcel_core::{Config, Engine, Platform};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::broadcast::error::RecvError;

/// Closing the connections takes a moment. A server that does not answer must not hold up the end.
#[cfg(desktop)]
const PATIENCE: Duration = Duration::from_secs(4);

/// The name of the system as the interface knows it.
#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
async fn call(app: AppHandle, call: Call) -> ApiResult<serde_json::Value> {
    engine(&app)?.call(call).await
}

/// Saves a file from a mail in the downloads folder.
#[tauri::command]
async fn save_file(app: AppHandle, mail: i64, part: u32) -> ApiResult<()> {
    let file = engine(&app)?.file(mail, part).await?;
    #[cfg(target_os = "android")]
    return android::save(&app, file).await;
    #[cfg(desktop)]
    {
        // A Linux system without named folders has none for downloads.
        let folder = app.path().download_dir().or_else(|_| app.path().home_dir().map(|home| home.join("Downloads")));
        let folder = folder.map_err(ApiError::storage)?;
        let saved = tauri::async_runtime::spawn_blocking(move || files::save(&folder, &file.name, &file.bytes)).await;
        saved.map_err(ApiError::internal)?.map(drop).map_err(ApiError::storage)
    }
}

/// The engine. When it could not start, the interface gets the reason as the answer to its calls.
fn engine(app: &AppHandle) -> ApiResult<Engine> {
    match app.try_state::<Engine>() {
        Some(engine) => Ok(engine.inner().clone()),
        None => Err(app.state::<ApiError>().inner().clone()),
    }
}

/// What the engine gets from this device.
fn config(data_dir: PathBuf) -> ApiResult<Config> {
    #[cfg(desktop)]
    let secrets = secrets::vault(&data_dir)?;
    #[cfg(target_os = "android")]
    let secrets = android::vault(&data_dir)?;
    let platform = if cfg!(mobile) { Platform::Phone } else { Platform::Desktop };
    Ok(Config { secrets: Arc::new(secrets), data_dir, platform, oauth: clients::oauth() })
}

fn start(data_dir: PathBuf) -> ApiResult<Engine> {
    let config = config(data_dir)?;
    #[cfg(desktop)]
    return tauri::async_runtime::block_on(Engine::open(config));
    #[cfg(target_os = "android")]
    tauri::async_runtime::block_on(android::engine(config, true))
}

/// Passes the events of the engine on to the interface.
fn forward_events(app: AppHandle, engine: &Engine) {
    let mut events = engine.events();
    tauri::async_runtime::spawn(async move {
        loop {
            match events.recv().await {
                Ok(event) => {
                    let _ = app.emit("parcel", event);
                }
                // Too slow: some events are lost, the next one makes the interface ask again.
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = {
        use tauri_plugin_window_state::StateFlags;
        let remembered = StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED;
        builder
            // Has to be the first one, so that a second start ends before it opens anything.
            .plugin(tauri_plugin_single_instance::init(|app, _, _| window::front(app)))
            .plugin(tauri_plugin_window_state::Builder::new().with_state_flags(remembered).build())
    };
    #[cfg(target_os = "android")]
    let builder = builder.plugin(android::plugin());
    let app = builder
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle();
            match start(app.path().app_local_data_dir()?) {
                Ok(engine) => {
                    forward_events(handle.clone(), &engine);
                    #[cfg(desktop)]
                    notify::start(handle, &engine);
                    #[cfg(target_os = "android")]
                    android::follow(handle, &engine);
                    app.manage(engine);
                }
                Err(error) => {
                    tracing::error!(%error, "the mail engine did not start");
                    app.manage(error);
                }
            }
            window::open(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![platform, call, save_file, window::drawn])
        .build(tauri::generate_context!())
        .expect("the window of Parcel could not be created");

    app.run(|app, event| {
        if let tauri::RunEvent::Exit = event
            && let Ok(engine) = engine(app)
        {
            #[cfg(desktop)]
            let _ = tauri::async_runtime::block_on(async { tokio::time::timeout(PATIENCE, engine.stop()).await });
            #[cfg(target_os = "android")]
            tauri::async_runtime::block_on(android::leave(&engine));
        }
    });
}
