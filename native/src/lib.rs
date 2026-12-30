//! The native app: a window that shows the interface and hands its calls to the mail engine.
//! The other half is `ui/src/lib/api/native.ts`.

use std::path::PathBuf;
use std::sync::Arc;

use parcel_core::model::{ApiError, ApiResult, Call};
use parcel_core::{Config, Engine, OauthClients, Platform, Vault};
use tauri::{AppHandle, Emitter, Manager, State};

/// The name of the system as the interface knows it.
#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
async fn call(engine: State<'_, Engine>, call: Call) -> ApiResult<serde_json::Value> {
    engine.call(call).await
}

/// Saves a file from a mail in the downloads folder.
#[tauri::command]
async fn save_file(app: AppHandle, engine: State<'_, Engine>, mail: i64, part: u32) -> ApiResult<()> {
    let file = engine.file(mail, part).await?;
    let folder = app.path().download_dir().map_err(ApiError::storage)?;
    let path = free_name(folder, &file.name);
    tokio::fs::write(path, file.bytes).await.map_err(ApiError::storage)
}

/// Never writes over a file that is there already.
fn free_name(folder: PathBuf, wanted: &str) -> PathBuf {
    // The name comes from a stranger. Only its last part counts, and no character that a system treats specially.
    let last = wanted.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = last.chars().filter(|c| !c.is_control() && !r#"<>:"|?*"#.contains(*c)).collect();
    let clean = clean.trim_matches(['.', ' ']);
    let name = if clean.is_empty() { "file" } else { clean };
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            let config = Config {
                secrets: Arc::new(Vault::open(&data_dir)?),
                data_dir,
                platform: if cfg!(mobile) { Platform::Phone } else { Platform::Desktop },
                oauth: OauthClients::default(),
            };
            let engine = tauri::async_runtime::block_on(Engine::open(config))?;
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
            app.manage(engine);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![platform, call, save_file])
        .build(tauri::generate_context!())
        .expect("the window of Parcel could not be created");

    app.run(|app, event| {
        if let tauri::RunEvent::Exit = event {
            tauri::async_runtime::block_on(app.state::<Engine>().stop());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_strangers_stay_inside_the_folder() {
        let dir = std::env::temp_dir().join("parcel-names-that-do-not-exist");
        for (wanted, name) in
            [("../../evil.txt", "evil.txt"), (r"C:\Windows\a.dll", "a.dll"), ("a:b?.pdf", "ab.pdf"), ("..", "file"), ("", "file")]
        {
            assert_eq!(free_name(dir.clone(), wanted), dir.join(name), "{wanted}");
        }
    }
}
