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

#[cfg(mobile)]
async fn install(app: &AppHandle, file: std::path::PathBuf) -> ApiResult<Installing> {
    let started = crate::phone::install(app, &file).await?;
    Ok(Installing { started })
}

/// Opens the disk image and ends Parcel, so that the person can drag the new one over the old one.
#[cfg(target_os = "macos")]
async fn install(app: &AppHandle, file: std::path::PathBuf) -> ApiResult<Installing> {
    let opened = tauri::async_runtime::spawn_blocking(move || std::process::Command::new("open").arg(file).status()).await;
    let opened = opened.map_err(ApiError::internal)?.map_err(ApiError::storage)?;
    if !opened.success() {
        return Err(ApiError::storage("the disk image does not open"));
    }
    app.exit(0);
    Ok(Installing { started: true })
}

/// Puts the new AppImage in the place of the one that runs, and starts it.
#[cfg(target_os = "linux")]
async fn install(app: &AppHandle, file: std::path::PathBuf) -> ApiResult<Installing> {
    let own = std::env::var_os("APPIMAGE").ok_or_else(|| ApiError::from(ErrorCode::Unsupported))?;
    let replaced = tauri::async_runtime::spawn_blocking(move || replace(&file, own.as_ref())).await;
    replaced.map_err(ApiError::internal)?.map_err(ApiError::storage)?;
    app.request_restart();
    Ok(Installing { started: true })
}

/// The copy first lies beside the old file, so that a full disk cannot leave half of one. The one that runs stays
/// open for the system until it ends.
#[cfg(target_os = "linux")]
fn replace(new: &std::path::Path, own: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut beside = own.as_os_str().to_owned();
    beside.push(".new");
    let beside = std::path::PathBuf::from(beside);
    let done = std::fs::copy(new, &beside)
        .and_then(|_| std::fs::set_permissions(&beside, std::fs::Permissions::from_mode(0o755)))
        .and_then(|()| std::fs::rename(&beside, own));
    if done.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    done
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::replace;

    #[test]
    fn the_new_appimage_takes_the_place_of_the_old_one() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (new, own) = (dir.path().join("parcel.AppImage"), dir.path().join("My Parcel.AppImage"));
        std::fs::write(&own, "old").unwrap();
        assert!(replace(&new, &own).is_err());
        assert_eq!(std::fs::read(&own).unwrap(), b"old");
        std::fs::write(&new, "new").unwrap();
        replace(&new, &own).unwrap();
        assert_eq!(std::fs::read(&own).unwrap(), b"new");
        assert_eq!(own.metadata().unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}
