//! Who wrote what to whom, from the header of a mail.

use std::borrow::Cow;

use mail_parser::{Charset, HeaderName, Mailbox, MessageRef};
use parcel_model::Person;

use super::Envelope;
use super::text::{is_invisible, line};

const MAX_NAME: usize = 200;
const MAX_ADDRESS: usize = 320;
const MAX_SUBJECT: usize = 1_000;
const MAX_PEOPLE: usize = 2_000;
const MAX_REFERENCES: usize = 200;

/// Everything but the snippet, the files and the code.
pub fn read(mail: MessageRef) -> Envelope {
    let from = people(mail.all_from().flat_map(|list| list.mailboxes().collect::<Vec<_>>()));
    let sender = || people(mail.sender().into_iter().flat_map(|list| list.mailboxes()));
    let with_address = |person: &Person| !person.address.is_empty();
    // A name without an address is still better than nothing.
    let author = from.iter().find(|person| with_address(person)).cloned();
    let author = author.or_else(|| sender().into_iter().find(with_address)).or_else(|| from.into_iter().next());
    let return_path = || Some(Person { name: String::new(), address: address(mail.return_address()?) });

    let ids = |list: Option<mail_parser::TextList>| {
        list.into_iter().flat_map(|list| list.iter().filter_map(message_id).collect::<Vec<_>>()).collect::<Vec<_>>()
    };
    let mut references: Vec<String> = vec![];
    for id in ids(mail.references()).into_iter().chain(ids(mail.in_reply_to())) {
        if !references.contains(&id) {
            // The first one names the thread, the last ones are the closest.
            if references.len() == MAX_REFERENCES {
                references.remove(1);
            }
            references.push(id);
        }
    }

    Envelope {
        from: author.or_else(return_path).unwrap_or_default(),
        to: people(mail.all_to().flat_map(|list| list.mailboxes().collect::<Vec<_>>())),
        cc: people(mail.all_cc().flat_map(|list| list.mailboxes().collect::<Vec<_>>())),
        bcc: people(mail.bcc().into_iter().flat_map(|list| list.mailboxes())),
        reply_to: people(mail.reply_to().into_iter().flat_map(|list| list.mailboxes())),
        subject: line(mail.subject().unwrap_or_default(), MAX_SUBJECT),
        date: mail.date().filter(|date| date.is_valid()).map(|date| date.to_timestamp() * 1000),
        message_id: mail.message_id().and_then(message_id),
        references,
        snippet: String::new(),
        has_files: false,
        code: None,
    }
}

fn people<'m>(all: impl Iterator<Item = Mailbox<'m>>) -> Vec<Person> {
    let mut out: Vec<Person> = vec![];
    // `Doe, John <john@x.example>` without quotes arrives as two people. The first has no address.
    let mut surname: Option<String> = None;
    for mailbox in all {
        let mut person = person(&mailbox);
        if let Some(surname) = surname.take() {
            if person.address.is_empty() || person.name.is_empty() {
                out.push(Person { name: surname, address: String::new() });
            } else {
                person.name = format!("{surname}, {}", person.name);
            }
        }
        if person.address.is_empty() {
            surname = Some(person.name).filter(|name| !name.is_empty());
        } else {
            out.push(person);
        }
        if out.len() == MAX_PEOPLE {
            break;
        }
    }
    out.extend(surname.map(|name| Person { name, address: String::new() }));
    out
}

fn person(mailbox: &Mailbox) -> Person {
    let address = address(mailbox.address().unwrap_or_default());
    let name = line(mailbox.name().unwrap_or_default(), MAX_NAME);
    // Outlook writes 'name@x.example' with quotes that are part of the name.
    let quoted = name.strip_prefix('\'').and_then(|name| name.strip_suffix('\''));
    let name = quoted.unwrap_or(&name).trim();
    let name = if name.eq_ignore_ascii_case(&address) { String::new() } else { name.to_owned() };
    Person { name, address }
}

fn address(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace() && !c.is_control() && !is_invisible(*c)).take(MAX_ADDRESS).collect()
}

fn message_id(text: &str) -> Option<String> {
    let id = text.trim().trim_matches(['<', '>']);
    let good = !id.is_empty() && id.len() <= 998 && !id.contains(|c: char| c.is_whitespace() || c.is_control());
    good.then(|| id.to_owned())
}

/// Whether the sender's server says that there are no files. Exchange leaves the value empty then.
pub fn denies_files(mail: MessageRef) -> bool {
    let header = mail.headers().get(HeaderName::Other("X-MS-Has-Attach".into()));
    header.is_some_and(|header| header.raw_value().trim_ascii().is_empty())
}

/// Headers should be ASCII or UTF-8. Older programs write the charset of the mail into them as it is.
pub fn repaired(raw: &[u8]) -> Cow<'_, [u8]> {
    let end = raw.windows(2).position(|two| two == b"\n\n" || two == b"\n\r").map_or(raw.len(), |at| at + 1);
    let (header, body) = raw.split_at(end);
    if std::str::from_utf8(header).is_ok() {
        return Cow::Borrowed(raw);
    }
    let charset = charset_in(header).unwrap_or(WINDOWS);
    let mut out = Vec::with_capacity(raw.len() + 64);
    for line in header.split_inclusive(|byte| *byte == b'\n') {
        match std::str::from_utf8(line) {
            Ok(_) => out.extend_from_slice(line),
            Err(_) => out.extend_from_slice(charset.decode(line).as_bytes()),
        }
    }
    out.extend_from_slice(body);
    Cow::Owned(out)
}

/// What text without any sign of its charset is most likely written in.
pub const WINDOWS: Charset = Charset::Windows1252;

/// The first `charset=…` in a header or in the `<meta>` of a page, unless it is UTF-8.
pub fn charset_in(bytes: &[u8]) -> Option<Charset> {
    let start = bytes[..bytes.len().min(16 * 1024)].to_ascii_lowercase();
    let at = start.windows(8).position(|word| word == b"charset=")? + 8;
    let label: Vec<u8> = start[at..]
        .iter()
        .copied()
        .skip_while(|byte| matches!(byte, b'"' | b'\'' | b' '))
        .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b':'))
        .collect();
    Charset::from_label(&label).filter(|charset| *charset != Charset::Utf8)
}
