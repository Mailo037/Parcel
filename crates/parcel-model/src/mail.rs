use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::AccountId;

/// Local number of a mail. It stays the same when the mail moves to another folder.
pub type MailId = i64;

/// The job of a folder, whatever its name is at the provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum FolderRole {
    Inbox,
    Drafts,
    Sent,
    Archive,
    Spam,
    Bin,
}

impl FolderRole {
    pub const ALL: [FolderRole; 6] =
        [FolderRole::Inbox, FolderRole::Drafts, FolderRole::Sent, FolderRole::Archive, FolderRole::Spam, FolderRole::Bin];

    pub fn as_str(self) -> &'static str {
        match self {
            FolderRole::Inbox => "inbox",
            FolderRole::Drafts => "drafts",
            FolderRole::Sent => "sent",
            FolderRole::Archive => "archive",
            FolderRole::Spam => "spam",
            FolderRole::Bin => "bin",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.as_str() == text)
    }
}

/// What a list shows: one folder across all mailboxes, every starred mail outside the bin and spam, or the mail
/// that comes back later. That one is missing in its own folder meanwhile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum View {
    Inbox,
    Starred,
    Snoozed,
    Drafts,
    Sent,
    Archive,
    Spam,
    Bin,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Person {
    /// May be empty. Then the address is shown.
    pub name: String,
    pub address: String,
}

/// One row of a list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct MailRow {
    #[ts(type = "number")]
    pub id: MailId,
    pub account: AccountId,
    pub folder: FolderRole,
    pub from: Person,
    pub to: Vec<Person>,
    /// Written from this mailbox. The list then shows the recipient.
    pub outgoing: bool,
    pub subject: String,
    /// The first words of the text.
    pub snippet: String,
    /// Milliseconds since 1970, UTC.
    #[ts(type = "number")]
    pub date: i64,
    pub unread: bool,
    pub starred: bool,
    pub answered: bool,
    pub has_files: bool,
    /// A code in the mail that somebody has to type in somewhere else, for example to sign in. Ready to be copied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub code: Option<String>,
    /// When it comes back to the inbox. Until then it is missing in the list of its folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub snoozed: Option<i64>,
    /// When it came back. In the inbox it stands at this time and not at its `date`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub back: Option<i64>,
}

/// Parameters of `mail.list`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct ListMail {
    pub view: View,
    /// Left out means all mailboxes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<AccountId>,
    #[serde(default)]
    pub unread_only: bool,
    /// `next` of the page before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cursor: Option<String>,
    /// 1 to 200. Left out means 60.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub limit: Option<u32>,
}

/// Parameters of `mail.search`. The answer is a [`MailPage`] from every folder but the bin.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct SearchMail {
    /// Every word has to be somewhere in the names, addresses, subject, text or file names. Capitals and accents do not count.
    pub words: String,
    /// Left out means all mailboxes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<AccountId>,
    #[serde(default)]
    pub unread_only: bool,
    #[serde(default)]
    pub starred_only: bool,
    #[serde(default)]
    pub with_files: bool,
    /// `next` of the page before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cursor: Option<String>,
    /// 1 to 200. Left out means 60.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub limit: Option<u32>,
}

/// Newest mail first. In `snoozed` the one that comes back next is the first.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct MailPage {
    pub mails: Vec<MailRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next: Option<String>,
}

/// Parameters of `mail.get`. The answer is a [`Mail`].
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct GetMail {
    #[ts(type = "number")]
    pub id: MailId,
}

/// A mail that is open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Mail {
    #[serde(flatten)]
    #[ts(flatten)]
    pub row: MailRow,
    pub cc: Vec<Person>,
    /// Only own drafts and sent mail have them.
    #[serde(default)]
    pub bcc: Vec<Person>,
    pub reply_to: Vec<Person>,
    pub body: MailBody,
    pub files: Vec<MailFile>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct MailBody {
    /// Cleaned HTML without scripts, forms and remote addresses. Pictures from the web carry their
    /// address in `data-remote-src`, or `data-remote-background` behind a cell, and stay unloaded until
    /// the person asks for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub html: Option<String>,
    /// Plain text. Always there, made from the HTML when the mail has no text part.
    pub text: String,
    /// The HTML has pictures that would be loaded from the web.
    pub remote_images: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum FileKind {
    Image,
    Document,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct MailFile {
    /// Number of the part inside the mail.
    pub part: u32,
    pub name: String,
    pub mime: String,
    #[ts(type = "number")]
    pub size: u64,
    pub kind: FileKind,
}

/// Parameters of `mail.mark`. Fields that are left out stay as they are.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct MarkMail {
    #[ts(type = "Array<number>")]
    pub ids: Vec<MailId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unread: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub starred: Option<bool>,
}

/// Parameters of `mail.move`. Undo is the same call with the old folder. Snoozed mail that is moved does not
/// come back any more, also when it is moved to the folder that it is in.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct MoveMail {
    #[ts(type = "Array<number>")]
    pub ids: Vec<MailId>,
    pub to: FolderRole,
}

/// Parameters of `mail.snooze`: received mail from the inbox or the archive goes out of sight and comes back to the
/// top of the inbox as unread mail. The server knows nothing of it before that.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct SnoozeMail {
    #[ts(type = "Array<number>")]
    pub ids: Vec<MailId>,
    /// Milliseconds since 1970. Left out, the mail is where it was before, as if nothing had happened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub until: Option<i64>,
}

/// Parameters of `mail.erase`: deletes mail in the bin or in spam for good.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct EraseMail {
    #[ts(type = "Array<number>")]
    pub ids: Vec<MailId>,
}

/// Parameters of `mail.read_all` and `mail.empty` (which only takes the bin and spam).
/// `mail.read_all` answers with the ids it changed, so that it can be undone.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct WholeView {
    pub view: View,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<AccountId>,
}

/// Parameters of `mail.refresh`: look for new mail now.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct RefreshMail {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<AccountId>,
}

/// Answer of `mail.counts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct ViewCount {
    pub view: View,
    pub account: AccountId,
    #[ts(type = "number")]
    pub total: u32,
    #[ts(type = "number")]
    pub unread: u32,
}

/// `data` of the `feature` event with the name `mail`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum MailEvent {
    /// The server refused a change of these mails for good, so they are as they were before. A mail that could
    /// not be uploaded stays on this computer.
    Refused {
        account: AccountId,
        #[ts(type = "Array<number>")]
        ids: Vec<MailId>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_survive_a_round_trip() {
        for role in FolderRole::ALL {
            assert_eq!(FolderRole::parse(role.as_str()), Some(role));
            assert_eq!(serde_json::to_value(role).unwrap(), role.as_str());
        }
    }

    #[test]
    fn an_open_mail_is_a_row_with_more_fields() {
        let mail = Mail {
            row: MailRow {
                id: 7,
                account: "a".into(),
                folder: FolderRole::Inbox,
                from: Person { name: String::new(), address: "x@y.example".into() },
                to: vec![],
                outgoing: false,
                subject: "Hi".into(),
                snippet: String::new(),
                date: 0,
                unread: true,
                starred: false,
                answered: false,
                has_files: false,
                code: None,
                snoozed: None,
                back: None,
            },
            cc: vec![],
            bcc: vec![],
            reply_to: vec![],
            body: MailBody::default(),
            files: vec![],
        };
        let json = serde_json::to_value(&mail).unwrap();
        assert_eq!(json["id"], 7);
        assert_eq!(serde_json::from_value::<Mail>(json).unwrap(), mail);
    }
}
