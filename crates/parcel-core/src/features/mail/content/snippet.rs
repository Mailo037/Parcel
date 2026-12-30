//! The first words of a mail, without what stands above them in newsletters and answers.

use super::text::line;

const LENGTH: usize = 200;
/// Longer lines are a sentence of the mail, even when they mention the browser.
const MAX_NOTE: usize = 120;

/// Notes like "View this mail in your browser" or "Unsubscribe", in the languages of common newsletters.
const NOTES: &[&str] = &[
    "in browser",
    "in your browser",
    "in a browser",
    "view online",
    "view this email",
    "view this mail",
    "web version",
    "webversion",
    "trouble viewing",
    "not displaying correctly",
    "unsubscribe",
    "im browser",
    "online ansehen",
    "online lesen",
    "onlineversion",
    "online-version",
    "probleme mit der darstellung",
    "nicht korrekt angezeigt",
    "nicht richtig angezeigt",
    "abmelden",
    "abbestellen",
    "dans votre navigateur",
    "dans le navigateur",
    "version en ligne",
    "désabonner",
    "désinscrire",
    "en el navegador",
    "en tu navegador",
    "en su navegador",
    "versión en línea",
    "darse de baja",
    "nel browser",
    "nel tuo browser",
    "versione online",
    "in de browser",
    "in je browser",
    "in uw browser",
    "online versie",
    "uitschrijven",
    "no navegador",
    "no seu navegador",
    "w przeglądarce",
    "в браузере",
    "отписаться",
    "ブラウザで",
    "配信停止",
    "浏览器中",
    "瀏覽器中",
    "退订",
];

pub fn snippet(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let words = first_words(&lines, true);
    if words.is_empty() { first_words(&lines, false) } else { words }
}

/// `strict` leaves out quotes, notes and addresses. When nothing is left, the caller takes what there is.
fn first_words(lines: &[&str], strict: bool) -> String {
    let mut words = String::new();
    // Bytes, so that a mail without spaces is long enough too.
    let enough = LENGTH * 8;
    for (number, raw) in lines.iter().enumerate() {
        if words.len() > enough || strict && !words.is_empty() && is_end(raw) {
            break;
        }
        let introduces_quote = || {
            let next = lines[number + 1..].iter().find(|line| !line.is_empty());
            raw.ends_with([':', '：']) && next.is_some_and(|line| line.starts_with('>'))
        };
        if strict && (raw.starts_with('>') || introduces_quote()) {
            continue;
        }
        let line = if strict { without_addresses(raw) } else { (*raw).to_owned() };
        if !line.contains(char::is_alphanumeric) || strict && words.is_empty() && is_note(&line) {
            continue;
        }
        words.push_str(&line);
        words.push('\n');
    }
    line(&words, LENGTH)
}

/// The mark of a signature, the line above the footer of a mailing list, or "-----Original Message-----".
fn is_end(line: &str) -> bool {
    let is_line = line.len() >= 10 && line.bytes().all(|byte| byte == b'_');
    line == "--" || is_line || line.starts_with("-----") && line.ends_with("-----") && line.contains(char::is_alphabetic)
}

pub fn is_note(line: &str) -> bool {
    line.len() <= MAX_NOTE && {
        let line = line.to_lowercase();
        NOTES.iter().any(|note| line.contains(note))
    }
}

/// Drops web addresses with the brackets around them, and stand-ins for pictures like `[image: Logo]`.
fn without_addresses(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = ["http://", "https://", "[image:", "[cid:"].iter().filter_map(|start| rest.find(start)).min() {
        let (before, found) = rest.split_at(at);
        let is_picture = found.starts_with('[');
        let open = before.trim_end().chars().last().filter(|c| "(<[".contains(*c));
        let before = if open.is_some() { before.trim_end().trim_end_matches(['(', '<', '[']) } else { before };
        out.push_str(before);
        let close = match open {
            _ if is_picture => found.find(']').map(|end| end + 1),
            Some('(') => found.find(')').map(|end| end + 1),
            Some('<') => found.find('>').map(|end| end + 1),
            Some(_) => found.find(']').map(|end| end + 1),
            None => None,
        };
        rest = &found[close.or(found.find(char::is_whitespace)).unwrap_or(found.len())..];
    }
    out.push_str(rest);
    out
}
