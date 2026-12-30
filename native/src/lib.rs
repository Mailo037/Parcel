//! The native app: a window that shows the interface and hands its calls to the mail engine.
//! The other half is `ui/src/lib/api/native.ts`.

#[cfg(target_os = "android")]
mod android;

use std::path::PathBuf;
use std::sync::Arc;

#[cfg(not(target_os = "android"))]
use parcel_core::model::ApiError;
use parcel_core::model::{ApiResult, Call};
use parcel_core::{Config, Engine, OauthClients, Platform};
use tauri::{AppHandle, Emitter, Manager, State};

/// The name of the system as the interface knows it.
#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

/// The interface can call before the engine is open, on Android even for a while. Its calls wait here.
#[derive(Default)]
struct Ready(tokio::sync::SetOnce<Engine>);

#[tauri::command]
async fn call(engine: State<'_, Ready>, call: Call) -> ApiResult<serde_json::Value> {
    engine.0.wait().await.call(call).await
}

/// Saves a file from a mail in the downloads folder.
#[tauri::command]
async fn save_file(app: AppHandle, engine: State<'_, Ready>, mail: i64, part: u32) -> ApiResult<()> {
    let file = engine.0.wait().await.file(mail, part).await?;
    let name = safe_name(&file.name);
    #[cfg(target_os = "android")]
    return android::save(&app, file, name).await;
    #[cfg(not(target_os = "android"))]
    {
        let folder = app.path().download_dir().map_err(ApiError::storage)?;
        tokio::fs::write(free_path(folder, &name), file.bytes).await.map_err(ApiError::storage)
    }
}

/// The name comes from a stranger. Only its last part counts, and no character that a system treats specially.
/// Characters that turn the direction of writing go too, because `x<turn>fdp.exe` looks like `xexe.pdf`.
fn safe_name(wanted: &str) -> String {
    let last = wanted.rsplit(['/', '\\']).next().unwrap_or_default();
    let turns = |c: char| matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let clean: String = last.chars().filter(|c| !c.is_control() && !turns(*c) && !r#"<>:"|?*"#.contains(*c)).collect();
    let clean = clean.trim_matches(['.', ' ']);
    if clean.is_empty() { "file".into() } else { clean.into() }
}

/// Never writes over a file that is there already.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn free_path(folder: PathBuf, name: &str) -> PathBuf {
    let (stem, end) = match name.rsplit_once('.') {
        Some((stem, end)) if !stem.is_empty() => (stem, format!(".{end}")),
        _ => (name, String::new()),
    };
    let mut path = folder.join(name);
    let mut number = 2;
    while path.exists() {
        path = folder.join(format!("{stem} ({number}){end}"));
        number += 1;
    }
    path
}

/// What the engine gets from this device.
fn config(data_dir: PathBuf) -> ApiResult<Config> {
    #[cfg(target_os = "android")]
    let vault = android::vault(&data_dir)?;
    #[cfg(not(target_os = "android"))]
    let vault = parcel_core::Vault::open(&data_dir)?;
    Ok(Config {
        secrets: Arc::new(vault),
        data_dir,
        platform: if cfg!(mobile) { Platform::Phone } else { Platform::Desktop },
        oauth: OauthClients::default(),
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let builder = tauri::Builder::default().manage(Ready::default()).plugin(tauri_plugin_opener::init());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(android::plugin());

    let app = builder
        .setup(|app| {
            let config = config(app.path().app_local_data_dir()?)?;
            #[cfg(target_os = "android")]
            let engine = tauri::async_runtime::block_on(android::engine(config, true))?;
            #[cfg(not(target_os = "android"))]
            let engine = tauri::async_runtime::block_on(Engine::open(config))?;
            #[cfg(target_os = "android")]
            android::follow(app.handle(), &engine);
            let handle = app.handle().clone();
            let mut events = engine.events();
            tauri::async_runtime::spawn(async move {
                use tokio::sync::broadcast::error::RecvError;
                loop {
                    match events.recv().await {
                        Ok(event) => {
                            let _ = handle.emit("parcel", event);
                        }
                        // Too slow: some events are lost, the next one makes the interface ask again.
                        Err(RecvError::Lagged(_)) => {}
                        Err(RecvError::Closed) => break,
                    }
                }
            });
            let _ = app.state::<Ready>().0.set(engine);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![platform, call, save_file])
        .build(tauri::generate_context!())
        .expect("the window of Parcel could not be created");

    app.run(|app, event| {
        if let tauri::RunEvent::Exit = event
            && let Some(engine) = app.state::<Ready>().0.get()
        {
            #[cfg(target_os = "android")]
            tauri::async_runtime::block_on(android::leave(engine));
            #[cfg(not(target_os = "android"))]
            tauri::async_runtime::block_on(engine.stop());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_strangers_stay_inside_the_folder() {
        let dir = std::env::temp_dir().join("parcel-names-that-do-not-exist");
        for (wanted, name) in [
            ("../../evil.txt", "evil.txt"),
            (r"C:\Windows\a.dll", "a.dll"),
            ("a:b?.pdf", "ab.pdf"),
            ("Invoice\u{202e}fdp.apk", "Invoicefdp.apk"),
            ("..", "file"),
            ("", "file"),
        ] {
            assert_eq!(free_path(dir.clone(), &safe_name(wanted)), dir.join(name), "{wanted}");
        }
    }
}
