use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ApiError;

/// Answer of `updates.state`, `updates.watch`, `updates.check`, `updates.download` and `updates.auto`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Updates {
    /// The version that runs, such as `1.2.0`.
    pub version: String,
    /// This device can fetch and install a new version by itself. The website cannot.
    pub supported: bool,
    /// A new version is fetched as soon as it is out.
    pub auto: bool,
    /// The newest version, when it is newer than the one that runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub newer: Option<Release>,
    pub phase: UpdatePhase,
    /// When Parcel last heard from the place where new versions come from, in milliseconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub checked_at: Option<i64>,
    /// That place asked Parcel to wait until then. Nobody can look for a new version before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub blocked_until: Option<i64>,
}

/// A version of Parcel that can be installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Release {
    pub version: String,
    /// What is new, from the changelog. Plain text with Markdown in it.
    pub notes: String,
    /// When it came out, as an ISO date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub published: Option<String>,
    /// Size of the download in bytes. 0 when this device cannot install it.
    #[ts(type = "number")]
    pub size: u64,
    /// The versions between the one that runs and this one, newest first, so that nobody misses what they brought.
    #[serde(default)]
    pub earlier: Vec<ReleaseNotes>,
}

/// What a version that was skipped brought.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct ReleaseNotes {
    pub version: String,
    /// Plain text with Markdown in it, as in [`Release::notes`].
    pub notes: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub published: Option<String>,
}

/// What the updater is busy with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum UpdatePhase {
    Idle,
    Checking,
    Downloading {
        #[ts(type = "number")]
        done: u64,
        #[ts(type = "number")]
        total: u64,
    },
    /// The new version lies checked on the device and can be installed.
    Ready,
    /// The last attempt did not work. Parcel tries again by itself later.
    Failed {
        error: ApiError,
    },
}

/// Parameters of `updates.auto`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct SetAutoUpdate {
    pub on: bool,
}
