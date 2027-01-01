//! The native app: a window that shows the interface and hands its calls to the mail engine.
//! The other half is `ui/src/lib/api/native.ts`.

#[cfg(target_os = "android")]
mod android;
mod clients;
#[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
mod files;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(desktop)]
mod notify;
#[cfg(mobile)]
mod phone;
#[cfg(not(target_os = "android"))]
mod secrets;
mod update;
mod window;

use std::path::PathBuf;
use std::sync::Arc;

use parcel_core::model::{ApiError, ApiResult, Call, ErrorCode};
use parcel_core::{Config, Engine, FileContent, Platform};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::broadcast::error::RecvError;

/// The name of the system as the interface knows it.
#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
async fn call(app: AppHandle, call: Call) -> ApiResult<serde_json::Value> {
    engine(&app)?.call(call).await
}

/// Saves a file from a mail in the downloads folder. Answers false when the person closed the share sheet of iOS.
#[tauri::command]
async fn save_file(app: AppHandle, mail: i64, part: u32) -> ApiResult<bool> {
    let file = engine(&app)?.file(mail, part).await?;
    save(&app, file).await
}

/// What a file from a mail holds, as plain bytes, to look at it inside Parcel.
#[tauri::command]
async fn read_file(app: AppHandle, mail: i64, part: u32) -> ApiResult<tauri::ipc::Response> {
    Ok(tauri::ipc::Response::new(engine(&app)?.file(mail, part).await?.bytes))
}

/// Opens a PDF of a mail in the app of the system for it. Only PDFs: a file from a stranger that the system
/// runs, such as a program or a script, must never be one tap away.
#[tauri::command]
async fn open_file(app: AppHandle, mail: i64, part: u32) -> ApiResult<()> {
    let file = engine(&app)?.file(mail, part).await?;
    if !file.bytes.starts_with(b"%PDF-") {
        return Err(ApiError::with(ErrorCode::Unsupported, "only PDFs open in another app"));
    }
    // The ending decides which app opens it, so it is always the one of a PDF.
    let name = files::clean(&file.name);
    let name = if name.to_lowercase().ends_with(".pdf") { name } else { format!("{name}.pdf") };
    let folder = app.path().app_cache_dir().map_err(ApiError::storage)?.join("opened");
    #[cfg(mobile)]
    return phone::open(&app, &folder, &name, &file.bytes).await;
    #[cfg(desktop)]
    {
        use tauri_plugin_opener::OpenerExt;
        let bytes = file.bytes;
        let saved = tauri::async_runtime::spawn_blocking(move || files::save(&folder, &name, &bytes)).await;
        let path = saved.map_err(ApiError::internal)?.map_err(ApiError::storage)?;
        app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|error| ApiError::with(ErrorCode::NoApp, error))
    }
}

/// Saves what the interface holds in the downloads folder, such as a file of a mail that is still being written.
/// The bytes are the body of the request, the name is in the header `name` as a JSON string.
#[tauri::command]
async fn save_data(app: AppHandle, request: tauri::ipc::Request<'_>) -> ApiResult<bool> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(ApiError::bad_request("the content comes as bytes"));
    };
    let name = request.headers().get("name").and_then(|name| name.to_str().ok());
    let name: String = name.and_then(|name| serde_json::from_str(name).ok()).ok_or_else(|| ApiError::bad_request("no name"))?;
    save(&app, FileContent { name, mime: String::new(), bytes: bytes.clone() }).await
}

async fn save(app: &AppHandle, file: FileContent) -> ApiResult<bool> {
    #[cfg(target_os = "android")]
    return android::save(app, file).await.map(|()| true);
    #[cfg(target_os = "ios")]
    return ios::save(app, file).await;
    #[cfg(desktop)]
    {
        // A Linux system without named folders has none for downloads.
        let folder = app.path().download_dir().or_else(|_| app.path().home_dir().map(|home| home.join("Downloads")));
        let folder = folder.map_err(ApiError::storage)?;
        let saved = tauri::async_runtime::spawn_blocking(move || files::save(&folder, &file.name, &file.bytes)).await;
        saved.map_err(ApiError::internal)?.map(|_| true).map_err(ApiError::storage)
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
    #[cfg(not(target_os = "android"))]
    let secrets = secrets::vault(&data_dir)?;
    #[cfg(target_os = "android")]
    let secrets = android::vault(&data_dir)?;
    let platform = if cfg!(mobile) { Platform::Phone } else { Platform::Desktop };
    Ok(Config { secrets: Arc::new(secrets), data_dir, platform, oauth: clients::oauth() })
}

fn start(data_dir: PathBuf) -> ApiResult<Engine> {
    let config = config(data_dir)?;
    #[cfg(not(target_os = "android"))]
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
    tracing_subscriber::fmt().with_env_filter(parcel_core::log_rules(std::env::var("RUST_LOG").ok().as_deref())).init();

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
    #[cfg(target_os = "ios")]
    let builder = builder.plugin(ios::plugin());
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
                    #[cfg(target_os = "ios")]
                    ios::follow(handle, &engine);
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
        .invoke_handler(tauri::generate_handler![
            platform,
            call,
            save_file,
            read_file,
            open_file,
            save_data,
            update::install_update,
            window::drawn
        ])
        .build(tauri::generate_context!())
        .expect("the window of Parcel could not be created");

    app.run(|app, event| {
        if let tauri::RunEvent::Exit = event
            && let Ok(engine) = engine(app)
        {
            #[cfg(not(target_os = "android"))]
            tauri::async_runtime::block_on(engine.stop());
            #[cfg(target_os = "android")]
            tauri::async_runtime::block_on(android::leave(&engine));
        }
    });
}
