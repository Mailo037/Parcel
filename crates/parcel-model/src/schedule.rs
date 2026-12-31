use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AccountId, DraftId, ErrorCode, MailId, Person};

/// Parameters of `schedule.add`: the mail is finished and may leave. Also changes the time of one that
/// waits already, and brings back one that was removed. The answer is a [`Planned`].
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct PlanMail {
    #[ts(type = "number")]
    pub id: DraftId,
    /// Milliseconds since 1970. Left out, it leaves right away: a few seconds later, so that "Undo" works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub at: Option<i64>,
}

/// Parameters of
/// `schedule.pause`: the person opens it to change it, so it must not leave meanwhile;
/// `schedule.take_back`: it is not planned any more and is a draft again;
/// `schedule.remove`: it is thrown away. `schedule.add` still brings it back for a while.
/// All three fail with `already_sent` when it is too late.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct PlannedRef {
    #[ts(type = "number")]
    pub id: DraftId,
}

/// Parameters of `schedule.list`. The answer is an [`Outbox`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct ListOutbox {
    /// Left out means all mailboxes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<AccountId>,
}

/// Everything that waits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Outbox {
    /// Mail that has not left yet, the next one first. A mail that leaves right away
    /// only shows up here when something went wrong.
    pub planned: Vec<Planned>,
    /// Sent mail that should have been answered by now, the oldest first.
    pub unanswered: Vec<Unanswered>,
}

/// A mail that waits for its time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Planned {
    #[ts(type = "number")]
    pub id: DraftId,
    pub account: AccountId,
    pub to: Vec<Person>,
    pub subject: String,
    /// The first words of the text.
    pub snippet: String,
    pub has_files: bool,
    #[ts(type = "number")]
    pub send_at: i64,
    pub state: PlannedState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum PlannedState {
    Waiting,
    Sending,
    /// It could not leave. Parcel tries again by itself at `next`.
    Retrying {
        code: ErrorCode,
        #[ts(type = "number")]
        next: i64,
    },
    /// Somebody opened it to change it and has not planned it again.
    Paused,
    /// It does not leave until the person changes something.
    Failed {
        code: ErrorCode,
        /// The recipients that the provider refused.
        refused: Vec<String>,
    },
}

/// A sent mail that nobody has answered in time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Unanswered {
    #[ts(type = "number")]
    pub id: i64,
    pub account: AccountId,
    pub to: Vec<Person>,
    pub subject: String,
    /// For `follows` of `compose.start`.
    pub message_id: String,
    /// The copy in the sent folder, if it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub mail: Option<MailId>,
    #[ts(type = "number")]
    pub sent_at: i64,
    #[ts(type = "number")]
    pub due_at: i64,
}

/// Parameters of `schedule.dismiss`: the person does not wait for this answer any more.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct DismissReminder {
    #[ts(type = "number")]
    pub id: i64,
}

/// Parameters of `schedule.remind`: remind again at this time. Also undoes `schedule.dismiss`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct RemindAt {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub at: i64,
}

/// `data` of the `feature` event with the name `schedule`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum ScheduleEvent {
    /// Ask `schedule.list` again.
    Changed,
    /// A mail left.
    Sent {
        #[ts(type = "number")]
        id: DraftId,
        account: AccountId,
        /// The provider took it, but is known to lose some mail without a word.
        unconfirmed: bool,
    },
    /// A mail that was meant to leave right away has to wait. Parcel tries again by itself.
    Delayed {
        #[ts(type = "number")]
        id: DraftId,
        account: AccountId,
        code: ErrorCode,
    },
    /// A mail could not leave and waits for the person. It is in the list with its reason.
    Failed {
        #[ts(type = "number")]
        id: DraftId,
        account: AccountId,
        code: ErrorCode,
    },
}
