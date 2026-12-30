//! A filter for the CSS of a mail. Only known properties with harmless values get through, everything is
//! written anew from its tokens. Nothing in the result can load anything or leave its place.

use cssparser::{AtRuleParser, Delimiter, ParseError, Parser, ParserState, QualifiedRuleParser, StyleSheetParser, ToCss, Token};

/// Longer `style` attributes are bombs or mistakes.
pub const MAX_STYLE: usize = 4_000;
const MAX_LENGTH: f32 = 5_000.0;
const MAX_FUNCTIONS: u32 = 4;
/// Selectors times declarations times elements that are worth the time.
const MAX_EFFORT: usize = 30_000_000;

const PROPERTIES: &[&str] = &[
    "background",
    "background-color",
    "background-image",
    "background-position",
    "background-repeat",
    "background-size",
    "border",
    "border-bottom",
    "border-bottom-color",
    "border-bottom-left-radius",
    "border-bottom-right-radius",
    "border-bottom-style",
    "border-bottom-width",
    "border-collapse",
    "border-color",
    "border-left",
    "border-left-color",
    "border-left-style",
    "border-left-width",
    "border-radius",
    "border-right",
    "border-right-color",
    "border-right-style",
    "border-right-width",
    "border-spacing",
    "border-style",
    "border-top",
    "border-top-color",
    "border-top-left-radius",
    "border-top-right-radius",
    "border-top-style",
    "border-top-width",
    "border-width",
    "box-sizing",
    "caption-side",
    "clear",
    "color",
    "direction",
    "display",
    "empty-cells",
    "float",
    "font",
    "font-family",
    "font-size",
    "font-style",
    "font-variant",
    "font-weight",
    "height",
    "letter-spacing",
    "line-height",
    "list-style",
    "list-style-position",
    "list-style-type",
    "margin",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "margin-top",
    "max-height",
    "max-width",
    "min-height",
    "min-width",
    "opacity",
    "overflow",
    "overflow-wrap",
    "padding",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "table-layout",
    "text-align",
    "text-decoration",
    "text-indent",
    "text-transform",
    "vertical-align",
    "visibility",
    "white-space",
    "width",
    "word-break",
    "word-spacing",
    "word-wrap",
];

const DISPLAYS: &[&str] = &[
    "block",
    "inline",
    "inline-block",
    "inline-table",
    "list-item",
    "none",
    "table",
    "table-caption",
    "table-cell",
    "table-column",
    "table-column-group",
    "table-footer-group",
    "table-header-group",
    "table-row",
    "table-row-group",
];

const FUNCTIONS: &[&str] = &["calc", "clamp", "hsl", "hsla", "linear-gradient", "max", "min", "radial-gradient", "rgb", "rgba"];

/// Without parts of the height of the window: the height of the frame follows its content and would grow forever.
const UNITS: &[&str] = &["ch", "cm", "deg", "em", "ex", "grad", "in", "mm", "pc", "pt", "px", "rad", "rem", "turn", "vw"];

/// What happens to the address of a picture. In the end it is always `Drop`.
#[derive(Clone, Copy, PartialEq)]
pub enum Pictures {
    Keep,
    Drop,
}

/// Declarations that passed the filter.
#[derive(Default)]
pub struct Style {
    pub css: String,
    /// Web address of the first background picture.
    pub picture: Option<String>,
    count: usize,
}

/// Cleans the value of a `style` attribute.
pub fn style(css: &str, pictures: Pictures) -> Style {
    if css.len() > MAX_STYLE { Style::default() } else { declarations(&mut Parser::new(css), pictures) }
}

/// Cleans a style sheet for a page with this many elements. Rules inside `@media` and the like are left out.
pub fn stylesheet(css: &str, elements: usize) -> String {
    let mut out = String::new();
    let mut effort = MAX_EFFORT / elements.max(1);
    for (selectors, style) in StyleSheetParser::new(&mut Parser::new(css), &mut Rules).flatten() {
        let selectors: Vec<&str> = selectors.split(',').map(str::trim).filter(|one| is_plain(one)).collect();
        if style.count == 0 || selectors.is_empty() {
            continue;
        }
        let parts: usize = selectors.iter().map(|one| one.split_whitespace().count()).sum();
        let Some(left) = effort.checked_sub(parts * (style.count + 1)) else { break };
        effort = left;
        out.push_str(&selectors.join(","));
        out.push('{');
        out.push_str(&style.css);
        out.push_str("}\n");
    }
    out
}

struct Rules;

impl<'i> QualifiedRuleParser<'i> for Rules {
    type Prelude = &'i str;
    type QualifiedRule = (&'i str, Style);
    type Error = ();

    fn parse_prelude(&mut self, input: &mut Parser<'i>) -> Result<&'i str, ParseError<()>> {
        let start = input.position();
        while input.next().is_ok() {}
        Ok(input.slice_from(start))
    }

    fn parse_block(
        &mut self,
        selectors: &'i str,
        _: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<(&'i str, Style), ParseError<()>> {
        Ok((selectors, declarations(input, Pictures::Keep)))
    }
}

/// Knows no at-rule, so the parser skips them all.
impl<'i> AtRuleParser<'i> for Rules {
    type Prelude = ();
    type AtRule = (&'i str, Style);
    type Error = ();
}

/// Selectors with functions like `:has()` are slow and rare in mail.
fn is_plain(selector: &str) -> bool {
    !selector.is_empty() && selector.len() <= 200 && !selector.contains(['(', ')', '<', '{', '}'])
}

fn declarations(parser: &mut Parser, pictures: Pictures) -> Style {
    let mut style = Style::default();
    while !parser.is_exhausted() {
        let declaration = parser.parse_until_after(Delimiter::Semicolon, |input| {
            let name = input.expect_ident()?.to_ascii_lowercase();
            input.expect_colon()?;
            let mut value = Value { css: String::new(), background: false, pictures, picture: None };
            value.background = name == "background" || name == "background-image";
            let good = PROPERTIES.contains(&name.as_str()) && value.read(input, 0);
            // What is left over would be an error that ends the whole block.
            while input.next().is_ok() {}
            Ok::<_, ParseError<()>>((name, good.then_some(value)))
        });
        if let Ok((name, Some(value))) = declaration {
            let css = value.css.trim();
            if css.is_empty() || !is_allowed(&name, css) {
                continue;
            }
            style.picture = style.picture.or(value.picture);
            style.count += 1;
            style.css.push_str(&name);
            style.css.push(':');
            style.css.push_str(css);
            style.css.push(';');
        }
    }
    style
}

fn is_allowed(name: &str, value: &str) -> bool {
    match name {
        "display" => DISPLAYS.contains(&plain(value)),
        "overflow" => matches!(plain(value), "hidden" | "visible"),
        // Moves things over their neighbours.
        _ if name.starts_with("margin") => !value.contains('-'),
        _ => true,
    }
}

/// Everything else would have to be escaped, and no honest value needs that.
fn is_word(name: &str) -> bool {
    name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

/// The value without `!important`.
fn plain(value: &str) -> &str {
    value.split('!').next().unwrap_or_default().trim()
}

struct Value {
    css: String,
    background: bool,
    pictures: Pictures,
    picture: Option<String>,
}

impl Value {
    /// Copies the value token by token. False when there is anything that is not known to be harmless.
    fn read(&mut self, input: &mut Parser, functions: u32) -> bool {
        while let Ok(token) = input.next_including_whitespace().cloned() {
            match &token {
                Token::WhiteSpace(_) => {
                    self.css.push(' ');
                    continue;
                }
                Token::Ident(name) | Token::Hash(name) | Token::IDHash(name) if is_word(name) => {}
                Token::Number { .. } | Token::Percentage { .. } | Token::Comma | Token::Delim('/' | '+' | '-' | '*' | '!') => {}
                // Names of fonts.
                Token::QuotedString(text) if text.chars().all(|c| c.is_alphanumeric() || " -_.&+".contains(c)) => {}
                Token::Dimension { unit, value, .. }
                    if value.abs() <= MAX_LENGTH && UNITS.iter().any(|known| unit.eq_ignore_ascii_case(known)) => {}
                Token::UnquotedUrl(url) if self.background => {
                    self.url(url);
                    continue;
                }
                Token::Function(name) => {
                    let name = name.to_ascii_lowercase();
                    if name == "url" && self.background {
                        let url = input.parse_nested_block(|inner| Ok::<_, ParseError<()>>(inner.expect_string()?.to_string()));
                        let Ok(url) = url else { return false };
                        self.url(&url);
                        continue;
                    }
                    if functions == MAX_FUNCTIONS || !FUNCTIONS.contains(&name.as_str()) {
                        return false;
                    }
                    self.css.push_str(&name);
                    self.css.push('(');
                    let good = input.parse_nested_block(|inner| {
                        let good = self.read(inner, functions + 1);
                        while inner.next().is_ok() {}
                        Ok::<_, ParseError<()>>(good)
                    });
                    self.css.push(')');
                    if good != Ok(true) {
                        return false;
                    }
                    continue;
                }
                _ => return false,
            }
            if token.to_css(&mut self.css).is_err() {
                return false;
            }
        }
        true
    }

    /// Without its picture `background:#fff url(…)` still has its colour.
    fn url(&mut self, url: &str) {
        let url = url.trim();
        if !super::is_web(url) {
            self.css.push_str("none");
            return;
        }
        self.picture.get_or_insert_with(|| url.to_owned());
        match self.pictures {
            Pictures::Drop => self.css.push_str("none"),
            Pictures::Keep => {
                self.css.push_str("url(");
                // Writing a token into a string cannot fail.
                let _ = Token::QuotedString(url.into()).to_css(&mut self.css);
                self.css.push(')');
            }
        }
    }
}

/// The last value of a property, without `!important`. Only for looking at a style, not for cleaning.
pub fn property<'s>(style: &'s str, name: &str) -> Option<&'s str> {
    style
        .rsplit(';')
        .filter_map(|declaration| declaration.split_once(':'))
        .find(|(key, _)| key.trim().eq_ignore_ascii_case(name))
        .map(|(_, value)| plain(value))
}
