//! Reads the sample mails in `crates/parcel-core/tests/mails`, small mails written here, and broken versions of both.

mod codes;
mod envelopes;
mod files;
mod hostile;
mod pages;

use super::*;

/// The samples by name, without `.eml`.
fn samples() -> Vec<(String, Vec<u8>)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mails");
    let paths = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let mut mails: Vec<_> = paths
        .filter(|path| path.extension().is_some_and(|ending| ending == "eml"))
        .map(|path| (path.file_stem().unwrap().to_str().unwrap().to_owned(), std::fs::read(&path).unwrap()))
        .collect();
    mails.sort();
    assert!(mails.len() >= 15);
    mails
}

fn sample(name: &str) -> Vec<u8> {
    samples().into_iter().find(|(there, _)| there == name).unwrap().1
}

/// Header and body as IMAP hands them out.
fn split(raw: &[u8]) -> (&[u8], &[u8]) {
    let end = raw.windows(4).position(|four| four == b"\r\n\r\n").map_or(raw.len(), |at| at + 4);
    raw.split_at(end)
}

/// A mail with these header lines and this body.
fn mail(header: &str, body: &str) -> Vec<u8> {
    format!("{}\r\n\r\n{body}", header.replace('\n', "\r\n")).into_bytes()
}

fn html_mail(html: &str) -> Vec<u8> {
    mail("Content-Type: text/html; charset=utf-8", html)
}

/// The cleaned HTML of a mail that is only HTML.
fn clean(html: &str) -> String {
    let html = content(&html_mail(html)).body.html.expect("HTML");
    hostile::assert_harmless(&html);
    html
}

fn text_of(html: &str) -> String {
    content(&html_mail(html)).body.text
}
