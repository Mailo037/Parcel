//! Finds the code in a mail that somebody has to type in somewhere else: to sign in, to confirm an address or a
//! payment, to pick up a parcel.
//!
//! A number says nothing about itself, so its neighbourhood decides:
//!
//! 1. `units` cuts the mail into sentences and joins what only a line break separates.
//! 2. `shape` finds what could be a code. Amounts, dates, phone numbers and the like are out at once.
//! 3. `terms` knows the words around codes, and `reading` makes names of them. "Verification" makes a "code" one
//!    that counts, "discount" one that does not, and an "order number" is no code at all.
//! 4. Every number belongs to the name that stands closest: in its sentence, or above, below or in the subject
//!    when the number has a line of its own.
//! 5. `worth` weighs that name. A plain "code" needs more, such as "10 minutes", and nothing about vouchers or
//!    orders nearby.
//!
//! When two codes are equally likely, or when there is doubt, there is none: a wrong one is worse than none.

mod lexicon;
mod pieces;
mod reading;
mod shape;
mod terms;
mod units;
mod worth;

use super::html::is_forwarded;
use reading::{Named, Sense, Words};
use terms::Word;
use units::{Unit, units};
use worth::Context;

/// A code stands near the beginning.
const MAX_TEXT: usize = 64 * 1024;
/// A mail with more numbers than this is a table.
const MAX_CANDIDATES: usize = 100;
/// And so is a line.
const MAX_IN_LINE: usize = 20;
/// How far a name and its code can be apart in one sentence, in bytes.
const REACH: usize = 110;

/// How good a place is for a code. Two codes whose places differ by less than [`CLEAR`] are equally likely.
const BESIDE: u32 = 6;
const NEAR: u32 = 5;
const LOOSE: u32 = 4;
const FAR: u32 = 3;
const SUBJECT: u32 = 2;
/// "Your code for the login 7731904": more likely the number of the login.
const FAR_FETCHED: u32 = 1;
const CLEAR: u32 = 4;

/// The code, ready to be copied: `482 913` as `482913`, `ABC-DEF` as it is.
pub fn find(subject: &str, text: &str) -> Option<String> {
    let text = if text.len() > MAX_TEXT { without_end(&text[..text.floor_char_boundary(MAX_TEXT)]) } else { text };
    let mail = Mail { subject: units(subject, true), body: units(text, is_forwarded(subject)) };
    let mut found: Vec<(&str, u32)> = vec![];
    let mut tries = 0;
    // What the subject of an answer says is old.
    let subject = if is_answer(subject) { &[] } else { &mail.subject[..] };
    for units in [subject, &mail.body] {
        for (at, unit) in units.iter().enumerate().filter(|(_, unit)| shape::may_be_in(&unit.text)) {
            let reading = unit.read();
            if reading.candidates().count() > MAX_IN_LINE {
                continue;
            }
            for (piece, candidate) in reading.candidates() {
                tries += 1;
                if tries > MAX_CANDIDATES {
                    return best(&found);
                }
                if let Some(score) = mail.judge(units, at, piece) {
                    found.push((&candidate.text, score));
                }
            }
        }
    }
    best(&found)
}

/// The text without its last word, which is only half there when a mail was cut off.
pub fn without_end(text: &str) -> &str {
    let word = |text: &str| text.rfind(char::is_whitespace).unwrap_or(0);
    let mut end = word(text);
    // "482 9" and "4 8 2 9" are half of a code as well.
    while end > 0 && shape::is_part(text[..end].trim_end()[word(text[..end].trim_end())..].trim()) {
        end = word(text[..end].trim_end());
    }
    &text[..end]
}

fn best(found: &[(&str, u32)]) -> Option<String> {
    let mut codes: Vec<(&str, u32)> = vec![];
    for (code, score) in found {
        match codes.iter_mut().find(|(there, _)| there == code) {
            // Said twice, for example in the subject and in the text.
            Some((_, best)) => *best = (*best).max(*score + CLEAR),
            None => codes.push((code, *score)),
        }
    }
    codes.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
    match codes[..] {
        [(_, first), (_, second), ..] if first < second + CLEAR => None,
        [(code, _), ..] => Some(code.to_owned()),
        [] => None,
    }
}

/// Subjects of answers in the languages that are common in mail programs.
fn is_answer(subject: &str) -> bool {
    const MARKS: &[&str] = &[
        "re",
        "aw",
        "antw",
        "sv",
        "odp",
        "ref",
        "res",
        "r",
        "ynt",
        "yan",
        "atb",
        "vá",
        "απ",
        "ответ",
        "رد",
        "השב",
        "回复",
        "回覆",
        "答复",
    ];
    subject.split_once([':', '：']).is_some_and(|(mark, _)| MARKS.contains(&mark.trim().to_lowercase().as_str()))
}

struct Mail<'t> {
    subject: Vec<Unit<'t>>,
    body: Vec<Unit<'t>>,
}

impl<'t> Mail<'t> {
    /// How likely this candidate is the code. None when it is something else or nothing speaks for it.
    fn judge(&self, units: &[Unit<'t>], at: usize, piece: usize) -> Option<u32> {
        let own = units[at].read();
        if own.is_measure(piece) || own.is_listed(piece) || own.is_passed(piece) {
            return None;
        }
        let candidate = own.candidate(piece)?;
        let (near, wide) = self.around(units, at);
        let context = Context {
            own: own.words,
            near,
            wide,
            subject: self.said_in_subject(),
            is_announced: self.subject.iter().any(|unit| unit.read().has_name()),
            is_only: self.is_only(units, at),
            is_terse: self.is_only(units, at)
                && match units.len() {
                    1 => own.words.has(&[Word::Link, Word::Is, Word::Last]),
                    count => count <= 3 && own.is_introducing(piece),
                },
            is_alone: own.is_alone(piece),
        };
        let names = self.names(units, at, piece, &context)?;
        names.iter().filter_map(|named| context.worth(named, candidate)).max()
    }

    fn said_in_subject(&self) -> Words {
        said(&self.subject[..self.subject.len().min(4)])
    }

    /// The words close to a unit, and those a little further away.
    fn around(&self, units: &[Unit<'t>], at: usize) -> (Words, Words) {
        let subject = self.said_in_subject();
        if self.is_subject(units) {
            let start = |count: usize| said(&self.body[..self.body.len().min(count)]);
            return (subject | start(1), subject | start(6));
        }
        let window = |reach: usize| {
            let after = units[at + 1..units.len().min(at + reach + 1)].iter().map(|unit| unit.read());
            let after = after.map(|unit| if unit.is_button() { unit.words.without_sign() } else { unit.words });
            subject | said(&units[at.saturating_sub(reach)..=at]) | after.fold(Words::default(), |words, unit| words | unit)
        };
        (window(1), window(4))
    }

    fn is_subject(&self, units: &[Unit<'t>]) -> bool {
        std::ptr::eq(units, &*self.subject)
    }

    /// Whether the mail is short and has no other number.
    fn is_only(&self, units: &[Unit<'t>], at: usize) -> bool {
        let figures = |unit: &Unit| unit.read().figures();
        !self.is_subject(units) && units.len() <= 8 && figures(&units[at]) == 1 && units.iter().map(figures).sum::<usize>() == 1
    }

    /// All that names a candidate. None when it clearly is something else.
    fn names(&self, units: &[Unit<'t>], at: usize, piece: usize, context: &Context) -> Option<Vec<Named>> {
        let own = units[at].read();
        let mut names = vec![];
        // "To change your password, use 482913"
        let is_name = |named: &Named| named.sense != Sense::Password || context.near.has(&[Word::Parcel]);
        match own.before(piece).filter(is_name) {
            Some(named) if named.sense.is_good() => {
                names.push(named);
                if named.place == BESIDE {
                    return Some(names);
                }
            }
            // "Order number: 482913"
            Some(_) => return None,
            None => {}
        }
        if own.is_owned(piece) {
            return Some(names);
        }
        match own.after(piece).filter(is_name) {
            Some(named) if named.sense.is_good() => names.push(named),
            Some(_) => return None,
            None => {}
        }
        if !names.is_empty() {
            return Some(names);
        }
        let is_alone = own.is_alone(piece);
        // The sentence goes over the end of a line.
        if !is_alone && !own.is_address(piece) && own.is_first(piece) && units[at].goes_on {
            names.extend(units[at - 1].read().at_end());
        }
        if is_alone || names.is_empty() && own.is_asked_for(piece) {
            names.extend(above(units, at, piece)?);
            names.extend(below(units, at));
            if !self.is_subject(units) {
                let best = self.subject.iter().filter_map(|unit| unit.read().best_name()).max_by_key(|named| named.sense);
                names.extend(best.map(|named| Named { place: SUBJECT, is_introduced: false, ..named }));
            }
        }
        // "Type 482913 to sign in", or "482913" above "Enter it in the app to sign in".
        let is_asked_for = || {
            own.is_typed_to_sign_in(piece)
                || is_alone && is_asked_for_beside(units, at, context)
                || own.is_asked_for(piece) && own.words.has(&[Word::Enter]) && is_about_signing_in(context)
        };
        if names.is_empty() && is_asked_for() {
            names.push(Named { sense: Sense::Weak, place: SUBJECT, is_introduced: false, words: own.words });
        }
        names.retain(|named| named.sense.is_good());
        Some(names)
    }
}

fn said(units: &[Unit]) -> Words {
    units.iter().fold(Words::default(), |words, unit| words | unit.read().words)
}

/// Whether the sentence above or below asks to type the number in, and the mail is about signing in.
fn is_asked_for_beside(units: &[Unit], at: usize, context: &Context) -> bool {
    let mut beside = units[at.saturating_sub(1)..units.len().min(at + 2)].iter();
    is_about_signing_in(context) && beside.any(|unit| unit.read().asks_for_it())
}

fn is_about_signing_in(context: &Context) -> bool {
    use Word::*;
    context.near.has(&[Sign, Confirm, Access, Proof])
        && !context.wide.has(&[Sale, Trade, Money, Pay, Other, Phone, Hotline, Meeting, Error, Paper])
}

/// The name above a candidate that has a line of its own. None when that line names something else.
fn above(units: &[Unit], at: usize, piece: usize) -> Option<Option<Named>> {
    let own = units[at].read();
    let mut steps = 0;
    for unit in units[..at].iter().rev().take(MAX_CANDIDATES) {
        let reading = unit.read();
        // One of a list of codes. They share the name above the first one.
        if let Some((other, _)) = reading.candidates().next()
            && reading.is_alone(other)
            && own.candidate(piece).zip(reading.candidate(other)).is_some_and(|(one, other)| one.is_like(other))
        {
            continue;
        }
        if reading.is_strange() {
            return None;
        }
        if steps == 0 {
            if let Some(named) = reading.at_end().filter(|named| !named.sense.is_good()) {
                return if named.sense == Sense::Phone { Some(None) } else { None };
            }
            if reading.asks_for_digits() {
                return Some(Some(Named { sense: Sense::Weak, place: BESIDE, is_introduced: true, words: reading.words }));
            }
        }
        if let Some(named) = reading.best_name() {
            return Some(Some(Named { place: [BESIDE, LOOSE, LOOSE, FAR][steps], ..named }));
        }
        let speaks_of_something_else =
            || reading.ends_open() && reading.words.has(&[Word::Sale, Word::Trade, Word::Other, Word::Phone, Word::Hotline]);
        if steps == 0 && (reading.labels_something_else() || speaks_of_something_else()) {
            return None;
        }
        // Whatever stands above another candidate belongs to that one.
        if reading.candidates().any(|(piece, _)| !reading.is_owned(piece)) {
            break;
        }
        steps += 1;
        if steps == 4 {
            break;
        }
    }
    Some(None)
}

/// The same below: "482913 / Your verification code".
fn below(units: &[Unit], at: usize) -> Option<Named> {
    for (unit, place) in units[at + 1..].iter().zip([NEAR, FAR]) {
        let reading = unit.read();
        match reading.first_name() {
            Some(named) if named.sense.is_good() => return Some(Named { place, is_introduced: false, ..named }),
            _ if reading.candidates().next().is_some() => break,
            _ => {}
        }
    }
    None
}
