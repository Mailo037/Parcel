//! The whole text of a mail.
//!
//! Small mails are kept as they are. From big ones the files are cut out: the mail keeps its structure, and
//! where a file was there is only a note about where to find it. So opening a mail with a video in it
//! is quick, and reading it again works without a connection.

use base64::Engine as _;
use base64::alphabet::STANDARD as ALPHABET;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, STANDARD as BASE64};
use parcel_model::{ApiError, ApiResult, ErrorCode, MailId};
use rusqlite::{OptionalExtension, Result, Transaction, params};

use super::keeper::{Load, Shared, now};
use super::wire::Part;
use super::{content, store};
use crate::FileContent;

/// Up to this size a mail is loaded and kept as it is.
const WHOLE: u32 = 1024 * 1024;
/// Files above this size are cut out of bigger mails.
const BIG_FILE: u32 = 128 * 1024;
/// Texts above this size are read and not kept.
const KEEP: usize = 4 * 1024 * 1024;
/// How much is loaded at once. Between two pieces the connection can do something else, and one piece has to
/// arrive in less than a minute, also with 64 kbit/s.
const PIECE: u32 = 256 * 1024;
/// More than any provider accepts for one mail.
const LIMIT: usize = 200 * 1024 * 1024;
/// So much text is kept for each mailbox. The mails that were not opened for the longest time go first.
const BUDGET: i64 = 300 * 1024 * 1024;
/// The texts of so many of the newest mails in the inbox are loaded ahead, up to this size each. The same number of the
/// ones that came back or will do so next.
const AHEAD: u32 = 60;
const AHEAD_SIZE: u32 = 300 * 1024;

/// What is known about the text of a mail.
pub struct Text {
    pub raw: Vec<u8>,
    /// Big files were left out.
    pub cut: bool,
}

/// Keeps a loaded text.
pub fn save(tx: &Transaction<'_>, id: MailId, raw: &[u8], cut: bool, now: i64) -> Result<()> {
    if raw.len() > KEEP { Ok(()) } else { write(tx, id, raw, cut, now) }
}

/// Keeps a message that was written here, whatever its size. It exists nowhere else until it is uploaded.
pub fn save_own(tx: &Transaction<'_>, id: MailId, raw: &[u8], now: i64) -> Result<()> {
    write(tx, id, raw, false, now)
}

fn write(tx: &Transaction<'_>, id: MailId, raw: &[u8], cut: bool, now: i64) -> Result<()> {
    // The mail may have been deleted while its text was on the way.
    tx.prepare_cached(
        "INSERT OR REPLACE INTO mail_texts (mail, raw, size, cut, used)
         SELECT id, ?2, ?3, ?4, ?5 FROM mails WHERE id = ?1",
    )?
    .execute(params![id, raw, raw.len() as i64, cut, now])?;
    Ok(())
}

/// Forgets a text that was only kept until it was uploaded.
pub fn trim(tx: &Transaction<'_>, id: MailId) -> Result<()> {
    tx.execute("DELETE FROM mail_texts WHERE mail = ?1 AND size > ?2", params![id, WHOLE])?;
    Ok(())
}

pub fn prune(tx: &Transaction<'_>, account: &str) -> Result<()> {
    // What was not uploaded yet exists nowhere else.
    tx.execute(
        "DELETE FROM mail_texts WHERE mail IN (
           SELECT mail FROM (SELECT t.mail, sum(t.size) OVER (ORDER BY t.used DESC, t.mail) AS total
                             FROM mail_texts t JOIN mails m ON m.id = t.mail WHERE m.account = ?1 AND m.uid IS NOT NULL)
           WHERE total > ?2)",
        params![account, BUDGET],
    )?;
    Ok(())
}

/// Mails without a text that somebody will probably open: on top of the inbox, and what waits to come back there.
/// As id, folder, number and size. A mail can be in there twice.
pub fn missing_ahead(tx: &Transaction<'_>, account: &str) -> Result<Vec<(MailId, i64, u32, u32)>> {
    tx.prepare_cached(
        "SELECT id, folder, uid, size FROM (
           SELECT * FROM (SELECT id, folder, uid, size FROM mails INDEXED BY mails_back
                          WHERE back IS NOT NULL AND account = ?1 AND role = 'inbox' ORDER BY back DESC, id DESC LIMIT ?2)
           UNION ALL
           SELECT * FROM (SELECT id, folder, uid, size FROM mails
                          WHERE account = ?1 AND role = 'inbox' ORDER BY date DESC, id DESC LIMIT ?2)
           UNION ALL
           SELECT * FROM (SELECT id, folder, uid, size FROM mails INDEXED BY mails_snoozed
                          WHERE snoozed IS NOT NULL AND account = ?1 ORDER BY snoozed, id LIMIT ?2)) m
         WHERE uid IS NOT NULL AND size <= ?3 AND NOT EXISTS (SELECT 1 FROM mail_texts t WHERE t.mail = m.id)",
    )?
    .query_map(params![account, AHEAD, AHEAD_SIZE], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
    .collect()
}

/// A step on the way to a mail without its files.
#[derive(Debug, PartialEq)]
enum Piece {
    Text(String),
    Section(String),
    Note { section: String, size: u32 },
}

/// Plans how to load a mail without its big files. None when there is nothing to leave out.
fn plan(whole: &Part) -> Option<Vec<Piece>> {
    fn add(part: &Part, path: &str, pieces: &mut Vec<Piece>) {
        match part {
            Part::Leaf { size, file } => {
                let section = if path.is_empty() { "TEXT" } else { path };
                pieces.push(if *file && *size > BIG_FILE {
                    Piece::Note { section: section.into(), size: *size }
                } else {
                    Piece::Section(section.into())
                });
            }
            Part::Branch { boundary, parts } => {
                for (index, part) in parts.iter().enumerate() {
                    let number = index + 1;
                    let path = if path.is_empty() { number.to_string() } else { format!("{path}.{number}") };
                    pieces.push(Piece::Text(format!("\r\n--{boundary}\r\n")));
                    pieces.push(Piece::Section(format!("{path}.MIME")));
                    add(part, &path, pieces);
                }
                pieces.push(Piece::Text(format!("\r\n--{boundary}--\r\n")));
            }
        }
    }
    let mut pieces = vec![Piece::Section("HEADER".into())];
    add(whole, "", &mut pieces);
    let worth_it = pieces.iter().any(|piece| matches!(piece, Piece::Note { .. })) && pieces.len() < 100;
    worth_it.then_some(pieces)
}

const NOTE: &str = "parcel left out ";

fn note(section: &str, size: u32) -> String {
    BASE64.encode(format!("{NOTE}{section} {size}"))
}

/// Reads the note in place of a file: the section of the mail and its encoded size.
fn read_note(file: &[u8]) -> Option<(String, u64)> {
    let (section, size) = std::str::from_utf8(file).ok()?.strip_prefix(NOTE)?.split_once(' ')?;
    let plain = section.chars().all(|letter| letter.is_ascii_digit() || letter == '.') || section == "TEXT";
    plain.then_some((section.to_owned(), size.trim().parse().ok()?))
}

/// Size of a file, from the size of its base64 with a line break after every 76 letters.
fn decoded_size(encoded: u64) -> u64 {
    encoded * 57 / 78
}

fn decode(encoded: &[u8]) -> Option<Vec<u8>> {
    let lenient = GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true);
    let letters: Vec<u8> =
        encoded.iter().copied().filter(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/')).collect();
    // A single letter at the end cannot stand for anything. The file was cut off there.
    let whole = letters.len() - usize::from(letters.len() % 4 == 1);
    GeneralPurpose::new(&ALPHABET, lenient).decode(&letters[..whole]).ok()
}

impl Shared {
    /// The text of a mail, from the database or from the server.
    pub async fn text(&self, id: MailId) -> ApiResult<Text> {
        let missing = move || ApiError::not_found(format!("no such mail: {id}"));
        let (account, size, text) = self
            .db(move |tx| {
                let row: Option<(String, u32)> = tx
                    .query_row("SELECT account, size FROM mails WHERE id = ?1", [id], |row| Ok((row.get(0)?, row.get(1)?)))
                    .optional()?;
                let Some((account, size)) = row else { return Ok(None) };
                let text = tx
                    .query_row("UPDATE mail_texts SET used = ?2 WHERE mail = ?1 RETURNING raw, cut", params![id, now()], |row| {
                        Ok(Text { raw: row.get(0)?, cut: row.get(1)? })
                    })
                    .optional()?;
                Ok(Some((account, size, text)))
            })
            .await?
            .ok_or_else(missing)?;
        if let Some(text) = text {
            return Ok(text);
        }
        let mut pieces = None;
        if size > WHOLE {
            let structure = self.load(&account, |reply| Load::Structure { mail: id, reply }).await?;
            pieces = structure.as_ref().and_then(plan);
        }
        let text = match pieces {
            Some(pieces) => match self.without_files(&account, id, &pieces).await {
                Ok(raw) => Text { raw, cut: true },
                // The server does not agree with itself about the parts.
                Err(error) if error.code == ErrorCode::NotFound => {
                    Text { raw: self.section(&account, id, "").await?, cut: false }
                }
                Err(error) => return Err(error),
            },
            None => Text { raw: self.section(&account, id, "").await?, cut: false },
        };
        let (raw, cut) = (text.raw.clone(), text.cut);
        self.db(move |tx| save(tx, id, &raw, cut, now())).await?;
        Ok(text)
    }

    /// Loads a part of a mail in pieces. An empty section is the whole mail.
    async fn section(&self, account: &str, mail: MailId, section: &str) -> ApiResult<Vec<u8>> {
        let mut all = vec![];
        loop {
            let (section, from) = (section.to_owned(), all.len() as u32);
            let piece = self.load(account, |reply| Load::Section { mail, section, from, length: PIECE, reply }).await?;
            let last = piece.len() < PIECE as usize;
            all.extend(piece);
            if last {
                return Ok(all);
            }
            if all.len() > LIMIT {
                return Err(ApiError::with(ErrorCode::Unsupported, "the mail is too big"));
            }
        }
    }

    async fn without_files(&self, account: &str, mail: MailId, pieces: &[Piece]) -> ApiResult<Vec<u8>> {
        let mut raw = vec![];
        for piece in pieces {
            match piece {
                Piece::Text(text) => raw.extend(text.as_bytes()),
                Piece::Note { section, size } => raw.extend(note(section, *size).into_bytes()),
                Piece::Section(section) => {
                    raw.extend(self.section(account, mail, section).await?);
                    // The header of a part ends with an empty line. Not every server sends it along.
                    if section.ends_with(".MIME") && !raw.ends_with(b"\r\n\r\n") {
                        raw.extend(b"\r\n");
                    }
                }
            }
        }
        Ok(raw)
    }

    /// A file from a mail. None when the mail has no such part.
    pub async fn file(&self, id: MailId, part: u32) -> ApiResult<Option<FileContent>> {
        let Text { raw, cut } = self.text(id).await?;
        let file = tokio::task::spawn_blocking(move || content::file(&raw, part)).await.map_err(ApiError::internal)?;
        let Some(mut file) = file else { return Ok(None) };
        if cut && let Some((section, _)) = read_note(&file.bytes) {
            let account = self
                .db(move |tx| tx.query_row("SELECT account FROM mails WHERE id = ?1", [id], |row| row.get::<_, String>(0)))
                .await?;
            let encoded = self.section(&account, id, &section).await?;
            file.bytes = decode(&encoded).ok_or_else(|| ApiError::internal("a file in a mail is damaged"))?;
        }
        Ok(Some(file))
    }
}

/// Reads a text. Files that were left out get the size they really have, more or less.
pub fn read(text: &Text) -> content::Content {
    let mut content = content::content(&text.raw);
    if text.cut {
        for file in &mut content.files {
            let left_out = content::file(&text.raw, file.part).and_then(|file| read_note(&file.bytes));
            if let Some((_, size)) = left_out {
                file.size = decoded_size(size);
            }
        }
    }
    content
}

/// Puts a Message-ID into a message without one, so that it is recognised when it comes back from the server.
pub fn with_message_id(raw: Vec<u8>) -> (Vec<u8>, content::Content) {
    let content = content::content(&raw);
    if content.envelope.message_id.is_some() {
        return (raw, content);
    }
    let from = &content.envelope.from.address;
    let domain = from.rsplit_once('@').map_or("localhost", |(_, domain)| domain);
    let mut random = [0u8; 12];
    // Without randomness the time has to do.
    let _ = getrandom::fill(&mut random);
    let print = store::hash(&format!("{random:?} {}", now()));
    let mut marked = format!("Message-ID: <{print:x}.{}@{domain}>\r\n", now()).into_bytes();
    marked.extend(raw);
    let content = content::content(&marked);
    (marked, content)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(size: u32, file: bool) -> Part {
        Part::Leaf { size, file }
    }

    #[test]
    fn big_files_are_left_out() {
        let text = Part::Branch { boundary: "in".into(), parts: vec![leaf(500, false), leaf(900, false)] };
        let mail = Part::Branch { boundary: "out".into(), parts: vec![text, leaf(100, true), leaf(9_000_000, true)] };
        let pieces = plan(&mail).unwrap();
        let sections: Vec<&str> = pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Section(section) => Some(section.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(sections, ["HEADER", "1.MIME", "1.1.MIME", "1.1", "1.2.MIME", "1.2", "2.MIME", "2", "3.MIME"]);
        assert_eq!(pieces[pieces.len() - 2], Piece::Note { section: "3".into(), size: 9_000_000 });
        assert_eq!(plan(&leaf(9_000_000, false)), None, "a long text has nothing to leave out");
    }

    #[test]
    fn notes_are_read_back() {
        let bytes = BASE64.decode(note("2.1", 78_000)).unwrap();
        assert_eq!(read_note(&bytes), Some(("2.1".into(), 78_000)));
        assert_eq!(decoded_size(78_000), 57_000);
        assert_eq!(read_note(b"parcel left out 1]<0.1> 7"), None, "a mail must not write commands");
        assert_eq!(read_note(b"%PDF-1.7"), None);
    }

    #[test]
    fn damaged_files_are_read_as_far_as_possible() {
        assert_eq!(decode(b"aGVs\r\nbG8=\r\n").unwrap(), b"hello");
        assert_eq!(decode(b"aGVsbG8").unwrap(), b"hello");
        assert_eq!(decode(b"aGVsbG8gd").unwrap(), b"hello ");
        assert_eq!(decode(b"").unwrap(), b"");
    }
}
