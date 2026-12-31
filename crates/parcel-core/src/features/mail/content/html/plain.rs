//! The text of a page: line breaks where a browser has them, lists with marks, quotes with `>`.

use super::tree::{Data, Element, Id, Step, Tree};
use super::{is_web, property, starts_with};
use crate::features::mail::content::snippet::is_note;

const MAX_TEXT: usize = 2 * 1024 * 1024;
const MAX_QUOTES: usize = 20;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Style {
    /// With the addresses of links and the descriptions of pictures.
    #[default]
    Full,
    /// Only the words, for the list of mails.
    Words,
}

const PARAGRAPHS: &[&str] = &["blockquote", "dl", "figure", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "ol", "p", "pre", "ul"];
const LINES: &[&str] = &[
    "address",
    "article",
    "aside",
    "body",
    "caption",
    "center",
    "dd",
    "div",
    "dt",
    "fieldset",
    "figcaption",
    "footer",
    "form",
    "header",
    "li",
    "main",
    "nav",
    "section",
    "table",
    "tr",
];

pub fn text(tree: &Tree, style: Style) -> String {
    let mut writer = Writer { style, ..Default::default() };
    let mut walk = tree.walk(tree.body());
    while let Some(step) = walk.next() {
        if writer.out.len() > MAX_TEXT {
            break;
        }
        match step {
            Step::Enter(id) => match tree.data(id) {
                Data::Text(text) => writer.text(text),
                Data::Element(element) if element.is_dropped() => walk.skip_children(),
                Data::Element(element) => writer.enter(tree, id, element),
                Data::Other => {}
            },
            Step::Leave(id) => {
                if let Some(element) = tree.element(id).filter(|element| !element.is_dropped()) {
                    writer.leave(id, element);
                }
            }
        }
    }
    writer.out
}

#[derive(Default)]
struct Writer {
    style: Style,
    out: String,
    /// Line breaks and spaces wait for the next word, so that there are none at the end.
    breaks: usize,
    gap: &'static str,
    /// The last block had only a fixed space in it: an empty line on purpose.
    fixed_space: bool,
    quotes: usize,
    /// How deep the last word was quoted.
    last_quotes: usize,
    /// One entry for each open list, with the next number if it has numbers.
    lists: Vec<Option<u32>>,
    mark: String,
    /// Where open links and blocks began.
    links: Vec<(Id, usize)>,
    blocks: Vec<(Id, usize)>,
    keep_spaces: Vec<Id>,
}

impl Writer {
    fn enter(&mut self, tree: &Tree, id: Id, element: &Element) {
        let tag = element.tag();
        let wanted = breaks_around(element);
        if wanted > 0 {
            self.breaks = self.breaks.max(wanted);
            self.blocks.push((id, self.out.len()));
            self.fixed_space = false;
        }
        let spaces = property(element.get("style").unwrap_or_default(), "white-space");
        if tag == "pre" || spaces.is_some_and(|value| starts_with(value, "pre")) {
            self.keep_spaces.push(id);
        }
        match tag {
            "br" => self.breaks += 1,
            "hr" if self.style == Style::Full => self.word("---"),
            "blockquote" => self.quotes += usize::from(is_quote(element)),
            "ul" => self.lists.push(None),
            "ol" => self.lists.push(Some(element.get("start").and_then(|start| start.parse().ok()).unwrap_or(1))),
            "li" if self.style == Style::Full => {
                self.mark = "  ".repeat(self.lists.len().saturating_sub(1).min(8));
                match self.lists.last_mut() {
                    Some(Some(number)) => {
                        self.mark += &format!("{number}. ");
                        *number = number.saturating_add(1);
                    }
                    _ => self.mark += "- ",
                }
            }
            "td" | "th" if tree.before(id).is_some() && self.breaks == 0 && !self.out.is_empty() => self.gap = "  ",
            "a" => self.links.push((id, self.out.len())),
            "img" if self.style == Style::Full => {
                if let Some(alt) = element.get("alt").map(str::trim).filter(|alt| !alt.is_empty()) {
                    self.text(&format!("[{alt}]"));
                }
            }
            _ => {}
        }
    }

    fn leave(&mut self, id: Id, element: &Element) {
        match element.tag() {
            "blockquote" => self.quotes = self.quotes.saturating_sub(usize::from(is_quote(element))),
            "ul" | "ol" => {
                self.lists.pop();
            }
            "li" => self.mark.clear(),
            "a" => {
                if let Some((_, start)) = self.links.pop_if(|(link, _)| *link == id) {
                    self.address(start, element);
                }
            }
            _ => {}
        }
        if self.keep_spaces.last() == Some(&id) {
            self.keep_spaces.pop();
        }
        if let Some((_, start)) = self.blocks.pop_if(|(block, _)| *block == id) {
            let is_empty_line = self.out.len() == start && self.fixed_space;
            self.breaks = self.breaks.max(if is_empty_line { 2 } else { breaks_around(element) });
            self.fixed_space = false;
        }
    }

    /// Adds the address of a link unless its text says the same.
    fn address(&mut self, start: usize, element: &Element) {
        let href = element.get("href").unwrap_or_default().trim();
        let text = self.out[start..].trim().to_owned();
        if self.style == Style::Words {
            if is_note(&text) {
                self.out.truncate(start);
                self.breaks = 1;
            }
            return;
        }
        if text.is_empty() {
            return;
        }
        let address = if starts_with(href, "mailto:") {
            &href["mailto:".len()..href.find('?').unwrap_or(href.len())]
        } else if starts_with(href, "tel:") {
            &href["tel:".len()..]
        } else if is_web(href) {
            href
        } else {
            return;
        };
        if !address.is_empty() && !text.contains(address) && short(&text) != short(address) {
            self.text(&format!(" ({address})"));
        }
    }

    fn text(&mut self, text: &str) {
        if self.keep_spaces.is_empty() {
            for (number, word) in text.split(char::is_whitespace).enumerate() {
                if number > 0 && self.breaks == 0 && self.gap.is_empty() && !self.out.is_empty() {
                    self.gap = " ";
                }
                self.word(word);
            }
            self.fixed_space |= text.contains('\u{a0}');
        } else {
            for (number, line) in text.split('\n').enumerate() {
                self.breaks += usize::from(number > 0);
                let words = line.trim_end();
                self.word(words);
                if words.len() < line.len() && self.breaks == 0 {
                    self.gap = " ";
                }
            }
        }
    }

    fn word(&mut self, word: &str) {
        if word.is_empty() {
            return;
        }
        let quotes = self.quotes.min(MAX_QUOTES);
        let prefix = ">".repeat(quotes);
        let space = if prefix.is_empty() { "" } else { " " };
        if self.out.is_empty() {
            self.out = format!("{prefix}{space}");
        } else if self.breaks > 0 {
            if self.breaks > 1 {
                self.out.push('\n');
                self.out.push_str(&prefix[..quotes.min(self.last_quotes)]);
            }
            self.out.push('\n');
            self.out.push_str(&prefix);
            self.out.push_str(space);
        } else {
            self.out.push_str(self.gap);
        }
        self.out.push_str(&std::mem::take(&mut self.mark));
        self.out.push_str(word);
        self.breaks = 0;
        self.gap = "";
        self.last_quotes = quotes;
    }
}

/// How many line breaks a browser puts around an element.
fn breaks_around(element: &Element) -> usize {
    let tag = element.tag();
    let display = || property(element.get("style").unwrap_or_default(), "display");
    // Outlook writes every line as a paragraph without a margin.
    let is_line = || {
        let margin = property(element.get("style").unwrap_or_default(), "margin").unwrap_or_default();
        element.has_class("MsoNormal") || margin.starts_with('0')
    };
    if tag == "p" && is_line() {
        1
    } else if PARAGRAPHS.contains(&tag) {
        2
    } else if LINES.contains(&tag) {
        usize::from(tag == "li" || tag == "tr" || display() != Some("inline"))
    } else {
        usize::from(display() == Some("block"))
    }
}

/// Gmail also indents text with a `<blockquote>`, but without a line beside it.
fn is_quote(element: &Element) -> bool {
    !property(element.get("style").unwrap_or_default(), "border").is_some_and(|border| starts_with(border, "none"))
}

/// `https://www.shop.example/` and `shop.example` are the same to a reader.
fn short(address: &str) -> String {
    let address = address.trim().to_lowercase();
    let address = address.strip_prefix("https://").or(address.strip_prefix("http://")).unwrap_or(&address);
    address.strip_prefix("www.").unwrap_or(address).trim_end_matches('/').to_owned()
}
