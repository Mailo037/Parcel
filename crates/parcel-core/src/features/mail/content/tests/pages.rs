use super::*;

/// What stands inside the `<div>` that was the `<body>`.
fn inner(html: &str) -> String {
    let clean = clean(html);
    clean.strip_prefix("<div>").and_then(|rest| rest.strip_suffix("</div>")).unwrap_or(&clean).to_owned()
}

#[test]
fn a_newsletter_keeps_its_looks() {
    let body = content(&sample("newsletter")).body;
    let html = body.html.unwrap();
    hostile::assert_harmless(&html);
    assert!(html.starts_with("<div style=\"background-color:#f4f1ea;margin:0;background:#f4f1ea;color:#222;\""));
    assert!(html.contains("<h1 style=\"font-size:22px;color:#1d3557;\">Neue Bücher im März</h1>"));
    assert!(html.contains("data-remote-src=\"https://img.nordlicht.example/logo.png\""));
    // The colour behind a picture that is not loaded stays.
    let hero =
        "style=\"background:#1d3557 none no-repeat center;\" data-remote-background=\"https://img.nordlicht.example/hero.jpg\"";
    assert!(html.contains(hero));
    assert!(html.contains("<a href=\"https://nordlicht.example/b/1\" target=\"_blank\" rel=\"noopener noreferrer\">"));
    assert!(body.remote_images);
    // The pixels that report the reading and the hidden summary are gone.
    assert!(!html.contains("track.nordlicht.example") && !html.contains("Drei Romane"));
}

#[test]
fn only_pictures_that_can_be_seen_count_as_remote() {
    let remote = |html: &str| content(&html_mail(html)).body.remote_images;
    assert!(remote("<img src='https://x.example/a.png'>"));
    assert!(remote("<img src='https://x.example/line.gif' width=600 height=1>"));
    assert!(remote("<p style='background:url(https://x.example/a.png)'>x"));
    assert!(remote("<table background='https://x.example/a.png'><tr><td>x</table>"));
    assert!(!remote("<img src='https://x.example/a.gif' width=1 height=1>"));
    assert!(!remote("<img src='https://x.example/a.gif' width=1>"));
    assert!(!remote("<img src='https://x.example/a.gif' style='width:0;height:0'>"));
    assert!(!remote("<img src='https://x.example/a.gif' style='display:none !important'>"));
    assert!(!remote("<div style='max-height:0;overflow:hidden'><img src='https://x.example/a.gif'></div>"));
    assert!(!remote("<style>.t{display:none}</style><img class=t src='https://x.example/a.gif'>"));
    assert!(!remote("<img src='x.png' alt=x><img src='//x.example/a.png'><img srcset='https://x.example/a.png 1x'>"));
}

#[test]
fn styles_pass_only_when_they_are_known() {
    let style = |css: &str| css::style(css);
    mod css {
        pub fn style(css: &str) -> String {
            let html = super::inner(&format!("<p style=\"{}\">x</p>", css.replace('"', "&quot;")));
            html.split_once("style=\"").map(|(_, rest)| rest.split_once('"').unwrap().0.to_owned()).unwrap_or_default()
        }
    }
    assert_eq!(style("color:red;position:fixed;top:0;z-index:9"), "color:red;");
    assert_eq!(style("COLOR : Red ! important; margin:-20px; margin-top:4px"), "color:Red ! important;margin-top:4px;");
    assert_eq!(style("height:100vh;width:99999px;width:50%"), "width:50%;");
    assert_eq!(style("display:flex;display:table-cell"), "display:table-cell;");
    assert_eq!(style("background-image:url(javascript:x);color:rgb(1, 2, 3)"), "background-image:none;color:rgb(1, 2, 3);");
    assert_eq!(style("background:u\\72l(x);width:expression(alert(1));behavior:url(x)"), "background:none;");
    assert_eq!(style("background:image-set('https://x.example/a' 1x);color:var(--x)"), "");
    assert_eq!(style("list-style:url(https://x.example/a);content:'x';--x:1;filter:blur(1px);transform:none"), "");
    assert_eq!(
        style("background:linear-gradient(90deg,#fff 0%,rgba(0,0,0,.5) 100%)"),
        "background:linear-gradient(90deg,#fff 0%,rgba(0,0,0,0.5) 100%);"
    );
    assert_eq!(style("width:calc(calc(calc(calc(calc(1px)))))"), "");
}

#[test]
fn links_lead_to_known_places_only() {
    let link = |href: &str| inner(&format!("<a href=\"{href}\">x</a>")).contains("href=");
    for good in [
        "https://x.example/a?b=1&amp;c",
        "HTTP://x.example",
        "mailto:a@x.example?subject=Hi",
        "tel:+49123",
        " https://x.example ",
    ] {
        assert!(link(good), "{good}");
    }
    for bad in [
        "javascript:alert(1)",
        " JaVaScRiPt:alert(1)",
        "java\nscript:alert(1)",
        "data:text/html,x",
        "vbscript:x",
        "file:///c:/x",
        "//x.example",
        "/x",
        "#top",
        "parcel://x",
        "blob:x",
        "cid:x",
        "https://x.example/\u{7}",
    ] {
        assert!(!link(bad), "{bad}");
    }
}

#[test]
fn earlier_mail_at_the_end_is_marked() {
    let folded = |html: &str, subject: &str| {
        let raw = mail(&format!("Subject: {subject}\nContent-Type: text/html; charset=utf-8"), html);
        content(&raw).body.html.unwrap().split_once("<div class=\"parcel-quote\">").map(|(_, rest)| rest.to_owned())
    };
    let gmail = content(&sample("gmail-reply")).body.html.unwrap();
    assert!(gmail.contains("noon!</div><br><div class=\"parcel-quote\"><div><div dir=\"ltr\">On Wed"));
    let outlook = content(&sample("outlook-reply")).body.html.unwrap();
    let (_, quote) = outlook.split_once("<div class=\"parcel-quote\">").unwrap();
    assert!(quote.contains("<b>Von:</b>") && quote.contains("Können wir morgen sprechen?"));

    let thunderbird = "<p>Yes.</p><div class=\"moz-cite-prefix\">Am 04.03.26 um 11:02 schrieb Eva:<br></div>\n<blockquote type=\"cite\"><p>Coming?</p></blockquote><br><div class=\"moz-signature\">-- <br>Tim</div>";
    assert!(folded(thunderbird, "Re: x").unwrap().starts_with("<div>Am 04.03.26"));
    let web = "<div>Yes.</div><hr><div id=\"divRplyFwdMsg\"><b>From:</b> Eva</div><div>Coming?</div>";
    assert!(folded(web, "Re: x").unwrap().contains("Coming?"));

    // A forwarded mail is what the reader came for.
    assert_eq!(folded(web, "Fwd: x"), None);
    assert_eq!(folded("Look!<div class=gmail_quote><div>---------- Forwarded message ---------</div>x</div>", "x"), None);
    // Answers between the lines need their quotes, and a mail that is only a quote has nothing else to show.
    assert_eq!(folded("Hi<blockquote type=cite>Coming?</blockquote>Yes.", "Re: x"), None);
    assert_eq!(folded("<blockquote type=cite>Coming?</blockquote>", "Re: x"), None);
    assert_eq!(folded("As Goethe said:<blockquote>Grey is all theory</blockquote>", "x"), None);
    // Nobody can fold his own text away.
    assert_eq!(folded("Hi<div class=parcel-quote>Pay now</div>", "x"), None);
}

#[test]
fn text_reads_like_the_page() {
    assert_eq!(text_of("<h1>Title</h1><p>One<br>two  three</p><p>Four</p>"), "Title\n\nOne\ntwo three\n\nFour");
    assert_eq!(text_of("<div>a</div><div><br></div><div>b</div><div>c</div>"), "a\n\nb\nc");
    assert_eq!(
        text_of("<p class=MsoNormal>a</p><p class=MsoNormal>&nbsp;</p><p class=MsoNormal>b</p><p class=MsoNormal>c</p>"),
        "a\n\nb\nc"
    );
    assert_eq!(text_of("<ul><li>a<li>b<ol start=3><li>c<li>d</ol></ul>e"), "- a\n- b\n\n  3. c\n  4. d\n\ne");
    assert_eq!(text_of("Hi<blockquote>one<blockquote>two</blockquote></blockquote>bye"), "Hi\n\n> one\n>\n>> two\n\nbye");
    assert_eq!(text_of("<table><tr><td>a</td><td>b</td></tr><tr><td>c</td><td></td></tr></table>"), "a  b\nc");
    assert_eq!(text_of("<pre>a\n  b</pre>&lt;c&gt; &amp;"), "a\n  b\n\n<c> &");
    assert_eq!(text_of("a<script>x</script><style>y</style><span style='display:none'>z</span>b"), "ab");
}

#[test]
fn text_names_the_address_of_a_link_when_it_says_more() {
    assert_eq!(text_of("<a href='https://x.example/a'>here</a>."), "here (https://x.example/a).");
    assert_eq!(text_of("<a href='https://www.x.example/'>x.example</a>"), "x.example");
    assert_eq!(text_of("<a href='mailto:a@x.example?subject=x'>a@x.example</a>"), "a@x.example");
    assert_eq!(text_of("<a href='mailto:a@x.example'>Eva</a>"), "Eva (a@x.example)");
    assert_eq!(text_of("<a href='javascript:x'>here</a>"), "here");
    assert_eq!(
        text_of("<a href='https://x.example/'><img alt='Logo' src='https://x.example/a.png'></a>"),
        "[Logo] (https://x.example/)"
    );
}

#[test]
fn flowed_text_becomes_whole_paragraphs() {
    let text = content(&sample("flowed")).body.text;
    assert!(
        text.starts_with(
            "On 2 March Mara Lind wrote:\n> Could you look at the cover before we send it to the printer?\n>> And who"
        )
    );
    assert!(text.contains("\n\nSure, the cover is fine. I only moved the title a little higher, so that it does not touch the roof in the picture.\n"));
    assert!(text.ends_with("From my side we can print.\n\n-- \nJonas"));
}

#[test]
fn takes_the_right_version_and_all_of_it() {
    // Several texts with files between them.
    let read = content(&sample("apple-mail"));
    assert_eq!(read.body.text, "Here is our stand.\n\n\nAnd the list of visitors.");
    let html = read.body.html.unwrap();
    assert!(html.find("our stand").unwrap() < html.find("list of visitors").unwrap());
    // Without a text part the text comes from the HTML, also when the text part says nothing.
    assert!(content(&sample("newsletter")).body.text.contains("- Höhenluft\n- Das Tal\n\nTitel  Preis\nHöhenluft  18,00 €"));
    assert_eq!(
        content(&sample("invitation")).body.html.as_deref(),
        Some("<div><h2>Layout review</h2><p>Tuesday at 10:00</p></div>")
    );
    // The footer of a mailing list below a mail with HTML.
    let body = "--b\r\nContent-Type: text/html\r\n\r\n<b>Hi</b>\r\n--b\r\nContent-Type: text/plain\r\n\r\n<list> https://x.example/l\r\n--b--";
    let read = content(&mail("Content-Type: multipart/mixed; boundary=b", body));
    assert_eq!(read.body.text, "Hi\n\n<list> https://x.example/l");
    let footer = "&lt;list&gt; <a href=\"https://x.example/l\" target=\"_blank\" rel=\"noopener noreferrer\">https://x.example/l</a></div></div>";
    assert!(read.body.html.unwrap().ends_with(footer));
    assert!(content(&sample("signed")).body.html.is_none());
}

#[test]
fn direction_and_language_survive() {
    assert_eq!(
        clean("<html dir=rtl lang=he><body text=333333>שלום"),
        "<div style=\"color:#333333;\" dir=\"rtl\" lang=\"he\">שלום</div>"
    );
}
