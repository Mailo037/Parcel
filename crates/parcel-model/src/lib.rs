//! Everything that crosses the border between the mail core and the interface.
//!
//! The TypeScript side is generated from these types: `cargo test -p parcel-model`
//! writes `ui/src/lib/api/types.gen.ts`. Never edit that file by hand.

mod account;
mod compose;
mod error;
mod event;
mod login;
mod mail;
mod schedule;
mod updates;

pub use account::*;
pub use compose::*;
pub use error::*;
pub use event::*;
pub use login::*;
pub use mail::*;
pub use schedule::*;
pub use updates::*;

/// One call from the interface: a method such as `mail.list` and its parameters.
/// The same shape travels through Tauri (`invoke`) and HTTP (`POST /api/call`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Call {
    pub method: String,
    #[serde(default)]
    #[ts(type = "unknown")]
    pub params: serde_json::Value,
}
