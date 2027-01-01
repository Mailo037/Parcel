//! Installs the new version that the engine fetched and checked, see `crates/parcel-core/src/features/updates`.
//! The interface calls this when the person agrees. It takes no path, it only installs what the engine left.

use parcel_core::Platform;
use parcel_core::features::updates::installer;
use parcel_core::model::{ApiError, ApiResult, Call, ErrorCode, UpdatePhase, Updates};
use tauri::{AppHandle, Manager};

/// What happened. On Android the person may first have to allow Parcel to install apps.
#[derive(serde::Serialize)]
pub struct Installing {
    /// False when Android first opened the page where Parcel may be allowed to install apps.
    started: bool,
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> ApiResult<Installing> {
    let engine = crate::engine(&app)?;
    let state = engine.call(Call { method: "updates.state".into(), params: serde_json::json!({}) }).await?;
    let state: Updates = serde_json::from_value(state).map_err(ApiError::internal)?;
    if state.phase != UpdatePhase::Ready {
        return Err(ApiError::with(ErrorCode::NotFound, "no new version is ready"));
    }
    let platform = if cfg!(mobile) { Platform::Phone } else { Platform::Desktop };
    let folder = app.path().app_local_data_dir().map_err(ApiError::storage)?;
    let file = installer(&folder, platform).ok_or_else(|| ApiError::with(ErrorCode::NotFound, "the file is gone"))?;
    install(&app, file).await
}

/// Starts the installer and ends Parcel, so that its files can be replaced. The installer starts Parcel again.
#[cfg(windows)]
async fn install(app: &AppHandle, file: std::path::PathBuf) -> ApiResult<Installing> {
    // `/P` shows only its progress, `/UPDATE` keeps the data and the shortcuts, `/R` starts Parcel at the end.
    std::process::Command::new(file).args(["/P", "/UPDATE", "/R"]).spawn().map_err(ApiError::storage)?;
    app.exit(0);
    Ok(Installing { started: true })
}

#[cfg(target_os = "android")]
async fn install(app: &AppHandle, file: std::path::PathBuf) -> ApiResult<Installing> {
    let started = crate::android::install(app, &file).await?;
    Ok(Installing { started })
}

#[cfg(target_os = "ios")]
async fn install(app: &AppHandle, file: std::path::PathBuf) -> ApiResult<Installing> {
    let started = crate::ios::install(app, &file).await?;
    Ok(Installing { started })
}

#[cfg(not(any(windows, target_os = "android", target_os = "ios")))]
async fn install(_: &AppHandle, _: std::path::PathBuf) -> ApiResult<Installing> {
    Err(ErrorCode::Unsupported.into())
}
