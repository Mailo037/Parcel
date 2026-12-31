//! Cuts a text into sentences, and leaves out quoted mail and everything below a signature.

use std::borrow::Cow;
use std::cell::OnceCell;

use super::lexicon::{LEXICON, normal};
use super::reading::Reading;
use super::shape;
use super::terms::Word;
use crate::features::mail::content::text::is_padding;

/// A sentence that goes over more lines than this fits into is no sentence.
const MAX_JOINED: usize = 400;

/// A sentence, or a line without one.
pub struct Unit<'t> {
    pub text: Cow<'t, str>,
    /// The line above has no end either.
    pub goes_on: bool,
    reading: OnceCell<Reading>,
}

impl<'t> Unit<'t> {
    fn new(text: impl Into<Cow<'t, str>>, goes_on: bool) -> Self {
        Self { text: text.into(), goes_on, reading: OnceCell::new() }
    }

    pub fn read(&self) -> &Reading {
        self.reading.get_or_init(|| Reading::of(&self.text))
    }
}

/// `whole` is for a forwarded mail, in which the quoted part is what counts.
pub fn units(text: &str, mut whole: bool) -> Vec<Unit<'_>> {
    let mut units: Vec<Unit> = vec![];
    // Lines with one digit each, or with half a code.
    let mut parts: Vec<&str> = vec![];
    let mut open = false;
    let lines: Vec<&str> = text.lines().map(|line| line.trim_matches(|c: char| c.is_whitespace() || is_padding(c))).collect();
    for (number, line) in lines.iter().enumerate() {
        let line = match line.strip_prefix('>') {
            Some(quoted) if whole || is_set_off(&lines, number) => quoted.trim_start_matches(['>', ' ']),
            Some(_) => "",
            None => line,
        };
        if line.is_empty() {
            open = false;
            continue;
        }
        whole |= is_forward_mark(line);
        if !whole && (is_end(line) || !units.is_empty() && is_header(&lines[number..])) {
            break;
        }
        if shape::is_part(line) {
            parts.push(line);
            continue;
        }
        join(&mut parts, &mut units);
        let mut rest = line;
        while !rest.is_empty() {
            let (sentence, tail) = rest.split_at(end_of_sentence(rest));
            let sentence = sentence.trim();
            match units.last_mut().filter(|last| open && last.text.len() < MAX_JOINED && goes_over(&last.text, line)) {
                Some(last) => last.text = format!("{} {sentence}", last.text).into(),
                None => units.push(Unit::new(sentence, open)),
            }
            rest = tail.trim_start();
            open = false;
        }
        open = !line.ends_with(['.', '!', '?', '。', '！', '？', '؟', '۔', '।', ':', '：']);
    }
    join(&mut parts, &mut units);
    units
}

/// One sign in each line, or half a code. "02 / 14 / 35" is a countdown.
fn join<'t>(parts: &mut Vec<&'t str>, units: &mut Vec<Unit<'t>>) {
    let is_sign = |part: &&str| part.chars().nth(1).is_none();
    let halves: Vec<_> = parts.iter().filter(|part| !matches!(**part, "-" | "–")).collect();
    let is_code = (2..=9).contains(&parts.len()) && parts.iter().all(is_sign)
        || matches!(halves[..], [one, two] if one.chars().count() == 3 && two.chars().count() == 3);
    if is_code {
        units.push(Unit::new(parts.join(" "), false));
    } else {
        units.extend(parts.iter().map(|part| Unit::new(*part, false)));
    }
    parts.clear();
}

/// Whether the sender only broke a sentence because the line was full. Lines of a table begin with a capital letter.
fn goes_over(before: &str, line: &str) -> bool {
    let Some((first, _)) = line.split_once(' ') else { return false };
    let is_small = first.starts_with(char::is_lowercase) && !first.contains(|c: char| c.is_ascii_digit());
    let ends_open = || {
        let last = before.rsplit(|c: char| !c.is_alphanumeric()).next().unwrap_or_default();
        let (word, _) = LEXICON.word(&normal(last));
        matches!(word, Some(Word::Link | Word::Is | Word::To | Word::For | Word::Of))
    };
    is_small || ends_open()
}

/// Some templates put the code into a quote. A quoted mail has more than one line, or an introduction.
fn is_set_off(lines: &[&str], number: usize) -> bool {
    let is_quoted = |line: Option<&&str>| line.is_some_and(|line| line.starts_with('>'));
    let before = lines[..number].iter().rev().find(|line| !line.is_empty()).copied().unwrap_or_default();
    let code = lines[number].trim_start_matches(['>', ' ']);
    let is_alone = !is_quoted(number.checked_sub(1).and_then(|number| lines.get(number))) && !is_quoted(lines.get(number + 1));
    is_alone
        && code.len() <= 12
        && code.contains(|c: char| c.is_ascii_digit())
        && !before.starts_with('>')
        && !before.contains(|c: char| c == '@' || c.is_ascii_digit())
}

/// The mark of a signature, or "-----Original Message-----".
fn is_end(line: &str) -> bool {
    line == "--" || line.starts_with("-----") && line.ends_with("-----") && line.contains(char::is_alphabetic)
}

/// "---------- Forwarded message ---------"
fn is_forward_mark(line: &str) -> bool {
    const MARKS: &[&str] = &[
        "forwarded",
        "weitergeleitet",
        "transfere",
        "reenviad",
        "encaminhad",
        "inoltrat",
        "doorgestuurd",
        "vidarebefordra",
        "videresend",
        "valitetty",
        "przekazan",
        "preposlan",
        "proslijeden",
        "tovabbitott",
        "redirectionat",
        "reenviat",
        "пересла",
        "препрат",
        "προωθημεν",
        "iletilen",
        "yonlendirilen",
        "diteruskan",
        "chuyen tiep",
    ];
    line.starts_with("-----") && line.ends_with("---") && {
        let line = normal(line);
        MARKS.iter().any(|mark| line.contains(mark))
    }
}

/// Outlook puts "From: … Sent: … To: … Subject: …" above the mail it quotes.
fn is_header(lines: &[&str]) -> bool {
    const FROM: &[&str] = &[
        "from",
        "von",
        "de",
        "da",
        "van",
        "från",
        "fra",
        "lähettäjä",
        "od",
        "feladó",
        "de la",
        "от",
        "від",
        "от кого",
        "από",
        "kimden",
        "gönderen",
        "dari",
        "từ",
        "من",
        "از",
        "מאת",
        "प्रेषक",
        "จาก",
        "差出人",
        "보낸 사람",
        "发件人",
        "寄件者",
        "寄件人",
    ];
    /// The list of a transfer has a "From" and a "To" as well, but no subject.
    const SUBJECT: &[&str] = &[
        "subject",
        "betreff",
        "objet",
        "asunto",
        "assunto",
        "oggetto",
        "onderwerp",
        "ämne",
        "emne",
        "aihe",
        "temat",
        "předmět",
        "predmet",
        "tárgy",
        "subiect",
        "assumpte",
        "тема",
        "относно",
        "θέμα",
        "konu",
        "subjek",
        "perihal",
        "chủ đề",
        "الموضوع",
        "موضوع",
        "נושא",
        "विषय",
        "เรื่อง",
        "件名",
        "제목",
        "主题",
        "主旨",
    ];
    let label = |line: &str| line.split_once([':', '：']).map(|(label, _)| label.trim_matches(['*', ' ']).to_lowercase());
    let is_in = |line: &str, labels: &[&str]| label(line).is_some_and(|label| labels.contains(&label.as_str()));
    is_in(lines[0], FROM) && lines[1..].iter().filter(|line| !line.is_empty()).take(5).any(|line| is_in(line, SUBJECT))
}

/// Where the first sentence ends, in bytes.
fn end_of_sentence(line: &str) -> usize {
    /// A full stop after these is not the end.
    const SHORT: &[&str] = &[
        "no", "nr", "num", "núm", "art", "tel", "ref", "ca", "approx", "st", "str", "dr", "mr", "mrs", "ms", "bzw", "inkl",
        "tlf", "puh", "č", "čís", "obj", "zam", "br", "sz", "тел", "ул", "г", "αρ", "τηλ", "n", "cod", "cód",
    ];
    for (at, stop) in line.match_indices(['.', '!', '?', '。', '！', '？', '؟', '۔', '।']) {
        let end = at + stop.len();
        if !stop.is_ascii() {
            return end;
        }
        let after = &line[end..];
        let is_over = after.chars().next().is_none_or(char::is_whitespace);
        // "Your code for Kite Inc. is 482913."
        let is_name = after.trim_start().starts_with(char::is_lowercase);
        let word = line[..at].rsplit(|c: char| !c.is_alphanumeric()).next().unwrap_or_default();
        if is_over && !is_name && !(stop == "." && word.len() <= 8 && SHORT.contains(&word.to_lowercase().as_str())) {
            return end;
        }
    }
    line.len()
}
