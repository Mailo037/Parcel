use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;

use parcel_core::{Config, Engine, OauthClients, Platform, Vault};

mod web;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let data_dir = PathBuf::from(std::env::var("PARCEL_DATA").unwrap_or_else(|_| "data".into()));
    let ui = PathBuf::from(std::env::var("PARCEL_UI").unwrap_or_else(|_| "ui/dist".into()));
    let engine = Engine::open(Config {
        secrets: Arc::new(Vault::open(&data_dir)?),
        data_dir,
        platform: Platform::Server,
        oauth: OauthClients::default(),
    })
    .await?;

    // There is no login yet, so the server only talks to this computer.
    let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 4600);
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!("Parcel is at http://{address}");
    axum::serve(listener, web::router(engine.clone(), &ui))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    engine.stop().await;
    Ok(())
}
