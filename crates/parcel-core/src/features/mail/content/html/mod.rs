//! Makes the HTML of a stranger safe to show.
//!
//! The page is read into a tree of our own, its style sheets become `style` attributes, and everything
//! that hides, tracks or loads is taken out. The last word has ammonia with a strict allow list: what it
//! writes is never changed again. The interface shows it in a frame without scripts.

mod css;
mod pictures;
mod plain;
mod quote;
pub mod tree;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use ammonia::{Builder, UrlRelative};
use css_inline::{CssInliner, KeepUninlinedCss, TagHandling};

use css::property;
pub use pictures::{Pictures, decoded};
pub use plain::Style as TextStyle;
pub use quote::is_forwarded;
pub use tree::escape;
use tree::{Data, Element, Step, Tree};

/// Larger mails exist, but no person wrote them.
const MAX_HTML: usize = 8 * 1024 * 1024;
/// Inlined styles can grow a page many times.
const MAX_INLINED: usize = 24 * 1024 * 1024;
const MAX_ATTRIBUTES: usize = 40;
const MAX_ADDRESS: usize = 8_000;
const QUOTE_CLASS: &str = "parcel-quote";

/// Where the interface finds the address of a picture that it may only load when the person agrees.
const REMOTE_SRC: &str = "data-remote-src";
const REMOTE_BACKGROUND: &str = "data-remote-background";

/// A page that was read. Without scripts, hidden parts and tracking pixels, but not cleaned yet.
pub struct Page {
    tree: Tree,
    /// A limit was reached, only the text can be used.
    cut: bool,
}

pub struct Clean {
    pub html: String,
    pub remote_images: bool,
    /// Parts of the mail that are visible as pictures.
    pub shown: HashSet<u32>,
}

impl Page {
    /// The beginning of a page, for its first words. Hidden parts stay in, senders put a summary there.
    pub fn beginning(html: &str) -> Page {
        let start = &html[..html.floor_char_boundary(128 * 1024)];
        let (Ok(tree) | Err(tree)) = Tree::parse(start);
        Page { tree, cut: true }
    }

    pub fn read(html: &str, pictures: &mut Pictures) -> Page {
        let start = &html[..html.floor_char_boundary(MAX_HTML)];
        let mut tree = match Tree::parse(start) {
            Ok(tree) if start.len() == html.len() => tree,
            Ok(mut tree) | Err(mut tree) => {
                prune(&mut tree);
                return Page { tree, cut: true };
            }
        };
        place_pictures(&mut tree, pictures);
        if let Some(inlined) = inline_styles(&tree) {
            tree = inlined;
        }
        move_body_colors(&mut tree);
        prune(&mut tree);
        Page { tree, cut: false }
    }

    pub fn text(&self, style: TextStyle) -> String {
        plain::text(&self.tree, style)
    }

    /// `None` when the page is too large or too deep to be shown.
    pub fn clean(mut self, pictures: &Pictures, forwarded: bool) -> Option<Clean> {
        if self.cut {
            return None;
        }
        let quote = if forwarded { None } else { quote::mark(&mut self.tree) };
        let body = self.tree.body();
        let mut shown = HashSet::new();
        let mut remote_images = false;
        for id in std::iter::once(body).chain(self.tree.below(body)).collect::<Vec<_>>() {
            let Some(element) = self.tree.element_mut(id) else { continue };
            if Some(id) != quote {
                element.remove("class");
            }
            shown.extend(element.get("src").and_then(|src| pictures.part(src)));
            remote_images |= element.get(REMOTE_SRC).or(element.get(REMOTE_BACKGROUND)).is_some();
        }
        // ammonia has no `<body>`. As a `<div>` it keeps its colours.
        if let Some(body) = self.tree.element_mut(body) {
            body.rename("div");
        }
        Some(Clean { html: sanitize(&self.tree.write(body), pictures.urls()), remote_images, shown })
    }
}

fn is_web(url: &str) -> bool {
    (starts_with(url, "https://") || starts_with(url, "http://")) && is_clean(url)
}

/// Browsers drop line breaks inside an address, so that `java\nscript:` works.
fn is_clean(url: &str) -> bool {
    url.len() <= MAX_ADDRESS && !url.contains(char::is_control)
}

/// Whoever loads a background writes its address into `url("…")`, and nothing may end that early.
const NOT_IN_CSS: [char; 8] = ['"', '\'', '(', ')', '\\', '<', '>', ' '];

fn for_css(url: &str) -> String {
    let encoded = |c| if NOT_IN_CSS.contains(&c) { format!("%{:02X}", u32::from(c)) } else { c.to_string() };
    url.chars().map(encoded).collect()
}

fn starts_with(text: &str, start: &str) -> bool {
    text.get(..start.len()).is_some_and(|there| there.eq_ignore_ascii_case(start))
}

/// Pictures of the mail get a number, pictures from the web move to where nothing loads them.
fn place_pictures(tree: &mut Tree, pictures: &mut Pictures) {
    for id in tree.below(tree.body()).collect::<Vec<_>>() {
        let Some(element) = tree.element_mut(id) else { continue };
        let mut count = 0;
        element.retain(|name, value| {
            count += 1;
            let limit = match name {
                "src" => MAX_HTML,
                "href" | "background" => MAX_ADDRESS,
                _ => css::MAX_STYLE,
            };
            count <= MAX_ATTRIBUTES && value.len() <= limit && !name.starts_with("on") && !name.starts_with("data-")
        });
        let Some(src) = element.get("src").map(|src| src.trim().to_owned()) else { continue };
        element.remove("src");
        if element.tag() != "img" {
            continue;
        }
        if is_web(&src) {
            element.set(REMOTE_SRC, &src);
        } else if let Some(number) = pictures.take(&src) {
            element.set("src", &number);
        }
    }
}

/// Turns the rules of all `<style>` elements into `style` attributes. `None` when there are none.
fn inline_styles(tree: &Tree) -> Option<Tree> {
    let all = tree.page()?;
    let mut css = String::new();
    for id in tree.below(all) {
        let Some(element) = tree.element(id).filter(|element| element.tag() == "style") else { continue };
        let media = element.get("media").unwrap_or_default().trim();
        if media.is_empty() || media.eq_ignore_ascii_case("all") || media.eq_ignore_ascii_case("screen") {
            for child in tree.children(id) {
                if let Data::Text(text) = tree.data(child) {
                    css.push_str(text);
                    css.push('\n');
                }
            }
        }
    }
    let css = css::stylesheet(&css, tree.len());
    if css.is_empty() {
        return None;
    }
    let page = format!("<html><head><style>{css}</style></head>{}</html>", tree.write(tree.body()));
    let inliner = CssInliner::options()
        .style_tags(TagHandling::Inline)
        .link_tags(TagHandling::Remove)
        .keep_uninlined_css(KeepUninlinedCss::None)
        .keep_classes(true)
        .keep_ids(true)
        .build();
    let mut out = Capped(vec![]);
    inliner.inline_to(&page, &mut out).ok()?;
    Tree::parse(std::str::from_utf8(&out.0).ok()?).ok()
}

/// Fails instead of growing without end.
struct Capped(Vec<u8>);

impl std::io::Write for Capped {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.0.len() + bytes.len() > MAX_INLINED {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The colours of a `<body>` have attributes of their own.
fn move_body_colors(tree: &mut Tree) {
    let page = tree.page().and_then(|id| tree.element(id));
    let kept: Vec<_> = ["dir", "lang"].into_iter().filter_map(|name| Some((name, page?.get(name)?.to_owned()))).collect();
    let id = tree.body();
    let Some(body) = tree.element_mut(id) else { return };
    let mut style = String::new();
    for (name, property) in [("bgcolor", "background-color"), ("text", "color")] {
        if let Some(color) = body.get(name).map(str::trim) {
            let hash = if color.len() == 6 && color.bytes().all(|byte| byte.is_ascii_hexdigit()) { "#" } else { "" };
            style += &format!("{property}:{hash}{color};");
        }
    }
    if !style.is_empty() {
        style += body.get("style").unwrap_or_default();
        body.set("style", &style);
    }
    for (name, value) in kept {
        if body.get(name).is_none() {
            body.set(name, &value);
        }
    }
}

/// Takes out what nobody can see, and moves background pictures to where nothing loads them.
fn prune(tree: &mut Tree) {
    let body = tree.body();
    let mut gone = vec![];
    let mut backgrounds = vec![];
    let mut walk = tree.walk(body);
    while let Some(step) = walk.next() {
        let Step::Enter(id) = step else { continue };
        let Some(element) = tree.element(id) else { continue };
        if id != body && (element.is_dropped() || is_hidden(element) || is_empty_picture(element)) {
            gone.push(id);
            walk.skip_children();
        } else if element.get("background").is_some() || element.get("style").is_some_and(|style| style.contains(['\\', '('])) {
            backgrounds.push(id);
        }
    }
    gone.into_iter().for_each(|id| tree.detach(id));
    for id in backgrounds {
        let Some(element) = tree.element_mut(id) else { continue };
        let style = css::style(element.get("style").unwrap_or_default(), css::Pictures::Drop);
        let picture = style.picture.or(element.get("background").map(|url| url.trim().to_owned()).filter(|url| is_web(url)));
        element.remove("background");
        element.set("style", &style.css);
        if let Some(picture) = picture {
            element.set(REMOTE_BACKGROUND, &for_css(&picture));
        }
    }
}

fn is_hidden(element: &Element) -> bool {
    let Some(style) = element.get("style") else { return element.get("hidden").is_some() };
    let is = |name: &str, value: &str| property(style, name).is_some_and(|there| there.eq_ignore_ascii_case(value));
    let is_zero = |name: &str| property(style, name).and_then(pixels) == Some(0.0);
    element.get("hidden").is_some()
        || is("display", "none")
        || is("visibility", "hidden")
        || is("mso-hide", "all")
        || is_zero("opacity")
        || is("overflow", "hidden") && (is_zero("max-height") || is_zero("height") || is_zero("max-width"))
}

/// A picture that is not there to be seen: nothing is left of it, or it only tells the sender that it was loaded.
fn is_empty_picture(element: &Element) -> bool {
    if element.tag() != "img" || element.get("src").is_some() {
        return false;
    }
    if element.get(REMOTE_SRC).is_none() {
        return element.get("alt").is_none_or(|alt| alt.trim().is_empty());
    }
    let style = element.get("style").unwrap_or_default();
    let size = |name: &str| property(style, name).and_then(pixels).or_else(|| pixels(element.get(name)?));
    match (size("width"), size("height")) {
        (Some(width), Some(height)) => width < 1.0 || height < 1.0 || width <= 2.0 && height <= 2.0,
        (Some(only), None) | (None, Some(only)) => only <= 1.0,
        (None, None) => false,
    }
}

/// The number of `12`, `12px` or `0%`, but not of `50%`.
fn pixels(value: &str) -> Option<f32> {
    let value = value.trim();
    let end = value.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(value.len());
    let number = value[..end].parse().ok()?;
    (number == 0.0 || !value.ends_with('%')).then_some(number)
}

pub const TAGS: &[&str] = &[
    "a",
    "abbr",
    "address",
    "article",
    "aside",
    "b",
    "bdi",
    "big",
    "blockquote",
    "br",
    "caption",
    "center",
    "cite",
    "code",
    "col",
    "colgroup",
    "dd",
    "del",
    "dfn",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "font",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "i",
    "img",
    "ins",
    "kbd",
    "li",
    "main",
    "mark",
    "ol",
    "p",
    "pre",
    "q",
    "s",
    "samp",
    "section",
    "small",
    "span",
    "strike",
    "strong",
    "sub",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "tt",
    "u",
    "ul",
    "var",
    "wbr",
];

const CELL: &[&str] = &["align", "bgcolor", "colspan", "height", "nowrap", "rowspan", "valign", "width"];

/// Attributes besides `align`, `dir`, `lang`, `style` and the address of a background. There is no `title`: its hint
/// could look like Parcel naming the target of a link.
const ATTRIBUTES: &[(&str, &[&str])] = &[
    ("a", &["href"]),
    ("col", &["span", "width"]),
    ("colgroup", &["span", "width"]),
    ("font", &["color", "face", "size"]),
    ("hr", &["color", "noshade", "size", "width"]),
    ("img", &["alt", "border", "height", "hspace", REMOTE_SRC, "src", "vspace", "width"]),
    ("li", &["type", "value"]),
    ("ol", &["start", "type"]),
    ("table", &["bgcolor", "border", "cellpadding", "cellspacing", "height", "width"]),
    ("tbody", &["valign"]),
    ("td", CELL),
    ("tfoot", &["valign"]),
    ("th", CELL),
    ("thead", &["valign"]),
    ("tr", &["bgcolor", "height", "valign"]),
    ("ul", &["type"]),
];

static ALLOWED: LazyLock<HashMap<&str, HashSet<&str>>> =
    LazyLock::new(|| ATTRIBUTES.iter().map(|(tag, names)| (*tag, names.iter().copied().collect())).collect());

/// The last step. It trusts nothing that was done before.
fn sanitize(html: &str, pictures: Vec<Arc<str>>) -> String {
    Builder::empty()
        .tags(TAGS.iter().copied().collect())
        .clean_content_tags(tree::DROPPED.iter().copied().collect())
        .generic_attributes(["align", "dir", "lang", "style", REMOTE_BACKGROUND].into())
        .tag_attributes(ALLOWED.clone())
        .set_tag_attribute_values([("a", [("target", "_blank")].into())].into())
        .link_rel(Some("noopener noreferrer"))
        .allowed_classes([("div", [QUOTE_CLASS].into())].into())
        .url_schemes(["http", "https", "mailto", "tel", "cid"].into())
        .url_relative(UrlRelative::Deny)
        .strip_comments(true)
        .attribute_filter(move |tag, name, value| attribute(tag, name, value, &pictures))
        .clean(html)
        .to_string()
}

fn attribute<'v>(tag: &str, name: &str, value: &'v str, pictures: &[Arc<str>]) -> Option<Cow<'v, str>> {
    let is = |good: fn(char) -> bool| (value.len() <= 100 && value.chars().all(good)).then_some(Cow::Borrowed(value));
    match name {
        "style" => Some(css::style(value, css::Pictures::Drop).css).filter(|css| !css.is_empty()).map(Cow::Owned),
        "src" => pictures.get(pictures::number(value)?).map(|url| Cow::Owned(url.to_string())),
        "href" => {
            let href = value.trim();
            let good = is_web(href) || starts_with(href, "mailto:") || starts_with(href, "tel:");
            (tag == "a" && good && is_clean(href)).then_some(Cow::Borrowed(href))
        }
        REMOTE_BACKGROUND if value.contains(NOT_IN_CSS) => None,
        REMOTE_SRC | REMOTE_BACKGROUND => is_web(value).then_some(Cow::Borrowed(value)),
        "class" => (value == QUOTE_CLASS).then_some(Cow::Borrowed(value)),
        "alt" | "target" | "rel" => Some(Cow::Borrowed(value)),
        "dir" => ["ltr", "rtl", "auto"].iter().any(|dir| value.eq_ignore_ascii_case(dir)).then_some(Cow::Borrowed(value)),
        // Browsers reserve room for every column.
        "colspan" | "rowspan" | "span" => value.trim().parse().is_ok_and(|n: u32| n <= 1000).then_some(Cow::Borrowed(value)),
        "face" => is(|c| c.is_alphanumeric() || " ,'-_.".contains(c)),
        "bgcolor" | "color" => is(|c| c.is_ascii_alphanumeric() || "#(), .%".contains(c)),
        _ => is(|c| c.is_ascii_alphanumeric() || "-%. ".contains(c)),
    }
}
