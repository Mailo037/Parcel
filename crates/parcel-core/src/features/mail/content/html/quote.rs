//! Finds the earlier mail that a mail program put below an answer, so that the interface can fold it.

use super::tree::{Data, Element, Id, Tree};
use super::{QUOTE_CLASS, REMOTE_SRC, property, starts_with};

/// Containers that mail programs only use for the mail they quote.
const CONTAINERS: &[&str] =
    &["gmail_quote", "gmail_quote_container", "protonmail_quote", "tutanota_quote", "yahoo_quoted", "zmail_extra"];
/// Everything after these belongs to the mail they quote.
const DIVIDERS: &[&str] = &["appendonsend", "divrplyfwdmsg", "ms-outlook-mobile-reference-message", "oriemsg"];
/// An introduction like "Anna wrote on Monday:" is short.
const MAX_INTRODUCTION: usize = 300;
const MAX_TRIES: usize = 20;
/// Gmail also uses its container for a forwarded mail, which is what the reader came for.
const FORWARDED: &str = "----------";

/// Wraps the quoted mail at the end in a `<div>` and gives it back. Does nothing when it is not clear where it starts,
/// when something follows it or when there is nothing before it.
pub fn mark(tree: &mut Tree) -> Option<Id> {
    let body = tree.body();
    let candidates: Vec<Id> = tree.below(body).filter(|id| tree.element(*id).is_some()).collect();
    let ranges: Vec<_> = candidates.into_iter().filter_map(|id| range(tree, body, id)).take(MAX_TRIES).collect();
    for (first, last) in ranges {
        if !has_content(tree, body, last, false) && has_content(tree, body, first, true) {
            let wrapper = tree.add_element("div");
            if let Some(element) = tree.element_mut(wrapper) {
                element.set("class", QUOTE_CLASS);
            }
            tree.insert_before(first, wrapper);
            let mut next = Some(first);
            while let Some(id) = next {
                next = if id == last { None } else { tree.after(id) };
                tree.append(wrapper, id);
            }
            return Some(wrapper);
        }
    }
    None
}

/// First and last of the neighbours that make up the quote that starts at this element.
fn range(tree: &Tree, body: Id, id: Id) -> Option<(Id, Id)> {
    let element = tree.element(id)?;
    if is_divider(tree, id, element) {
        let first = lonely_ancestor(tree, body, id);
        let last = std::iter::successors(Some(first), |id| tree.after(*id)).last()?;
        return Some((first, last));
    }
    let is_container = CONTAINERS.iter().any(|class| element.has_class(class));
    let introduction = introduction(tree, id);
    let is_quote = element.tag() == "blockquote"
        && (element.get("type").is_some_and(|kind| kind.eq_ignore_ascii_case("cite")) || introduction.is_some());
    if (is_container || is_quote) && !start(tree, id).starts_with(FORWARDED) {
        return Some((introduction.unwrap_or(id), id));
    }
    None
}

fn is_divider(tree: &Tree, id: Id, element: &Element) -> bool {
    if element.tag() != "div" {
        return false;
    }
    let name = element.get("id").unwrap_or_default().to_ascii_lowercase();
    if DIVIDERS.iter().any(|divider| name.starts_with(divider)) {
        return true;
    }
    // Word has no mark for it, only its line above "From: … Sent: … To: … Subject: …".
    let line = property(element.get("style").unwrap_or_default(), "border-top").unwrap_or_default().to_ascii_lowercase();
    if line.contains("solid") && (line.contains("#e1e1e1") || line.contains("#b5c4df")) {
        let labels = tree.below(id).filter(|id| tree.tag(*id) == "b" && start(tree, *id).trim_end().ends_with([':', '：']));
        return labels.count() >= 3;
    }
    // "-----Original Message-----"
    let own = tree.children(id).find_map(|child| match tree.data(child) {
        Data::Text(text) if !text.trim().is_empty() => Some(Some(text.trim())),
        Data::Element(_) => Some(None),
        _ => None,
    });
    own.flatten().is_some_and(|line| {
        let words = line.trim_matches('-');
        line.len() < 100
            && line.starts_with("-----")
            && !line.starts_with(FORWARDED)
            && line.ends_with("-----")
            && words.contains(char::is_alphabetic)
    })
}

/// Goes up as long as the element is all there is in its parent.
fn lonely_ancestor(tree: &Tree, body: Id, mut id: Id) -> Id {
    while let Some(parent) = tree.parent(id).filter(|parent| *parent != body) {
        if tree.children(parent).any(|child| child != id && shows_something(tree, child)) {
            break;
        }
        id = parent;
    }
    id
}

/// The element in front of a quote when it says who wrote it.
fn introduction(tree: &Tree, id: Id) -> Option<Id> {
    let mut before = std::iter::successors(tree.before(id), |id| tree.before(*id)).take(5);
    let there = before.find(|there| shows_something(tree, *there))?;
    let text = text(tree, there, MAX_INTRODUCTION + 1);
    let text = text.trim();
    let says_when = text.contains('@') || text.contains(|c: char| c.is_numeric());
    (text.len() <= MAX_INTRODUCTION && text.ends_with([':', '：']) && says_when).then_some(there)
}

fn start(tree: &Tree, id: Id) -> String {
    text(tree, id, 100).trim_start().to_owned()
}

fn text(tree: &Tree, id: Id, limit: usize) -> String {
    let mut out = String::new();
    for id in std::iter::once(id).chain(tree.below(id)) {
        if let Data::Text(text) = tree.data(id) {
            out.push_str(text);
        }
        if out.len() >= limit {
            break;
        }
    }
    out
}

fn shows_something(tree: &Tree, id: Id) -> bool {
    std::iter::once(id).chain(tree.below(id)).any(|id| is_visible(tree, id))
}

fn is_visible(tree: &Tree, id: Id) -> bool {
    match tree.data(id) {
        Data::Text(text) => text.contains(|c: char| c.is_alphanumeric() || c.is_ascii_punctuation() || c > '\u{2fff}'),
        Data::Element(element) => element.tag() == "img" && (element.get("src").is_some() || element.get(REMOTE_SRC).is_some()),
        Data::Other => false,
    }
}

/// Whether there is something to see before the element, or after everything in it. A signature below does not count.
fn has_content(tree: &Tree, body: Id, id: Id, before: bool) -> bool {
    let mut place = id;
    while place != body {
        let next = |id: Id| if before { tree.before(id) } else { tree.after(id) };
        for there in std::iter::successors(next(place), |id| next(*id)) {
            let is_signature = !before && tree.element(there).is_some_and(|element| element.has_class("moz-signature"));
            if !is_signature && shows_something(tree, there) {
                return true;
            }
        }
        match tree.parent(place) {
            Some(parent) => place = parent,
            None => break,
        }
    }
    false
}

/// Subjects of forwarded mail in the languages that are common in mail programs.
pub fn is_forwarded(subject: &str) -> bool {
    const MARKS: &[&str] = &[
        "fwd:",
        "fw:",
        "wg:",
        "tr:",
        "rv:",
        "enc:",
        "i:",
        "vb:",
        "vl:",
        "vs:",
        "pd:",
        "fs:",
        "doorst:",
        "i̇lt:",
        "ilt:",
        "továbbítás:",
        "転送:",
        "转发:",
        "轉寄:",
        "转发：",
        "轉寄：",
    ];
    MARKS.iter().any(|mark| starts_with(subject.trim_start(), mark))
}
