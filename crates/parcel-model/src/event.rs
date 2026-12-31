use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AccountId, ApiError};

/// Something changed. The interface answers by asking again, so an event never carries mail content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum Event {
    /// A mailbox was added, removed, renamed, or its state changed.
    AccountsChanged,
    /// Mail in this mailbox came, went or changed.
    MailChanged {
        account: AccountId,
    },
    /// New unread mail arrived in the inbox, or snoozed mail came back to it. Used for notifications.
    MailArrived {
        account: AccountId,
        #[ts(type = "Array<number>")]
        ids: Vec<i64>,
    },
    /// The provider's sign-in page came to a good end.
    OauthDone {
        flow: String,
        account: AccountId,
    },
    OauthFailed {
        flow: String,
        error: ApiError,
    },
    /// A feature outside the core of Parcel reports a change under its own name.
    Feature {
        name: String,
        #[ts(type = "unknown")]
        data: serde_json::Value,
    },
}
