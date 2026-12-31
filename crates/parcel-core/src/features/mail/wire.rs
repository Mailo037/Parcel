//! The IMAP commands of the sync, and what the answers mean.

use std::collections::BTreeSet;

use async_imap::imap_proto::rfc4315::UidSetMember;
use async_imap::imap_proto::{
    AttributeValue, BodyContentSinglePart, BodyStructure, Capability, ContentEncoding, MailboxDatum, MessageSection,
    NameAttribute, Response, ResponseCode, SectionPath,
};
use parcel_model::{ApiError, ApiResult, FolderRole};

use super::folders::Listed;
use crate::net::imap::{self, Refusal, Session, ask, exec, quoted};

/// What a server can do beyond the basics.
#[derive(Debug, Clone, Copy, Default)]
pub struct Can {
    pub idle: bool,
    pub moves: bool,
    /// Knows UID EXPUNGE and tells the new number of a copied mail.
    pub uidplus: bool,
    pub condstore: bool,
    pub gmail: bool,
    id: bool,
    create_special: bool,
}

/// Asks what the server can do and says who is asking. Some providers in China refuse to open a folder otherwise.
pub async fn greet(session: &mut Session, needs_id: bool) -> ApiResult<Can> {
    let mut can = Can::default();
    exec(session, "CAPABILITY", |answer| {
        let Response::Capabilities(list) = answer else { return };
        for ability in list {
            let Capability::Atom(name) = ability else { continue };
            match name.to_ascii_uppercase().as_str() {
                "IDLE" => can.idle = true,
                "MOVE" => can.moves = true,
                "UIDPLUS" => can.uidplus = true,
                "CONDSTORE" | "QRESYNC" => can.condstore = true,
                "X-GM-EXT-1" => can.gmail = true,
                "ID" => can.id = true,
                "CREATE-SPECIAL-USE" => can.create_special = true,
                _ => {}
            }
        }
    })
    .await?;
    if can.id || needs_id {
        let version = env!("CARGO_PKG_VERSION");
        // Nothing depends on the answer, so a refusal is fine.
        let _ = ask(session, &format!(r#"ID ("name" "Parcel" "version" "{version}" "vendor" "Parcel")"#), |_| {}).await?;
    }
    Ok(can)
}

pub async fn list(session: &mut Session) -> ApiResult<Vec<Listed>> {
    let mut listed = vec![];
    exec(session, r#"LIST "" "*""#, |answer| {
        let Response::MailboxData(MailboxDatum::List(folder)) = answer else { return };
        let has = |attribute: NameAttribute<'_>| folder.name_attributes.contains(&attribute);
        let gone = |attribute: &NameAttribute<'_>| {
            matches!(attribute, NameAttribute::Extension(name) if name.eq_ignore_ascii_case("\\NonExistent"))
        };
        listed.push(Listed {
            name: unescape(&folder.name),
            delimiter: folder.delimiter.as_deref().map(unescape),
            role: [
                (NameAttribute::Drafts, FolderRole::Drafts),
                (NameAttribute::Sent, FolderRole::Sent),
                (NameAttribute::Archive, FolderRole::Archive),
                (NameAttribute::Junk, FolderRole::Spam),
                (NameAttribute::Trash, FolderRole::Bin),
            ]
            .into_iter()
            .find_map(|(attribute, role)| has(attribute).then_some(role)),
            all: has(NameAttribute::All),
            selectable: !has(NameAttribute::NoSelect) && !folder.name_attributes.iter().any(gone),
        });
    })
    .await?;
    if !listed.iter().any(|folder| folder.name.eq_ignore_ascii_case("INBOX")) {
        // Every mailbox has one. An answer without it is not worth trusting.
        return Err(ApiError::internal("the server lists no inbox"));
    }
    Ok(listed)
}

/// imap-proto keeps the backslashes of quoted text.
fn unescape(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        plain.push(if letter == '\\' { letters.next().unwrap_or(letter) } else { letter });
    }
    plain
}

pub async fn create(session: &mut Session, name: &str, role: FolderRole, can: Can) -> ApiResult<Result<(), Refusal>> {
    let job = match role {
        FolderRole::Drafts => "\\Drafts",
        FolderRole::Sent => "\\Sent",
        FolderRole::Archive => "\\Archive",
        FolderRole::Spam => "\\Junk",
        FolderRole::Bin => "\\Trash",
        FolderRole::Inbox => return Err(ApiError::internal("an inbox cannot be created")),
    };
    let name = quoted(name);
    let mut made = Err(());
    if can.create_special {
        made = ask(session, &format!("CREATE {name} (USE ({job}))"), |_| {}).await?.map_err(|_| ());
    }
    if made.is_err()
        && let Err(refusal) = ask(session, &format!("CREATE {name}"), |_| {}).await?
    {
        return Ok(Err(refusal));
    }
    // Other mail programs only show folders that somebody subscribed to. Parcel does not need it.
    let _ = ask(session, &format!("SUBSCRIBE {name}"), |_| {}).await?;
    Ok(Ok(()))
}

/// What a server says when a folder is opened.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Opened {
    pub exists: u32,
    /// When this number changes, all numbers of the mails in the folder are worthless.
    pub validity: u32,
    pub next_uid: Option<u32>,
    /// Grows with every change. Missing when the folder does not keep track.
    pub modseq: Option<u64>,
}

pub async fn open(session: &mut Session, name: &str, can: Can) -> ApiResult<Result<Opened, Refusal>> {
    let extra = if can.condstore { " (CONDSTORE)" } else { "" };
    let (mut exists, mut validity, mut next_uid, mut modseq) = (None, None, None, None);
    let verdict = ask(session, &format!("SELECT {}{extra}", quoted(name)), |answer| match answer {
        Response::MailboxData(MailboxDatum::Exists(count)) => exists = Some(*count),
        Response::Data { outcome, .. } => match outcome.code {
            Some(ResponseCode::UidValidity(value)) => validity = Some(value),
            Some(ResponseCode::UidNext(value)) => next_uid = Some(value),
            Some(ResponseCode::HighestModSeq(value)) => modseq = Some(value),
            _ => {}
        },
        _ => {}
    })
    .await?;
    if let Err(refusal) = verdict {
        return Ok(Err(refusal));
    }
    let exists = exists.ok_or_else(|| ApiError::internal("the server does not say how many mails there are"))?;
    Ok(Ok(Opened { exists, validity: validity.unwrap_or(1), next_uid, modseq: modseq.filter(|_| can.condstore) }))
}

/// What the server knows about a mail beside its content.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags {
    pub unread: bool,
    pub starred: bool,
    pub answered: bool,
}

impl Flags {
    pub fn bits(self) -> i64 {
        i64::from(self.unread) | i64::from(self.starred) << 1 | i64::from(self.answered) << 2
    }

    pub fn from_bits(bits: i64) -> Self {
        Self { unread: bits & 1 != 0, starred: bits & 2 != 0, answered: bits & 4 != 0 }
    }

    /// The flags after a sync: what the server changed since `before` counts, everything else stays as
    /// the person wants it.
    pub fn merge(local: i64, before: i64, now: i64) -> i64 {
        let changed = before ^ now;
        local & !changed | now & changed
    }

    /// The arguments for STORE that turn `from` into this: what to set and what to clear.
    pub fn steps(self, from: Flags) -> Vec<String> {
        let mut set = vec![];
        let mut clear = vec![];
        for (want, have, name) in [
            (!self.unread, !from.unread, "\\Seen"),
            (self.starred, from.starred, "\\Flagged"),
            (self.answered, from.answered, "\\Answered"),
        ] {
            match (want, have) {
                (true, false) => set.push(name),
                (false, true) => clear.push(name),
                _ => {}
            }
        }
        [("+", set), ("-", clear)]
            .into_iter()
            .filter(|(_, names)| !names.is_empty())
            .map(|(sign, names)| format!("{sign}FLAGS.SILENT ({})", names.join(" ")))
            .collect()
    }

    /// For APPEND.
    pub fn names(self) -> String {
        let mut names = vec![];
        for (on, name) in [(!self.unread, "\\Seen"), (self.starred, "\\Flagged"), (self.answered, "\\Answered")] {
            if on {
                names.push(name);
            }
        }
        names.join(" ")
    }
}

/// A mail as the server hands it out.
#[derive(Debug, Clone, Default)]
pub struct Head {
    pub uid: u32,
    pub flags: Option<Flags>,
    /// Another program marked it for deletion. Parcel does not show it.
    pub deleted: bool,
    /// Milliseconds since 1970.
    pub arrived: Option<i64>,
    pub size: u32,
    pub gmail: Option<u64>,
    pub header: Vec<u8>,
    pub start: Vec<u8>,
}

/// Which mails a FETCH is about.
#[derive(Debug, Clone)]
pub enum Which {
    /// From this position to the end.
    Last(u32),
    Uids(Vec<u32>),
}

/// How much of the text is loaded to find its first words.
pub const START: u32 = 8192;
/// The same for long new mail. Its code should be there at once, and that often comes after a lot of styles.
pub const LONG_START: u32 = 65536;
const FIELDS: &str = "BODY.PEEK[HEADER.FIELDS (DATE FROM TO CC REPLY-TO SUBJECT MESSAGE-ID IN-REPLY-TO REFERENCES \
                      MIME-VERSION CONTENT-TYPE CONTENT-TRANSFER-ENCODING)]";

/// Loads what a list needs. `start` is how much of the text comes along.
pub async fn heads(session: &mut Session, which: &Which, start: Option<u32>, can: Can) -> ApiResult<Result<Vec<Head>, Refusal>> {
    let which = match which {
        Which::Last(from) => format!("FETCH {from}:*"),
        Which::Uids(uids) => format!("UID FETCH {}", set(uids)),
    };
    let start = start.map_or_else(String::new, |start| format!(" BODY.PEEK[TEXT]<0.{start}>"));
    let id = if can.gmail { " X-GM-MSGID" } else { "" };
    let command = format!("{which} (UID FLAGS INTERNALDATE RFC822.SIZE{id} {FIELDS}{start})");
    let mut heads = vec![];
    let verdict = ask(session, &command, |answer| {
        let head = read(answer);
        // An answer without a header is about something else: another program changed a flag meanwhile.
        if head.uid != 0 && !head.header.is_empty() {
            heads.push(head);
        }
    });
    Ok(verdict.await?.map(|_| heads))
}

/// The numbers of all mails from `from` on, with the ids of Gmail where there are any.
pub async fn uids(session: &mut Session, from: u32, can: Can) -> ApiResult<Vec<(u32, Option<u64>)>> {
    let id = if can.gmail { " X-GM-MSGID" } else { "" };
    let mut found = vec![];
    exec(session, &format!("UID FETCH {from}:* (UID{id})"), |answer| {
        let head = read(answer);
        // `900:*` also names the last mail when it has a smaller number.
        if head.uid >= from.max(1) {
            found.push((head.uid, head.gmail));
        }
    })
    .await?;
    Ok(found)
}

/// The ids of Gmail for a few mails.
pub async fn ids(session: &mut Session, uids: &[u32], can: Can) -> ApiResult<Vec<(u32, Option<u64>)>> {
    if !can.gmail {
        return Ok(uids.iter().map(|uid| (*uid, None)).collect());
    }
    let found = fetch(session, &format!("UID FETCH {} (UID X-GM-MSGID)", set(uids))).await?;
    Ok(found.into_iter().map(|head| (head.uid, head.gmail)).collect())
}

/// The flags of mails, all from `from` to `to` or only those that changed since `modseq`.
pub async fn flags(session: &mut Session, from: u32, to: Option<u32>, since: Option<u64>) -> ApiResult<Vec<Head>> {
    let to = to.map_or("*".into(), |to| to.to_string());
    let since = since.map(|modseq| format!(" (CHANGEDSINCE {modseq})")).unwrap_or_default();
    let found = fetch(session, &format!("UID FETCH {from}:{to} (UID FLAGS){since}")).await?;
    Ok(found.into_iter().filter(|head| head.flags.is_some()).collect())
}

/// The flags of these mails.
pub async fn flags_of(session: &mut Session, uids: &[u32]) -> ApiResult<Vec<Head>> {
    fetch(session, &format!("UID FETCH {} (UID FLAGS)", set(uids))).await
}

/// A piece of a mail. `section` is empty for all of it. None when there is no such mail or section.
pub async fn section(
    session: &mut Session,
    uid: u32,
    section: &str,
    from: u32,
    length: u32,
) -> ApiResult<Result<Option<Vec<u8>>, Refusal>> {
    let command = format!("UID FETCH {uid} (UID BODY.PEEK[{section}]<{from}.{length}>)");
    let mut piece = None;
    let verdict = ask(session, &command, |answer| {
        let Response::Fetch(_, attributes) = answer else { return };
        for attribute in attributes {
            if let AttributeValue::BodySection { data, .. } = attribute {
                piece = Some(data.as_deref().unwrap_or_default().to_vec());
            }
        }
    });
    Ok(verdict.await?.map(|_| piece))
}

async fn fetch(session: &mut Session, command: &str) -> ApiResult<Vec<Head>> {
    let mut heads = vec![];
    exec(session, command, |answer| {
        let head = read(answer);
        if head.uid != 0 {
            heads.push(head);
        }
    })
    .await?;
    Ok(heads)
}

fn read(answer: &Response<'_>) -> Head {
    let mut head = Head::default();
    let Response::Fetch(_, attributes) = answer else { return head };
    for attribute in attributes {
        match attribute {
            AttributeValue::Uid(uid) => head.uid = *uid,
            AttributeValue::Rfc822Size(size) => head.size = *size,
            AttributeValue::GmailMsgId(id) => head.gmail = Some(*id),
            AttributeValue::InternalDate(date) => head.arrived = read_date(date),
            AttributeValue::Flags(flags) => {
                let has = |name: &str| flags.iter().any(|flag| flag.eq_ignore_ascii_case(name));
                head.flags = Some(Flags { unread: !has("\\Seen"), starred: has("\\Flagged"), answered: has("\\Answered") });
                head.deleted = has("\\Deleted");
            }
            AttributeValue::BodySection { section: Some(SectionPath::Full(part)), data: Some(data), .. } => match part {
                MessageSection::Header => head.header = data.to_vec(),
                MessageSection::Text => head.start = data.to_vec(),
                MessageSection::Mime => {}
            },
            _ => {}
        }
    }
    head
}

/// Which of the mails in this range exist.
pub async fn existing(session: &mut Session, from: u32, to: u32) -> ApiResult<BTreeSet<u32>> {
    search(session, &format!("UID {from}:{to}")).await
}

/// Which of these mails exist.
pub async fn still_there(session: &mut Session, uids: &[u32]) -> ApiResult<BTreeSet<u32>> {
    search(session, &format!("UID {}", set(uids))).await
}

/// Mails with this Message-ID in the open folder, without those that are marked as deleted.
pub async fn with_message_id(session: &mut Session, id: &str) -> ApiResult<BTreeSet<u32>> {
    if !id.is_ascii() {
        return Ok(BTreeSet::new());
    }
    // Servers look for a part of the line. Without the brackets 11@y.example would do for 1@y.example.
    search(session, &format!("UNDELETED HEADER Message-ID {}", quoted(&format!("<{id}>")))).await
}

async fn search(session: &mut Session, what: &str) -> ApiResult<BTreeSet<u32>> {
    let mut found = None;
    exec(session, &format!("UID SEARCH {what}"), |answer| {
        if let Response::MailboxData(MailboxDatum::Search(uids)) = answer {
            found.get_or_insert_with(BTreeSet::new).extend(uids);
        }
    })
    .await?;
    // Mail that is not in the answer counts as deleted, so silence must not pass for "nothing there".
    found.ok_or_else(|| ApiError::internal("the server did not answer a search"))
}

pub async fn store(session: &mut Session, uids: &[u32], change: &str) -> ApiResult<Result<(), Refusal>> {
    Ok(ask(session, &format!("UID STORE {} {change}", set(uids)), |_| {}).await?.map(|_| ()))
}

pub async fn expunge(session: &mut Session, uids: &[u32]) -> ApiResult<Result<(), Refusal>> {
    Ok(ask(session, &format!("UID EXPUNGE {}", set(uids)), |_| {}).await?.map(|_| ()))
}

/// Where the mails of a MOVE or COPY went: the UIDVALIDITY of the other folder, and old and new number of each.
pub type Moved = Option<(u32, Vec<(u32, u32)>)>;

pub async fn transfer(session: &mut Session, verb: &str, uids: &[u32], to: &str) -> ApiResult<Result<Moved, Refusal>> {
    let mut moved = None;
    // MOVE tells it before the end, COPY at the end.
    let verdict = ask(session, &format!("UID {verb} {} {}", set(uids), quoted(to)), |answer| {
        if let Response::Data { outcome, .. } = answer {
            moved = moved.take().or(outcome.code.as_ref().and_then(|code| pairs(code, uids.len())));
        }
    })
    .await?;
    Ok(verdict.map(|code| moved.or(code.as_ref().and_then(|code| pairs(code, uids.len())))))
}

fn pairs(code: &ResponseCode<'_>, limit: usize) -> Moved {
    let ResponseCode::CopyUid(validity, from, to) = code else { return None };
    let (from, to) = (numbers(from, limit)?, numbers(to, limit)?);
    (from.len() == to.len()).then(|| (*validity, from.into_iter().zip(to).collect()))
}

/// Uploads a message. Answers with UIDVALIDITY and number of the new mail when the server tells them.
pub async fn append(
    session: &mut Session,
    folder: &str,
    flags: &str,
    date: i64,
    raw: &[u8],
) -> ApiResult<Result<Option<(u32, u32)>, Refusal>> {
    let verdict = imap::append(session, folder, flags, &write_date(date), raw).await?;
    Ok(verdict.map(|code| match code {
        Some(ResponseCode::AppendUid(validity, uids)) => numbers(&uids, 1).map(|uids| (validity, uids[0])),
        _ => None,
    }))
}

/// Every single number of a set, or nothing when there are more than expected.
fn numbers(set: &[UidSetMember], limit: usize) -> Option<Vec<u32>> {
    let mut all = vec![];
    for member in set {
        let range = match member {
            UidSetMember::Uid(uid) => *uid..=*uid,
            UidSetMember::UidRange(range) => range.clone(),
        };
        if (range.end() - range.start()) as usize >= limit.saturating_sub(all.len()) {
            return None;
        }
        all.extend(range);
    }
    (!all.is_empty()).then_some(all)
}

/// Writes numbers as a set for a command, for example `3:5,9`.
pub fn set(uids: &[u32]) -> String {
    let mut sorted = uids.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut ranges: Vec<(u32, u32)> = vec![];
    for uid in sorted {
        match ranges.last_mut() {
            Some((_, end)) if *end + 1 == uid => *end = uid,
            _ => ranges.push((uid, uid)),
        }
    }
    let ranges = ranges.iter().map(|(from, to)| if from == to { from.to_string() } else { format!("{from}:{to}") });
    ranges.collect::<Vec<_>>().join(",")
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAY: i64 = 86_400;

/// Reads a date like ` 7-Jul-1996 02:44:25 -0700` as milliseconds since 1970.
fn read_date(text: &str) -> Option<i64> {
    let mut parts = text.split_whitespace();
    let (date, time, zone) = (parts.next()?, parts.next()?, parts.next().unwrap_or("+0000"));
    let mut date = date.split('-');
    let day: i64 = date.next()?.parse().ok()?;
    let name = date.next()?;
    let month = MONTHS.iter().position(|month| month.eq_ignore_ascii_case(name))? as i64 + 1;
    let year: i64 = date.next()?.parse().ok()?;
    let mut clock = time.split(':').map(str::parse::<i64>);
    let (hours, minutes, seconds) = (clock.next()?.ok()?, clock.next()?.ok()?, clock.next()?.ok()?);
    let offset: i64 = zone.parse().ok()?;
    let offset = offset / 100 * 3600 + offset % 100 * 60;
    if !(1..=31).contains(&day) || !(1900..10_000).contains(&year) {
        return None;
    }
    Some((days(year, month, day) * DAY + hours * 3600 + minutes * 60 + seconds - offset) * 1000)
}

fn write_date(date: i64) -> String {
    let seconds = date.div_euclid(1000);
    let (day, second) = (seconds.div_euclid(DAY), seconds.rem_euclid(DAY));
    // The way back from `days`: count from March 1st of year 0, in blocks of 400 years.
    let shifted = day + 719_468;
    let era = shifted.div_euclid(146_097);
    let rest = shifted.rem_euclid(146_097);
    let year = (rest - rest / 1460 + rest / 36_524 - rest / 146_096) / 365;
    let of_year = rest - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year + era * 400 + i64::from(month <= 2);
    let name = MONTHS[month as usize - 1];
    format!("{day:02}-{name}-{year:04} {:02}:{:02}:{:02} +0000", second / 3600, second / 60 % 60, second % 60)
}

/// Days since 1970 of a date in the Gregorian calendar.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// How a mail is built, with only what is needed to leave large files out of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Branch { boundary: String, parts: Vec<Part> },
    Leaf { size: u32, file: bool },
}

/// Asks for the parts of a mail. The answer often has mistakes that break the connection, so this has to
/// be the only thing the command is about, and there has to be another way.
pub async fn structure(session: &mut Session, uid: u32) -> ApiResult<Option<Part>> {
    let mut found = None;
    exec(session, &format!("UID FETCH {uid} (UID BODYSTRUCTURE)"), |answer| {
        let Response::Fetch(_, attributes) = answer else { return };
        for attribute in attributes {
            if let AttributeValue::BodyStructure(body) = attribute {
                found = part(body);
            }
        }
    })
    .await?;
    Ok(found)
}

fn part(body: &BodyStructure<'_>) -> Option<Part> {
    let leaf = |other: &BodyContentSinglePart<'_>, file: bool| {
        let coded = matches!(other.transfer_encoding, ContentEncoding::Base64);
        Some(Part::Leaf { size: other.octets, file: file && coded })
    };
    match body {
        BodyStructure::Multipart { common, bodies, .. } => {
            let mut params = common.ty.params.iter().flatten();
            let (_, boundary) = params.find(|(name, _)| name.eq_ignore_ascii_case("boundary"))?;
            let parts = bodies.iter().map(part).collect::<Option<Vec<_>>>()?;
            Some(Part::Branch { boundary: unescape(boundary), parts })
        }
        // A picture with an id is part of the text, not a file beside it.
        BodyStructure::Basic { common, other, .. } => {
            leaf(other, !(common.ty.ty.eq_ignore_ascii_case("image") && other.id.is_some()))
        }
        BodyStructure::Text { other, .. } | BodyStructure::Message { other, .. } => leaf(other, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_go_both_ways() {
        assert_eq!(read_date("17-Jul-1996 02:44:25 -0700"), Some(837_596_665_000));
        assert_eq!(read_date(" 1-Jan-1970 00:00:00 +0000"), Some(0));
        assert_eq!(read_date("29-Feb-2024 23:59:59 +0530"), Some(1_709_231_399_000));
        for text in ["", "NIL", "1-Foo-2020 00:00:00 +0000", "x-Jan-2020 1:2 +0"] {
            assert_eq!(read_date(text), None, "{text}");
        }
        for date in [0, 837_596_665_000, 1_709_231_399_000, 951_782_400_000, 4_107_542_399_000, -86_400_000] {
            assert_eq!(read_date(&write_date(date)), Some(date), "{}", write_date(date));
        }
    }

    #[test]
    fn numbers_become_short_sets() {
        assert_eq!(set(&[9, 3, 5, 4, 4, 12]), "3:5,9,12");
        assert_eq!(set(&[7]), "7");
        assert_eq!(numbers(&[UidSetMember::Uid(4), UidSetMember::UidRange(7..=9)], 4), Some(vec![4, 7, 8, 9]));
        assert_eq!(numbers(&[UidSetMember::UidRange(1..=u32::MAX)], 500), None, "a hostile set must not fill the memory");
    }

    #[test]
    fn flags_from_two_sides_come_together() {
        let bits = |unread, starred| Flags { unread, starred, answered: false }.bits();
        // Read here, starred there. Both count.
        assert_eq!(Flags::merge(bits(false, false), bits(true, false), bits(true, true)), bits(false, true));
        // Nothing changed here, so the server decides.
        assert_eq!(Flags::merge(bits(true, true), bits(true, true), bits(false, false)), bits(false, false));
        let steps = Flags::from_bits(bits(false, false)).steps(Flags::from_bits(bits(true, true)));
        assert_eq!(steps, ["+FLAGS.SILENT (\\Seen)", "-FLAGS.SILENT (\\Flagged)"]);
        assert_eq!(Flags::from_bits(5).steps(Flags::from_bits(5)), [""; 0]);
    }
}
