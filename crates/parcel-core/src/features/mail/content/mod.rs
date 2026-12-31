//! What is inside a mail. Pure functions: bytes in, clean data out. No network, no database.

mod code;
mod files;
mod header;
mod html;
mod snippet;
mod text;

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

use mail_parser::{Charset, MessageParser, MessagePart, MessageRef, PartFlags, PartKind, html_to_text};
use parcel_model::{MailBody, MailFile, Person};

use crate::FileContent;
use html::{Page, Pictures, TextStyle};

const MAX_PARTS: usize = 1_000;
const MAX_NESTING: usize = 32;

/// What the list needs. Read from the header and, if it is there, the beginning of the text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Envelope {
    pub from: Person,
    pub to: Vec<Person>,
    pub cc: Vec<Person>,
    /// Only own drafts and sent mail have them.
    pub bcc: Vec<Person>,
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
    /// What somebody has to type in somewhere else, for example to sign in. Ready to be copied.
    pub code: Option<String>,
}

/// What the reader needs. Read from the whole mail.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Content {
    pub envelope: Envelope,
    pub body: MailBody,
    pub files: Vec<MailFile>,
}

/// `header` is `BODY[HEADER]`, `start` the first bytes of `BODY[TEXT]`, possibly cut off anywhere or empty.
pub fn envelope(header: &[u8], start: &[u8]) -> Envelope {
    let mut raw = header.trim_ascii_end().to_vec();
    raw.extend_from_slice(b"\r\n\r\n");
    raw.extend_from_slice(start);
    open(&raw, |mail| {
        let layout = Layout::of(mail);
        let mut envelope = header::read(mail);
        envelope.snippet = layout.snippet();
        envelope.has_files = layout.probably_has_files(mail);
        envelope.code = layout.code(&envelope.subject, !start.ends_with(b"\n"));
        envelope
    })
}

/// Reads a whole mail (`BODY[]`). Never fails: a broken mail shows what can be read.
pub fn content(raw: &[u8]) -> Content {
    open(raw, |mail| {
        let layout = Layout::of(mail);
        let mut envelope = header::read(mail);
        envelope.snippet = layout.snippet();
        envelope.code = layout.code(&envelope.subject, false);
        let (body, shown) = layout.body(html::is_forwarded(&envelope.subject));
        let files: Vec<_> = layout.files.iter().filter(|part| !shown.contains(&part.id())).map(files::describe).collect();
        envelope.has_files = !files.is_empty();
        Content { envelope, body, files }
    })
}

/// The file with this number, as listed in [`Content::files`].
pub fn file(raw: &[u8], part: u32) -> Option<FileContent> {
    open(raw, |mail| {
        let part = mail.parts().find(|there| there.id() == part && files::is_file(there))?;
        let MailFile { name, mime, .. } = files::describe(&part);
        Some(FileContent { name, mime, bytes: part.decoded().into_owned() })
    })
}

/// The numbers of the parts depend on these settings, so every function reads a mail the same way.
fn open<T: Default>(raw: &[u8], read: impl Fn(MessageRef) -> T) -> T {
    let parser = MessageParser::new().max_parts(MAX_PARTS).max_depth(MAX_NESTING).max_encoded_nesting(1);
    let raw = header::repaired(raw);
    match parser.parse(&raw) {
        Some(mail) => read(mail.root()),
        // Without any header everything is text.
        None => parser.parse(&[b"\r\n", &*raw].concat()).map_or_else(T::default, |mail| read(mail.root())),
    }
}

/// The parsers for HTML are the work of others and read what strangers wrote. Should one of them ever fail,
/// the mail still has its text. Tests do not catch anything, so that they find such a mail.
fn guarded<T>(read: impl FnOnce() -> T) -> Option<T> {
    if cfg!(test) { Some(read()) } else { catch_unwind(AssertUnwindSafe(read)).ok() }
}

/// Which part of a mail is what.
struct Layout<'m> {
    text: Vec<MessagePart<'m>>,
    html: Vec<MessagePart<'m>>,
    files: Vec<MessagePart<'m>>,
}

impl<'m> Layout<'m> {
    fn of(mail: MessageRef<'m>) -> Self {
        let text: Vec<_> = mail.text_body().filter(MessagePart::is_text).collect();
        let html: Vec<_> = mail.html_body().filter(MessagePart::is_text).collect();
        let is_body = |part: &MessagePart| text.iter().chain(&html).any(|body| body.id() == part.id());
        let mut files: Vec<_> = mail.parts().filter(|part| !is_body(part) && files::is_file(part)).collect();
        files::drop_repeated_invitation(&mut files);
        Self { text, html, files }
    }

    fn has_html(&self) -> bool {
        self.html.iter().any(is_html)
    }

    /// The text parts, unless they are empty or only say that there is HTML.
    fn plain_text(&self) -> Option<String> {
        if self.text.iter().any(is_html) {
            return None;
        }
        let text = self.text.iter().map(plain_text).filter(|text| !text.is_empty()).collect::<Vec<_>>().join("\n\n");
        (!self.has_html() || text::is_useful(&text)).then_some(text)
    }

    fn snippet(&self) -> String {
        if let Some(text) = self.plain_text() {
            return snippet::snippet(&text);
        }
        let words = |style| snippet::snippet(&self.html_text(style));
        // A mail that is only pictures still has their descriptions.
        let read = || Some(words(TextStyle::Words)).filter(|words| !words.is_empty()).unwrap_or_else(|| words(TextStyle::Full));
        guarded(read).unwrap_or_else(|| snippet::snippet(&self.rough_text()))
    }

    /// The beginning of the HTML as text.
    fn html_text(&self, style: TextStyle) -> String {
        let pages = self.html.iter().map(|part| match is_html(part) {
            true => Page::beginning(&decoded_text(part)).text(style),
            false => plain_text(part),
        });
        pages.collect::<Vec<_>>().join("\n")
    }

    /// `is_cut` says that the end of the mail may be missing. Then the last word can be half a code.
    fn code(&self, subject: &str, is_cut: bool) -> Option<String> {
        let find = |text: &str, parts: &[MessagePart]| {
            let is_cut = parts.last().is_some_and(|part| match part.parent() {
                Some(_) => part.flags().contains(PartFlags::MISSING_DELIMITER),
                None => is_cut,
            });
            code::find(subject, if is_cut { code::without_end(text) } else { text })
        };
        let plain = self.plain_text().and_then(|text| find(&text, &self.text));
        if plain.is_some() || !self.has_html() {
            return plain;
        }
        // The plain text of some mails only says that there is a code.
        guarded(|| find(&self.html_text(TextStyle::Words), &self.html)).flatten()
    }

    /// The text, and the parts that are visible in it as pictures.
    fn body(&self, forwarded: bool) -> (MailBody, HashSet<u32>) {
        let plain = self.plain_text();
        if !self.has_html() {
            return (MailBody { text: plain.unwrap_or_default(), ..Default::default() }, HashSet::new());
        }
        guarded(|| self.html_body(plain.as_deref(), forwarded)).unwrap_or_else(|| {
            let text = plain.unwrap_or_else(|| self.rough_text());
            (MailBody { text, ..Default::default() }, HashSet::new())
        })
    }

    fn html_body(&self, plain: Option<&str>, forwarded: bool) -> (MailBody, HashSet<u32>) {
        let mut pictures = Pictures::new(self.files.iter().copied().filter(files::is_picture));
        let mut body = MailBody::default();
        let mut shown = HashSet::new();
        let mut html = Some(String::new());
        let mut texts = vec![];
        for part in &self.html {
            let source = if is_html(part) { decoded_text(part) } else { text::to_html(&plain_text(part)).into() };
            let page = Page::read(&source, &mut pictures);
            if plain.is_none() {
                texts.push(text::tidy(&page.text(TextStyle::Full)));
            }
            html = html.zip(page.clean(&pictures, forwarded)).map(|(html, clean)| {
                body.remote_images |= clean.remote_images;
                shown.extend(clean.shown);
                html + &clean.html
            });
        }
        texts.retain(|text| !text.is_empty());
        body.text = plain.map_or_else(|| texts.join("\n\n"), str::to_owned);
        match html {
            Some(_) => (MailBody { html, ..body }, shown),
            None => (MailBody { remote_images: false, ..body }, HashSet::new()),
        }
    }

    /// For the case that nothing else can read the HTML.
    fn rough_text(&self) -> String {
        let texts = self.html.iter().map(|part| text::tidy(&html_to_text(&decoded_text(part))));
        texts.collect::<Vec<_>>().join("\n\n")
    }

    /// For a mail that may be cut off: judges by the parts that arrived and by how it is built.
    fn probably_has_files(&self, mail: MessageRef) -> bool {
        let html: Vec<_> = self.html.iter().filter(|part| is_html(part)).map(decoded_text).collect();
        let is_shown = |part: &MessagePart| {
            let in_related = part.parent().is_some_and(|parent| parent.is_content_type("multipart", "related"));
            let is_cut = part.flags().intersects(PartFlags::NO_BLANK_LINE | PartFlags::MISSING_DELIMITER);
            files::is_picture(part)
                && match part.content_id() {
                    Some(id) => html.iter().any(|html| html.contains(id) || html::decoded(html).contains(id)),
                    None => in_related && is_cut,
                }
        };
        if self.files.iter().any(|part| !is_shown(part)) {
            return true;
        }
        // Files come after the text, and `multipart/mixed` is there to hold them.
        let is_open =
            |part: MessagePart| part.is_content_type("multipart", "mixed") && part.flags().contains(PartFlags::UNTERMINATED);
        mail.parts().any(is_open) && !header::denies_files(mail)
    }
}

fn is_html(part: &MessagePart) -> bool {
    matches!(part.kind(), PartKind::Html)
}

fn plain_text(part: &MessagePart) -> String {
    let is = |name: &str, value: &str| {
        let there = part.content_type().and_then(|kind| kind.attribute(name));
        there.is_some_and(|there| there.eq_ignore_ascii_case(value))
    };
    let text = decoded_text(part);
    if is("format", "flowed") { text::tidy(&text::unflow(&text, is("delsp", "yes"))) } else { text::tidy(&text) }
}

/// The text of a part in its charset, or in the most likely one when the mail names none or a wrong one.
fn decoded_text<'m>(part: &MessagePart<'m>) -> Cow<'m, str> {
    let label = part.content_type().and_then(|kind| kind.attribute("charset"));
    let declared = label.and_then(|label| Charset::from_label(label.as_bytes()));
    // Programs also write these two when they do not know.
    if declared.is_some_and(|charset| charset != Charset::Utf8 && charset != header::WINDOWS) {
        return part.text().unwrap_or_default();
    }
    let bytes = part.decoded();
    let is_utf8 = match std::str::from_utf8(&bytes) {
        Ok(text) => !text.is_ascii(),
        // Cut off in the middle of a character.
        Err(error) if error.error_len().is_none() => error.valid_up_to() > 0,
        // One bad byte in good text.
        Err(_) => bytes.utf8_chunks().any(|chunk| !chunk.valid().is_ascii()),
    };
    let charset = if is_utf8 {
        Charset::Utf8
    } else if let Some(charset) = declared.filter(|charset| *charset == header::WINDOWS) {
        charset
    } else if bytes.windows(3).any(|three| three == b"\x1b$B") {
        Charset::Iso2022Jp
    } else {
        is_html(part).then(|| header::charset_in(&bytes)).flatten().unwrap_or(header::WINDOWS)
    };
    Cow::Owned(charset.decode(&bytes).into_owned())
}
