//! Plain text: control characters, format=flowed, and the first words for the list.

use std::borrow::Cow;

use linkify::{LinkFinder, LinkKind};

use super::html::escape;

const MAX_TEXT: usize = 2 * 1024 * 1024;

/// Removes what has no place in a name, a subject or the list: control characters, characters that turn
/// the direction of the text around, invisible ones, line breaks. At most `limit` characters.
pub fn line(text: &str, limit: usize) -> String {
    let mut out = String::new();
    let mut count = 0;
    let mut gap = false;
    // These join letters in Persian and Hindi and make up emoji, but newsletters also use them as padding.
    let mut joiner = None;
    for c in text.chars() {
        if c.is_whitespace() || c.is_control() {
            gap = true;
        } else if is_joiner(c) {
            joiner = Some(c);
            continue;
        } else if !is_invisible(c) {
            let before = if gap { Some(' ') } else { joiner };
            for c in before.filter(|_| !out.is_empty()).into_iter().chain([c]) {
                count += 1;
                if count > limit {
                    return out.trim_end_matches(|c| c == ' ' || is_joiner(c)).to_owned();
                }
                out.push(c);
            }
            gap = false;
        } else {
            continue;
        }
        joiner = None;
    }
    out
}

fn is_joiner(c: char) -> bool {
    matches!(c, '\u{200c}'..='\u{200f}' | '\u{61c}')
}

pub fn is_invisible(c: char) -> bool {
    matches!(c,
        // Turn the direction of text around.
        '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{206f}'
        | '\u{ad}' | '\u{34f}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
        | '\u{200b}' | '\u{2060}'..='\u{2065}' | '\u{2800}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}'
        | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// Brings text into one form: `\n` as line break, no control characters, nothing that is read backwards,
/// at most two empty lines in a row.
pub fn tidy(text: &str) -> String {
    let text = &text[..text.floor_char_boundary(MAX_TEXT)];
    let text = if text.contains('\r') { Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n")) } else { text.into() };
    let mut out = String::with_capacity(text.len());
    let mut empty = 0;
    for raw in text.split('\n') {
        // The mark of a signature is the only line whose last space matters.
        let line = if raw == "-- " { raw } else { raw.trim_end_matches(|c: char| c.is_whitespace() || is_padding(c)) };
        if line.is_empty() {
            empty += 1;
            continue;
        }
        if !out.is_empty() {
            out.extend(std::iter::repeat_n('\n', 1 + empty.min(2)));
        }
        empty = 0;
        out.extend(
            line.chars()
                .filter(|c| (!c.is_control() || *c == '\t') && !matches!(c, '\u{200b}' | '\u{202d}' | '\u{202e}' | '\u{feff}')),
        );
    }
    out
}

pub fn is_padding(c: char) -> bool {
    is_joiner(c) || is_invisible(c)
}

/// Joins the lines that a sender with `format=flowed` broke (RFC 3676).
pub fn unflow(text: &str, delete_space: bool) -> String {
    let mut out = String::new();
    // Quote depth of a line that goes on.
    let mut open = None;
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let depth = raw.bytes().take_while(|byte| *byte == b'>').count();
        let line = raw[depth..].strip_prefix(' ').unwrap_or(&raw[depth..]);
        let is_signature = line == "-- ";
        if open != Some(depth) || is_signature {
            if !out.is_empty() {
                out.push('\n');
            }
            out.extend(std::iter::repeat_n('>', depth.min(20)));
            if depth > 0 {
                out.push(' ');
            }
        }
        let goes_on = line.ends_with(' ') && !is_signature;
        out.push_str(if goes_on && delete_space { &line[..line.len() - 1] } else { line });
        open = goes_on.then_some(depth);
    }
    out
}

/// Some senders fill the text part with a note that there is nothing to read.
pub fn is_useful(text: &str) -> bool {
    let start = line(text, 400).to_lowercase();
    let is_note = start.chars().count() < 300
        && start.contains("html")
        && ["not support", "nicht", "enable", "client", "viewer", "view this", "view the"]
            .iter()
            .any(|word| start.contains(word));
    start.contains(char::is_alphanumeric) && !is_note
}

/// Plain text inside a mail that otherwise has HTML, for example the footer of a mailing list.
pub fn to_html(text: &str) -> String {
    let mut finder = LinkFinder::new();
    finder.url_must_have_scheme(true);
    let mut out = String::from("<div style=\"white-space:pre-wrap\">");
    for span in finder.spans(text) {
        let scheme = match span.kind() {
            Some(LinkKind::Url) => "",
            Some(LinkKind::Email) => "mailto:",
            _ => {
                escape(span.as_str(), &mut out);
                continue;
            }
        };
        out.push_str("<a href=\"");
        out.push_str(scheme);
        escape(span.as_str(), &mut out);
        out.push_str("\">");
        escape(span.as_str(), &mut out);
        out.push_str("</a>");
    }
    out.push_str("</div>");
    out
}
