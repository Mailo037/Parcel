use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AccountId, FileKind, MailId, Person};

/// Local number of a mail that is being written. It keeps the number while it waits in `schedule`.
pub type DraftId = i64;

/// The files of one mail may be this large together. Most providers refuse more.
pub const FILES_LIMIT: u64 = 25 * 1024 * 1024;

/// How a new mail relates to the one it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum Answer {
    Reply,
    ReplyAll,
    /// Takes the files of the original along.
    Forward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct AnswerTo {
    #[ts(type = "number")]
    pub mail: MailId,
    pub how: Answer,
}

/// A file that lies in another mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct FileInMail {
    #[ts(type = "number")]
    pub mail: MailId,
    pub part: u32,
}

/// Parameters of `compose.start`: begins a mail. The answer is a [`Draft`] with everything filled in
/// that follows from the original: recipients, subject, sender, files.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct StartDraft {
    /// The mailbox to write from. Left out, it is the one of the original, or the first one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<AccountId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub to: Option<Vec<Person>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub answer: Option<AnswerTo>,
    /// Message-ID of an own mail that this one follows up on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub follows: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub files: Option<Vec<FileInMail>>,
}

/// Parameters of `compose.open`: goes on with a mail from the drafts folder. The answer is a [`Draft`].
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct OpenDraft {
    #[ts(type = "number")]
    pub mail: MailId,
}

/// Parameters of `compose.get` and `compose.close`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct DraftRef {
    #[ts(type = "number")]
    pub id: DraftId,
}

/// What the person writes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct DraftContent {
    /// The mailbox that sends it.
    pub account: AccountId,
    pub to: Vec<Person>,
    pub cc: Vec<Person>,
    pub bcc: Vec<Person>,
    pub subject: String,
    /// Plain text. The HTML version is made from it.
    pub text: String,
    /// The lines above the original mail, in the language of the person, for example
    /// "On 12 January, Jonas Weber wrote:". Left out, the original is not sent along.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub original_intro: Option<String>,
    /// Remind the person when nobody has answered after this many days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub remind_days: Option<u32>,
}

/// Parameters of `compose.save`. The interface calls it while the person writes.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct SaveDraft {
    #[ts(type = "number")]
    pub id: DraftId,
    #[serde(flatten)]
    #[ts(flatten)]
    pub content: DraftContent,
}

/// A mail that is being written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Draft {
    #[ts(type = "number")]
    pub id: DraftId,
    #[serde(flatten)]
    #[ts(flatten)]
    pub content: DraftContent,
    pub files: Vec<DraftFile>,
    /// The mail that is answered or forwarded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub original: Option<OriginalMail>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct OriginalMail {
    pub how: Answer,
    pub from: Person,
    pub to: Vec<Person>,
    pub subject: String,
    #[ts(type = "number")]
    pub date: i64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct DraftFile {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub mime: String,
    #[ts(type = "number")]
    pub size: u64,
    pub kind: FileKind,
}

/// Parameters of `compose.attach`: announces a file. The answer is a [`DraftFile`], its content
/// follows in pieces with `compose.upload`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct AttachFile {
    #[ts(type = "number")]
    pub id: DraftId,
    pub name: String,
    /// May be empty when the system does not know it.
    pub mime: String,
    #[ts(type = "number")]
    pub size: u64,
}

/// Parameters of `compose.upload`: the next piece of a file, at most 1 MB.
#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct UploadPiece {
    #[ts(type = "number")]
    pub file: i64,
    /// Where the piece begins.
    #[ts(type = "number")]
    pub offset: u64,
    /// Base64.
    pub data: String,
}

/// Parameters of `compose.detach`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct DetachFile {
    #[ts(type = "number")]
    pub file: i64,
}

/// Parameters of `compose.rename`: a new name for a file of a draft.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct RenameFile {
    #[ts(type = "number")]
    pub file: i64,
    pub name: String,
}

/// Parameters of `compose.read`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct ReadFile {
    #[ts(type = "number")]
    pub file: i64,
}

/// Answer of `compose.read`: what a file of a draft holds, to look at it before it leaves.
#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct DraftFileContent {
    pub mime: String,
    /// Base64.
    pub data: String,
}

/// Answer of `compose.close`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct ClosedDraft {
    /// The mail lies in the drafts folder now. An empty one is thrown away instead.
    pub kept: bool,
}

/// Parameters of `compose.people`: suggestions while somebody types a recipient. The answer is a list of [`Person`].
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct FindPeople {
    pub words: String,
}
