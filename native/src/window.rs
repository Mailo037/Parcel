//! The window around the interface. It never shows anything but the interface, links open outside.

use tauri::webview::{Color, WebviewWindowBuilder};
use tauri::{App, AppHandle, Url, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

pub fn open(app: &App) -> tauri::Result<()> {
    let config = app.config();
    let dev = config.build.dev_url.clone().filter(|_| tauri::is_dev());
    let handle = app.handle().clone();
    let window = WebviewWindowBuilder::from_config(app.handle(), &config.app.windows[0])?.on_navigation(move |url| {
        let own = is_own(url, dev.as_ref());
        if !own {
            open_outside(&handle, url);
        }
        own
    });
    #[cfg(desktop)]
    let window = {
        let handle = app.handle().clone();
        window
            // On Windows the interface draws the title bar. The other systems put their own frame around it.
            .decorations(!cfg!(windows))
            // In a release, F5 or Ctrl+P do not make a browser out of Parcel.
            .browser_accelerator_keys(cfg!(debug_assertions))
            .on_new_window(move |url, _| {
                open_outside(&handle, &url);
                tauri::webview::NewWindowResponse::Deny
            })
    };
    window.build()?;
    #[cfg(desktop)]
    show_anyway(app.handle().clone());
    Ok(())
}

/// The interface calls this when it is drawn, and again when its theme changes. The window waits hidden until
/// then, so that nobody sees an empty one.
#[tauri::command]
pub fn drawn(window: WebviewWindow, dark: bool) {
    // `--ground` in tokens.css. It shows at the edge while the window grows.
    let ground = if dark { Color(0x0b, 0x12, 0x20, 0xff) } else { Color(0xc8, 0xd6, 0xee, 0xff) };
    let _ = window.set_background_color(Some(ground));
    #[cfg(desktop)]
    if !window.is_visible().unwrap_or_default() {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// An interface that fails to start must not leave an app that runs without a window.
#[cfg(desktop)]
fn show_anyway(app: AppHandle) {
    use tauri::Manager;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(8)).await;
        if let Some(window) = app.get_webview_window("main")
            && !window.is_visible().unwrap_or_default()
        {
            tracing::error!("the interface did not start");
            let _ = window.show();
        }
    });
}

/// Brings the window to the person, also when it is minimized.
#[cfg(desktop)]
pub fn front(app: &AppHandle) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// The pages of the interface, and `about:srcdoc`, which is the frame of a mail.
fn is_own(url: &Url, dev: Option<&Url>) -> bool {
    match url.scheme() {
        "tauri" | "about" => true,
        "http" | "https" => url.host_str() == Some("tauri.localhost") || dev.is_some_and(|dev| dev.origin() == url.origin()),
        _ => false,
    }
}

fn open_outside(app: &AppHandle, url: &Url) {
    if !matches!(url.scheme(), "http" | "https" | "mailto" | "tel") {
        return;
    }
    let (app, url) = (app.clone(), url.to_string());
    // Not here, because the webview waits for an answer and Windows would call back into it.
    tauri::async_runtime::spawn_blocking(move || {
        if app.opener().open_url(url, None::<&str>).is_err() {
            // Without the reason, which holds the address.
            tracing::warn!("a link could not be opened");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_interface_stays_in_the_window() {
        let dev = Url::parse("http://127.0.0.1:5173").unwrap();
        let own = |url: &str, dev: Option<&Url>| is_own(&Url::parse(url).unwrap(), dev);
        for url in ["tauri://localhost/index.html", "http://tauri.localhost/", "about:srcdoc", "about:blank"] {
            assert!(own(url, None), "{url}");
        }
        for url in [
            "https://x.example/",
            "http://tauri.localhost.x.example/",
            "http://tauri.localhost@x.example/",
            "http://127.0.0.1:5173/",
            "file:///etc/passwd",
            "data:text/html,x",
            "javascript:alert(1)",
            "blob:http://tauri.localhost/1",
            "mailto:a@x.example",
        ] {
            assert!(!own(url, None), "{url}");
        }
        assert!(own("http://127.0.0.1:5173/src", Some(&dev)));
        assert!(!own("http://127.0.0.1:8080/", Some(&dev)));
    }
}
