use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use parcel_core::model::ApiError;
use parcel_core::{Config, Engine, Platform, SecretStore, Vault};
use parcel_server::login::{self, Login};
use parcel_server::{Settings, Website, serve};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

const USAGE: &str = "\
Usage: parcel-server [command]

  (no command)     Runs Parcel as a website
  reset-password   Forgets the password of the website and shows a code for a new one
  health           Asks a running server whether it answers

The settings come from the environment. docs/SERVER.md explains them.";

#[tokio::main]
async fn main() -> ExitCode {
    let command = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    let result = match command.as_str() {
        "" => run().await,
        "reset-password" => reset_password().await,
        "health" => health().await,
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            Ok(())
        }
        "version" | "--version" | "-V" => {
            println!("parcel-server {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let settings = Settings::from_env()?;
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    for name in Settings::unknown_names() {
        tracing::warn!("{name} is not a setting of Parcel");
    }

    let data = &settings.data;
    let in_data =
        |error: ApiError| format!("Parcel cannot use its data in {}: {}", data.display(), error.detail.unwrap_or_default());
    create_private_folder(data).map_err(|error| in_data(ApiError::storage(error)))?;
    let secrets = match &settings.key {
        Some(key) => Vault::new(data.join("vault"), **key),
        None => {
            tracing::info!(
                "The key of the vault is {}. Keep a copy of it apart from your backups, or see PARCEL_KEY in docs/SERVER.md",
                data.join("vault.key").display()
            );
            Vault::open(data).map_err(in_data)?
        }
    };
    // Reads the vault once, so that a wrong key shows now and not when mail stops coming.
    secrets.get("").await.map_err(in_data)?;
    let login = Arc::new(Login::open(data).map_err(in_data)?);
    if !settings.ui.join("index.html").is_file() {
        tracing::warn!("There is no interface in {}. Run `npm run build` or set PARCEL_UI", settings.ui.display());
    }

    let listener = TcpListener::bind(settings.listen)
        .await
        .map_err(|error| format!("Parcel cannot listen on {}: {error}. See PARCEL_LISTEN.", settings.listen))?;
    let stop = stop_signal().map_err(|error| format!("Parcel cannot wait for the signal to stop: {error}"))?;
    let engine = Engine::open(Config {
        data_dir: data.clone(),
        secrets: Arc::new(secrets),
        platform: Platform::Server,
        oauth: settings.oauth,
    })
    .await
    .map_err(in_data)?;

    tracing::info!("Parcel is at {}", settings.site.origin());
    if let Some(code) = login.new_code().await.map_err(in_data)? {
        show_code(settings.site.origin(), &code);
    }
    let website =
        Website { core: Arc::new(engine.clone()), login, site: settings.site, proxies: settings.proxies, ui: settings.ui };
    serve(listener, website, stop).await;
    tracing::info!("Parcel stops");
    engine.stop().await;
    Ok(())
}

async fn reset_password() -> Result<(), String> {
    let settings = Settings::from_env()?;
    if !settings.data.join(login::FILE).is_file() {
        return Err(format!(
            "There is no Parcel in {}. PARCEL_DATA has to be the same as for the server.",
            settings.data.display()
        ));
    }
    let failed = |error: ApiError| format!("The password could not be reset: {}", error.detail.unwrap_or_default());
    let code = Login::open(&settings.data).map_err(failed)?.reset().await.map_err(failed)?;
    println!("The password is gone, and every browser is logged out. Your mailboxes and your mail are still there.");
    show_code(settings.site.origin(), &code);
    Ok(())
}

/// Not through the log: it has to show whatever `RUST_LOG` says.
fn show_code(address: &str, code: &str) {
    println!("\n  Open {address} and choose a password there.\n  Code: {}\n", login::readable(code));
}

/// For the health check of a container that has no other program for it.
async fn health() -> Result<(), String> {
    let listen = Settings::from_env()?.listen;
    let ip = if listen.ip().is_unspecified() { Ipv4Addr::LOCALHOST.into() } else { listen.ip() };
    let ask = async {
        let mut stream = TcpStream::connect(SocketAddr::new(ip, listen.port())).await?;
        stream.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await?;
        std::io::Result::Ok(answer.starts_with("HTTP/1.1 200 "))
    };
    match timeout(Duration::from_secs(5), ask).await {
        Ok(Ok(true)) => Ok(()),
        _ => Err("Parcel does not answer.".into()),
    }
}

/// Mail lies in there without encryption, so a new folder is only open to its owner.
fn create_private_folder(path: &Path) -> std::io::Result<()> {
    let mut folder = std::fs::DirBuilder::new();
    folder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
    folder.create(path)
}

/// Ends with ctrl-c, or when Docker or systemd asks the server to stop.
fn stop_signal() -> std::io::Result<impl Future<Output = ()>> {
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    Ok(async move {
        #[cfg(unix)]
        let terminated = terminate.recv();
        #[cfg(not(unix))]
        let terminated = std::future::pending::<()>();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = terminated => {}
        }
    })
}
