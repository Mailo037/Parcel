//! What only iOS needs. The Swift half is in `native/ios/Sources`.
//!
//! iOS suspends Parcel soon after the person leaves it, and wakes it from time to time for a background task. If
//! the process is gone, the engine starts with it as usual. The task then asks for [`Engine::catch_up`] through a
//! channel and ends when everything is done, see `CatchUp` in `PhonePlugin.swift`.

use parcel_core::model::{ApiError, ApiResult, ErrorCode, Event};
use parcel_core::{Engine, FileContent};
use serde_json::json;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;

use crate::phone::Phone;

tauri::ios_plugin_binding!(init_plugin_phone);

/// The interface calls `PhonePlugin` directly, see `ui/src/lib/api/android.ts`.
pub fn plugin() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("phone")
        .setup(|app, api| {
            app.manage(Phone(api.register_ios_plugin(init_plugin_phone)?));
            Ok(())
        })
        .build()
}

/// Keeps iOS up to date: new mail for notifications, when to wake Parcel, and the end of a sign-in page. Catches up
/// when iOS gives time for it in the background.
pub fn follow(app: &AppHandle, engine: &Engine) {
    forget_files(app);
    let phone = app.state::<Phone>().inner().clone();
    let engine = engine.clone();
    let mut events = engine.events();
    let (wake, mut wakes) = mpsc::unbounded_channel();
    let (done, mut ends) = mpsc::unbounded_channel();
    tauri::async_runtime::spawn(async move {
        let channel = Channel::<()>::new(move |_: InvokeResponseBody| {
            let _ = wake.send(());
            Ok(())
        });
        if let Err(error) = phone.run("background", json!({ "channel": channel })).await {
            tracing::warn!(%error, "nothing will happen in the background");
        }
        let mut told = None;
        let mut busy = false;
        loop {
            phone.tell_plan(&engine, &mut told).await;
            // Until something happens that can change the plan.
            loop {
                tokio::select! {
                    // Events come first. When a run ends, its new mail was told before iOS puts Parcel to sleep.
                    biased;
                    event = events.recv() => match event {
                        Ok(Event::MailArrived { account, ids }) => phone.tell_news(&engine, account, &ids).await,
                        Ok(Event::OauthDone { .. } | Event::OauthFailed { .. }) => {
                            let _ = phone.run("signedIn", json!({})).await;
                        }
                        // Mail that is snoozed, moved or deleted counts too.
                        Ok(Event::AccountsChanged | Event::MailChanged { .. } | Event::Feature { .. })
                        | Err(RecvError::Lagged(_)) => break,
                        Ok(_) => {}
                        Err(RecvError::Closed) => return,
                    },
                    // A second wake during a run ends together with it.
                    Some(()) = wakes.recv() => if !busy {
                        busy = true;
                        let (engine, done) = (engine.clone(), done.clone());
                        tauri::async_runtime::spawn(async move {
                            let result = engine.catch_up().await;
                            if let Err(error) = &result {
                                tracing::warn!(%error, "not everything was caught up");
                            }
                            let _ = done.send(result.is_ok());
                        });
                    },
                    Some(ok) = ends.recv() => {
                        busy = false;
                        // The times of the next run have to be known before Parcel sleeps.
                        phone.tell_plan(&engine, &mut told).await;
                        let _ = phone.run("caughtUp", json!({ "ok": ok })).await;
                    }
                }
            }
        }
    });
}

/// Files of mails that were shared or looked at the last time. iOS may have ended Parcel before they were deleted.
fn forget_files(app: &AppHandle) {
    let Ok(cache) = app.path().app_cache_dir() else { return };
    for folder in ["saving", "opened"] {
        let _ = std::fs::remove_dir_all(cache.join(folder));
    }
}

/// Shows the share sheet, where the person chooses the place for a file. Answers false when they close it.
pub async fn save(app: &AppHandle, file: FileContent) -> ApiResult<bool> {
    use std::sync::atomic::{AtomicU32, Ordering};
    #[derive(serde::Deserialize)]
    struct Saved {
        saved: bool,
    }
    // The sheet shows the name of the file, so each one gets a folder of its own instead of a number in its name.
    static NUMBER: AtomicU32 = AtomicU32::new(0);
    let folder = app.path().app_cache_dir().map_err(ApiError::storage)?.join("saving");
    let folder = folder.join(NUMBER.fetch_add(1, Ordering::Relaxed).to_string());
    tokio::fs::create_dir_all(&folder).await.map_err(ApiError::storage)?;
    let path = folder.join(crate::files::clean(&file.name));
    let result = async {
        tokio::fs::write(&path, &file.bytes).await.map_err(ApiError::storage)?;
        let phone = app.state::<Phone>().inner().clone();
        let answer = phone.0.run_mobile_plugin_async::<Saved>("save", json!({ "path": path })).await;
        answer.map(|answer| answer.saved).map_err(|error| ApiError::with(ErrorCode::Storage, error))
    };
    let result = result.await;
    let _ = tokio::fs::remove_dir_all(&folder).await;
    result
}
