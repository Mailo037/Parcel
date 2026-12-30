//! The website of Parcel for one person or one household: the interface as files, the mail engine behind
//! an HTTP API, and a login in front of it. docs/SERVER.md explains how to run it.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use parcel_core::model::{ApiResult, Call, Event};
use parcel_core::{Engine, FileContent};
use tokio::sync::broadcast;

use login::Login;

mod address;
mod cookies;
pub mod login;
mod page;
mod routes;
mod serve;
mod settings;
mod web;

pub use address::{Proxies, Site};
pub use serve::serve;
pub use settings::Settings;

/// Everything that is behind the address of Parcel.
pub struct Website {
    pub core: Arc<dyn Core>,
    pub login: Arc<Login>,
    pub site: Site,
    pub proxies: Proxies,
    /// Folder with the built interface.
    pub ui: PathBuf,
}

/// What the website needs from the mail engine. The tests put something else in its place.
#[async_trait]
pub trait Core: Send + Sync {
    async fn call(&self, call: Call) -> ApiResult<serde_json::Value>;
    async fn file(&self, mail: i64, part: u32) -> ApiResult<FileContent>;
    fn events(&self) -> broadcast::Receiver<Event>;
}

#[async_trait]
impl Core for Engine {
    async fn call(&self, call: Call) -> ApiResult<serde_json::Value> {
        Engine::call(self, call).await
    }
    async fn file(&self, mail: i64, part: u32) -> ApiResult<FileContent> {
        Engine::file(self, mail, part).await
    }
    fn events(&self) -> broadcast::Receiver<Event> {
        Engine::events(self)
    }
}
