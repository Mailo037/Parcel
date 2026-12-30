//! What is inside a mail. Pure functions: bytes in, clean data out. No network, no database.

use parcel_model::{MailBody, MailFile, Person};

use crate::FileContent;

/// What the list needs. Read from the header and, if it is there, the beginning of the text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Envelope {
    pub from: Person,
    pub to: Vec<Person>,
    pub cc: Vec<Person>,
    pub reply_to: Vec<Person>,
    pub subject: String,
    /// Milliseconds since 1970. Missing when the mail has no readable date, then use the arrival time.
    pub date: Option<i64>,
    /// Message-ID without angle brackets.
    pub message_id: Option<String>,
    /// References and In-Reply-To without angle brackets, oldest first, each one once.
    pub references: Vec<String>,
    /// The first words of the text, at most 200 characters, without line breaks.
    pub snippet: String,
    pub has_files: bool,
}

/// What the reader needs. Read from the whole mail.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Content {
    pub envelope: Envelope,
    pub body: MailBody,
    pub files: Vec<MailFile>,
}

/// `header` is `BODY[HEADER]`, `start` the first bytes of `BODY[TEXT]`, possibly cut off anywhere or empty.
pub fn envelope(_header: &[u8], _start: &[u8]) -> Envelope {
    Envelope::default()
}

/// Reads a whole mail (`BODY[]`). Never fails: a broken mail shows what can be read.
pub fn content(_raw: &[u8]) -> Content {
    Content::default()
}

/// The file with this number, as listed in [`Content::files`].
pub fn file(_raw: &[u8], _part: u32) -> Option<FileContent> {
    None
}
