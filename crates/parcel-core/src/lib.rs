//! The mail engine of Parcel.
//!
//! [`Engine`] is the only entry point. The native app and the website server both hold one,
//! hand it calls from the interface and pass its events back. What Parcel can do lives in
//! [`features`]: every feature is a folder of its own and is listed in one place.

mod db;
mod engine;
pub mod features;
mod log;
pub mod net;
mod secrets;

pub use db::Db;
pub use engine::{Config, Context, Engine, FileContent, OauthClient, OauthClients, Platform};
pub use features::Feature;
pub use log::log_rules;
pub use parcel_model as model;
pub use secrets::{MemorySecrets, SecretStore, Vault};
