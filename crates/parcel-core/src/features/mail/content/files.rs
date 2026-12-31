//! Files in a mail: which parts are files, what they are called, what they are.

use mail_parser::{MessagePart, PartKind};
use parcel_model::{FileKind, MailFile};

use super::text::line;

const MAX_NAME: usize = 150;
const UNKNOWN: &str = "application/octet-stream";

/// File endings and their types. The first ending of a type is the one that a nameless file gets.
const TYPES: &[(&str, &str)] = &[
    ("7z", "application/x-7z-compressed"),
    ("aac", "audio/aac"),
    ("asc", "application/pgp-keys"),
    ("avif", "image/avif"),
    ("bmp", "image/bmp"),
    ("csv", "text/csv"),
    ("doc", "application/msword"),
    ("docx", "application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
    ("eml", "message/rfc822"),
    ("eml", "message/global"),
    ("epub", "application/epub+zip"),
    ("gif", "image/gif"),
    ("gz", "application/gzip"),
    ("heic", "image/heic"),
    ("html", "text/html"),
    ("htm", "text/html"),
    ("ics", "text/calendar"),
    ("ics", "application/ics"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("json", "application/json"),
    ("m4a", "audio/mp4"),
    ("md", "text/markdown"),
    ("mov", "video/quicktime"),
    ("mp3", "audio/mpeg"),
    ("mp4", "video/mp4"),
    ("odp", "application/vnd.oasis.opendocument.presentation"),
    ("ods", "application/vnd.oasis.opendocument.spreadsheet"),
    ("odt", "application/vnd.oasis.opendocument.text"),
    ("ogg", "audio/ogg"),
    ("p7m", "application/pkcs7-mime"),
    ("p7m", "application/x-pkcs7-mime"),
    ("pdf", "application/pdf"),
    ("png", "image/png"),
    ("ppt", "application/vnd.ms-powerpoint"),
    ("pptx", "application/vnd.openxmlformats-officedocument.presentationml.presentation"),
    ("rtf", "application/rtf"),
    ("rtf", "text/rtf"),
    ("svg", "image/svg+xml"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("txt", "text/plain"),
    ("vcf", "text/vcard"),
    ("wav", "audio/wav"),
    ("webm", "video/webm"),
    ("webp", "image/webp"),
    ("xls", "application/vnd.ms-excel"),
    ("xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
    ("xml", "application/xml"),
    ("xml", "text/xml"),
    ("zip", "application/zip"),
];

/// Parts that programs read: signatures, and reports about delivery that also stand in the text.
const FOR_PROGRAMS: &[&str] = &[
    "application/pgp-encrypted",
    "application/pgp-signature",
    "application/pkcs7-signature",
    "application/x-pkcs7-signature",
    "message/delivery-status",
    "message/disposition-notification",
    "message/feedback-report",
    "message/global-delivery-status",
    "text/rfc822-headers",
];

/// Whether a part that is not the text of the mail is a file for people.
pub fn is_file(part: &MessagePart) -> bool {
    let mime = declared_type(part);
    if part.is_multipart() || FOR_PROGRAMS.contains(&mime.as_str()) {
        return false;
    }
    // Other versions of the same text, for example for watches or AMP. An invitation is more than that.
    let is_version = part.parent().is_some_and(|parent| parent.is_content_type("multipart", "alternative"));
    let is_attached = part.content_disposition().is_some_and(|disposition| disposition.is_attachment());
    !is_version || is_attached || mime == "text/calendar" || !mime.starts_with("text/")
}

/// Calendars put the same invitation into the mail twice: next to the text and as a file.
pub fn drop_repeated_invitation(files: &mut Vec<MessagePart>) {
    let is_invitation = |part: &MessagePart| kind_of(part).ends_with("/calendar") || kind_of(part).ends_with("/ics");
    let is_beside_text = |part: &MessagePart| {
        is_invitation(part) && part.parent().is_some_and(|parent| parent.is_content_type("multipart", "alternative"))
    };
    if files.iter().any(|part| is_invitation(part) && !is_beside_text(part)) {
        files.retain(|part| !is_beside_text(part));
    }
}

pub fn describe(part: &MessagePart) -> MailFile {
    let mime = kind_of(part);
    let kind = if mime.starts_with("image/") && mime != "image/svg+xml" { FileKind::Image } else { FileKind::Document };
    MailFile { part: part.id(), name: name(part, &mime), size: part.decoded_len() as u64, mime, kind }
}

pub fn is_picture(part: &MessagePart) -> bool {
    kind_of(part).starts_with("image/")
}

/// The declared type, or the one that the name suggests when the declared one says nothing.
fn kind_of(part: &MessagePart) -> String {
    let mime = declared_type(part);
    match mime.as_str() {
        "image/jpg" | "image/pjpeg" => "image/jpeg".into(),
        ""
        | UNKNOWN
        | "application/download"
        | "application/force-download"
        | "application/x-download"
        | "binary/octet-stream" => {
            let name = part.attachment_name().unwrap_or_default().to_ascii_lowercase();
            let ending = ending(&name).unwrap_or_default();
            TYPES.iter().find(|(known, _)| *known == ending).map_or(UNKNOWN, |(_, mime)| mime).into()
        }
        _ => mime,
    }
}

fn declared_type(part: &MessagePart) -> String {
    let Some((main, sub)) = part.content_type().and_then(|kind| Some((kind.ctype(), kind.subtype()?))) else {
        // The parser knows more than the header: parts without a type in a digest are mails.
        return if matches!(part.kind(), PartKind::Message(_)) { "message/rfc822".into() } else { String::new() };
    };
    let mime = format!("{main}/{sub}").to_ascii_lowercase();
    let good = mime.len() <= 100 && mime.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"/.+-_".contains(&byte));
    if good { mime } else { String::new() }
}

/// Never empty, and safe as the name of a file on every system.
fn name(part: &MessagePart, mime: &str) -> String {
    let is_mail = matches!(part.kind(), PartKind::Message(_)) || mime == "message/rfc822";
    let subject = || part.nested().and_then(|mail| mail.subject());
    let name = safe(part.attachment_name().or_else(subject).unwrap_or_default());
    let known = TYPES.iter().find(|(_, known)| *known == mime).map(|(ending, _)| *ending);
    let wanted = if is_mail { Some("eml") } else { known };
    let stem = if name.is_empty() {
        let main = match mime.split('/').next().unwrap_or_default() {
            "text" if mime == "text/calendar" => "invitation",
            "message" => "message",
            main @ ("image" | "audio" | "video") => main,
            _ => "file",
        };
        format!("{main}-{}", part.id())
    } else {
        name
    };
    match (wanted, ending(&stem)) {
        // A subject can end with something that looks like an ending.
        (Some(wanted), Some(there)) if is_mail && !there.eq_ignore_ascii_case(wanted) => format!("{stem}.{wanted}"),
        (Some(wanted), None) => format!("{stem}.{wanted}"),
        _ => stem,
    }
}

fn ending(name: &str) -> Option<&str> {
    let (stem, ending) = name.rsplit_once('.')?;
    let good = !stem.is_empty() && (1..=10).contains(&ending.len()) && ending.bytes().all(|byte| byte.is_ascii_alphanumeric());
    good.then_some(ending)
}

/// Removes folders and everything that Windows, Android or a reader could misunderstand.
fn safe(name: &str) -> String {
    let name = line(name, 1_000);
    let is_path = name.starts_with(['/', '\\', '.']) || name.get(1..3) == Some(":\\");
    let name = if is_path { name.rsplit(['/', '\\']).next().unwrap_or_default() } else { &name };
    let name: String = name
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
        // Direction marks could still show `exe.pdf` for `fdp.exe`.
        .filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{61c}'))
        .collect();
    let name = name.trim_matches([' ', '.']);
    let is_reserved = {
        let stem = name.split('.').next().unwrap_or_default().trim().to_ascii_uppercase();
        let numbered =
            |start: &str| stem.strip_prefix(start).is_some_and(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit());
        ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT")
    };
    let name = if is_reserved { format!("_{name}") } else { name.to_owned() };
    shortened(&name)
}

/// Keeps the ending of a long name. Counts bytes, as file systems do.
fn shortened(name: &str) -> String {
    if name.len() <= MAX_NAME {
        return name.to_owned();
    }
    let ending = ending(name).map(|ending| format!(".{ending}")).unwrap_or_default();
    let stem = &name[..name.floor_char_boundary(MAX_NAME - ending.len())];
    format!("{}{ending}", stem.trim_end_matches([' ', '.']))
}
