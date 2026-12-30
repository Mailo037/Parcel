use serde::{Deserialize, Serialize};
use ts_rs::TS;

// The login of the website. The server answers these calls itself, the engine knows nothing about them.
// Nothing here has `Debug`, so that a password cannot reach a log by accident.

/// Answer of `login.status`: what the website needs before it opens.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum LoginStatus {
    /// Nobody has set a password yet. That needs the code from the server's console.
    Setup,
    /// This browser is not logged in.
    Closed,
    Open,
}

/// Parameters of `login.setup`.
#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct SetUpLogin {
    pub code: String,
    /// At least 10 characters.
    pub password: String,
}

/// Parameters of `login.enter`.
#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct EnterLogin {
    pub password: String,
}

/// Parameters of `login.change`. Every other browser has to log in again after that.
#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct ChangeLogin {
    pub old: String,
    /// At least 10 characters.
    pub new: String,
}

/// Answer of `login.setup`, `login.enter` and `login.change`.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum LoginAnswer {
    Done,
    /// The password or the code is wrong. The next try is possible after `wait` seconds.
    Wrong {
        wait: u32,
    },
    /// Nothing was checked, because there were too many wrong tries.
    TooEarly {
        wait: u32,
    },
}
