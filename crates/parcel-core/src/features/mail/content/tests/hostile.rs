//! Mails that want to harm. Whatever arrives, the result has to be harmless, and quickly so.

use std::time::{Duration, Instant};

use super::html::tree::{Data, Tree};
use super::*;

/// Reads cleaned HTML once more as a browser does and looks at every element that comes out.
pub fn assert_harmless(html: &str) {
    let tree = match Tree::parse(html) {
        Ok(tree) | Err(tree) => tree,
    };
    let page = tree.body();
    for id in tree.below(page) {
        let Data::Element(element) = tree.data(id) else { continue };
        let tag = element.tag();
        assert!(html::TAGS.contains(&tag), "<{tag}> in {html}");
        for (name, value) in element.attributes() {
            let good = match name {
                "src" => tag == "img" && value.starts_with("data:image/") && !value.starts_with("data:image/svg"),
                "href" => {
                    tag == "a"
                        && ["http://", "https://", "mailto:", "tel:"].iter().any(|start| value.to_lowercase().starts_with(start))
                }
                "data-remote-src" => value.to_lowercase().starts_with("http"),
                "data-remote-background" => value.to_lowercase().starts_with("http") && !value.contains(['"', '\'', ')', '\\']),
                "style" => {
                    let style = value.to_lowercase();
                    !["url(", "\\", "expression(", "@", "<", "var("].iter().any(|word| style.contains(word))
                        && !style.split(';').any(|one| one.trim().starts_with("position"))
                }
                "class" => value == "parcel-quote",
                "target" => value == "_blank",
                "rel" => value == "noopener noreferrer",
                "align" | "alt" | "bgcolor" | "border" | "cellpadding" | "cellspacing" | "color" | "colspan" | "dir" | "face"
                | "height" | "hspace" | "lang" | "noshade" | "nowrap" | "rowspan" | "size" | "span" | "start" | "type"
                | "valign" | "value" | "vspace" | "width" => true,
                _ => false,
            };
            assert!(good, "{name}={value:?} on <{tag}> in {html}");
        }
    }
}

/// What has to be true for every mail.
fn check(raw: &[u8]) {
    let read = content(raw);
    if let Some(html) = &read.body.html {
        assert_harmless(html);
    }
    assert!(read.envelope.snippet.chars().count() <= 200);
    if let Some(code) = &read.envelope.code {
        assert!((4..=11).contains(&code.len()) && code.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'));
    }
    for listed in &read.files {
        assert!(!listed.name.is_empty() && !listed.name.contains(['/', '\\', '\0', '\u{202e}']));
        assert_eq!(file(raw, listed.part).map(|file| file.bytes.len() as u64), Some(listed.size));
    }
    let (header, body) = split(raw);
    envelope(header, &body[..body.len().min(2048)]);
}

#[test]
fn nothing_of_a_hostile_mail_loads_or_runs() {
    let html = content(&sample("hostile")).body.html.unwrap();
    assert_harmless(&html);
    // Addresses of its host stand only where nothing loads them.
    for (at, _) in html.match_indices("host.invalid") {
        let attribute = html[..at].rsplit(' ').next().unwrap();
        assert!(attribute.starts_with("data-remote-"), "{attribute}");
    }
    assert!(!html.contains("alert") && !html.contains("evil.invalid"));
    assert!(html.contains("cell") && html.contains("https://ok.example/"));
}

#[test]
fn known_tricks_do_not_work() {
    for html in [
        "<math><mtext><table><mglyph><style><!--</style><img title=\"--&gt;&lt;img src=1 onerror=alert(1)&gt;\">",
        "<svg></p><style><a id=\"</style><img src=1 onerror=alert(1)>\">",
        "<noscript><p title=\"</noscript><img src=x onerror=alert(1)>\">",
        "<style>p{font-family:\"\\3c/style\\3e\\3cimg src=https://x.example/a onerror=alert(1)\\3e\"}</style><p>x",
        "<style></style\n><script>alert(1)</script><p>x",
        "<img src=\"data:image/svg+xml;base64,PHN2Zy8+\"><img src='data:text/html,<script>alert(1)</script>'>",
        "<img src=\"cid:0\"><img data-remote-src=\"javascript:alert(1)\"><p data-remote-background='x:y'>",
        "<a href=\"https://x.example\" style=\"position:fixed;top:0;left:0;width:100%;height:100%\">x</a>",
        "<p style=\"background:url(\"https://x.example/a);color:red\">x",
        "<p style='font-family:\"&lt;/p&gt;&lt;script&gt;\"'>x",
        "<template><script>alert(1)</script></template><xmp><script>alert(1)</script></xmp><plaintext><script>",
        "<a href=\"https://x.example/&quot; onclick=&quot;alert(1)\">x</a>",
        "<img src=x alt='\"><script>alert(1)</script>'>",
        "<frameset><frame src=javascript:alert(1)></frameset>",
        "<p \"><script=x onclick=alert(1)>x",
        "<table><style>*{}</style><tr><td background=\"javascript:x\">x",
    ] {
        clean(html);
    }
}

/// The interface writes the address into `url("…")`.
#[test]
fn a_background_cannot_leave_its_place() {
    let html = clean(
        "<div background='https://x.example/a b.png?\");position:fixed;x:url(&apos;'>x</div><p background='https://x.example/a.png?a=1&amp;b=%20'>x",
    );
    assert!(html.contains("data-remote-background=\"https://x.example/a%20b.png?%22%29;position:fixed;x:url%28%27\""), "{html}");
    assert!(html.contains("data-remote-background=\"https://x.example/a.png?a=1&amp;b=%20\""), "{html}");
}

/// A small generator, so that a failure can be repeated.
struct Dice(u64);

impl Dice {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end.max(1) as u64) as usize
    }
}

#[test]
fn broken_versions_of_the_samples_are_harmless() {
    const PIECES: &[&str] = &[
        "<",
        ">",
        "\"",
        "'",
        "&",
        "&#x202e;",
        "</",
        "<!--",
        "-->",
        "<![CDATA[",
        "<style>",
        "</style>",
        "<script>",
        "<svg>",
        "<math>",
        "<mtext>",
        "<mglyph>",
        "<desc>",
        "<table>",
        "<select>",
        "<template>",
        "<a href=",
        "<img src=\"cid:",
        "<b>",
        "</p>",
        "<blockquote type=cite>",
        "style=\"",
        "url(",
        "{",
        "}",
        ";",
        ":",
        "calc(",
        "\\",
        "\r\n",
        "\r\n\r\n",
        "\r\n--",
        "--\r\n",
        "=",
        "=?utf-8?B?",
        "?=",
        "\u{202e}",
        "\u{200c}",
        "\0",
        "%",
        "base64",
        "charset=",
        "Content-Type: multipart/mixed; boundary=",
        "Content-Type: message/rfc822\r\n\r\n",
        "filename=",
        "From: ",
    ];
    // More rounds for a long search: PARCEL_ROUNDS=100000 cargo test --release …
    let rounds = std::env::var("PARCEL_ROUNDS").ok().and_then(|rounds| rounds.parse().ok()).unwrap_or(60);
    let mut dice = Dice(0x5eed_1234_abcd);
    for (_, good) in samples() {
        for _ in 0..rounds {
            let mut raw = good.clone();
            for _ in 0..=dice.below(8) {
                let at = dice.below(raw.len());
                match dice.below(5) {
                    0 => raw[at] = dice.below(256) as u8,
                    1 => drop(raw.drain(at..(at + dice.below(80)).min(good.len()).min(raw.len()).max(at))),
                    2 => {
                        let copy = raw[at..(at + dice.below(200)).min(raw.len())].to_vec();
                        let to = dice.below(raw.len());
                        raw.splice(to..to, copy);
                    }
                    _ => drop(raw.splice(at..at, PIECES[dice.below(PIECES.len())].bytes())),
                }
                if raw.is_empty() {
                    break;
                }
            }
            check(&raw);
        }
    }
    for _ in 0..rounds * 10 {
        let soup: String = (0..dice.below(40)).map(|_| PIECES[dice.below(PIECES.len())]).collect();
        check(&html_mail(&soup));
    }
}

#[test]
fn samples_can_be_cut_anywhere() {
    for (_, raw) in samples() {
        let (header, body) = split(&raw);
        for end in (0..raw.len()).step_by(50) {
            check(&raw[..end]);
            envelope(header, &body[..end.min(body.len())]);
        }
    }
}

fn repeated(count: usize, part: impl Fn(usize) -> String) -> String {
    (0..count).map(part).collect()
}

#[test]
fn bombs_do_not_keep_parcel_busy() {
    let shown = [
        ("rules", format!("<style>{}</style>{}", repeated(5_000, |n| format!("p{{color:#{n:06x}}}")), "<p>x</p>".repeat(5_000))),
        (
            "slow selectors",
            format!("<style>{}</style>{}", "* * * * *{color:red;width:1px}".repeat(2_000), "<p>x</p>".repeat(5_000)),
        ),
        ("brackets", format!("<style>p{{width:{}</style><p style='width:{}'>x", "calc(".repeat(50_000), "calc(".repeat(700))),
        ("quotes", format!("x{}y", "<blockquote type=cite></blockquote>".repeat(10_000))),
        ("nesting", format!("{}x", "<blockquote>".repeat(900))),
    ];
    for (name, html) in &shown {
        let started = Instant::now();
        let read = content(&html_mail(html));
        assert!(read.body.html.is_some() && read.body.text.contains('x'), "{name}");
        assert_harmless(&read.body.html.unwrap());
        assert!(started.elapsed() < Duration::from_secs(20), "{name}: {:?}", started.elapsed());
    }
    // Too much for any browser. What is there of the text is shown without looks.
    let refused = [
        ("depth", format!("Hello{}", "<div>".repeat(200_000))),
        ("open tags", format!("Hello{}{}", repeated(900, |n| format!("<font color={n}>")), "<p>x".repeat(50_000))),
        ("elements", format!("Hello{}", "<i>x</i>".repeat(200_000))),
        ("size", format!("Hello{}", " x".repeat(5_000_000))),
    ];
    for (name, html) in &refused {
        let started = Instant::now();
        let read = content(&html_mail(html));
        assert!(read.body.html.is_none() && read.body.text.starts_with("Hello"), "{name}");
        assert!(started.elapsed() < Duration::from_secs(20), "{name}: {:?}", started.elapsed());
    }
    // One tag with a hundred thousand attributes.
    let started = Instant::now();
    content(&html_mail(&format!("Hello<a {}>x</a>", repeated(100_000, |n| format!("a{n} ")))));
    assert!(started.elapsed() < Duration::from_secs(20), "{:?}", started.elapsed());
}

#[test]
fn bombs_in_the_structure_end_early() {
    let many = format!("--b\r\n\r\ntext\r\n{}", "--b\r\nContent-Type: image/png\r\n\r\nx\r\n".repeat(20_000));
    let read = content(&mail("Content-Type: multipart/mixed; boundary=b", &many));
    assert_eq!(read.body.text, "text");
    assert!(read.files.len() < MAX_PARTS);

    let deep = repeated(500, |n| format!("--b{n}\r\nContent-Type: multipart/mixed; boundary=b{}\r\n\r\n", n + 1));
    check(&mail("Content-Type: multipart/mixed; boundary=b0", &deep));
    let nested = "Content-Type: message/rfc822\r\n\r\n".repeat(500);
    check(nested.as_bytes());

    let crowd = envelope(format!("To: {}", "a@x.example, ".repeat(50_000)).as_bytes(), b"");
    assert_eq!(crowd.to.len(), 2_000);
}

/// 200 KB as shops send them: tables in tables, a style sheet, a picture for every article.
#[test]
fn a_large_newsletter_is_quick() {
    let rules =
        repeated(80, |n| format!(".c{n}{{color:#0{n:02}fff;padding:{n}px;background:#fff}} td.c{n} a{{color:#123456}}\n"));
    let mut html = format!("<html><head><style>body{{margin:0}}.b{{font:14px/1.5 Arial}}{rules}</style></head><body>");
    let mut articles = 0;
    while html.len() < 200_000 {
        articles += 1;
        html += &format!(
            "<table width=\"600\" cellpadding=\"0\"><tr><td class=\"c{} b\" style=\"padding:4px;border-bottom:1px solid #ddd\">\
             <a href=\"https://shop.example/p/{articles}?utm=1\"><img src=\"https://img.shop.example/{articles}.jpg\" width=\"100\" height=\"80\"></a>\
             </td><td class=\"b\">Article {articles}<br><b>{articles},99 €</b></td></tr></table>\n",
            articles % 80
        );
    }
    let raw = html_mail(&html);
    let started = Instant::now();
    let read = content(&raw);
    let time = started.elapsed();
    println!("{} KB in {time:?}", raw.len() / 1000);
    assert_eq!(read.body.html.unwrap().matches("data-remote-src").count(), articles);
    assert!(time < Duration::from_secs(5), "{time:?}");
}
