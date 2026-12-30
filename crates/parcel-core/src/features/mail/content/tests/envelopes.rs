use super::*;

fn header(lines: &str) -> Envelope {
    envelope(lines.replace('\n', "\r\n").as_bytes(), b"")
}

fn person(name: &str, address: &str) -> Person {
    Person { name: name.into(), address: address.into() }
}

#[test]
fn reads_every_field() {
    let read = content(&sample("flowed")).envelope;
    assert_eq!(read.from, person("Reiter, Jonas", "jonas@studio.example"));
    assert_eq!(read.to, [person("Mara Lind", "mara@studio.example")]);
    assert_eq!(read.cc, [person("Ola", "ola@studio.example"), person("Berg, Tim", "tim@studio.example")]);
    assert_eq!(read.subject, "Re: Plan for the spring issue");
    assert_eq!(read.date, Some(1_772_525_700_000));
    assert_eq!(read.message_id.as_deref(), Some("reply-2@studio.example"));
    assert_eq!(read.references, ["start@studio.example", "reply-1@studio.example"]);
    assert!(!read.has_files);
}

#[test]
fn a_draft_knows_who_gets_it_in_secret() {
    let read = header("From: ana@x.example\nTo: ben@y.example\nBcc: Eva Berg <eva@z.example>, tim@z.example\nSubject: Hi");
    assert_eq!(read.bcc, [person("Eva Berg", "eva@z.example"), person("", "tim@z.example")]);
    assert_eq!(read.to, [person("", "ben@y.example")]);
}

#[test]
fn list_and_reader_agree() {
    for (name, raw) in samples() {
        let (header, body) = split(&raw);
        assert_eq!(envelope(header, body), content(&raw).envelope, "{name}");
    }
}

#[test]
fn reads_old_charsets() {
    let japanese = content(&sample("japanese"));
    assert_eq!(japanese.envelope.from.name, "山田 太郎");
    assert_eq!(japanese.envelope.subject, "会議のお知らせ");
    assert_eq!(japanese.body.text, "明日の会議は十時からです。");
    let russian = content(&sample("russian"));
    assert_eq!((&*russian.envelope.from.name, &*russian.envelope.subject), ("Анна", "Привет из Москвы"));
    assert_eq!(russian.envelope.snippet, "Добрый день! Высылаю договор.");
    let chinese = content(&sample("chinese"));
    assert_eq!((&*chinese.envelope.from.name, &*chinese.envelope.subject), ("王伟", "报价单"));
    assert_eq!(chinese.body.text, "您好，附件是报价单。");
}

#[test]
fn guesses_a_missing_or_wrong_charset() {
    let text = |header: &str, body: &[u8]| content(&[mail(header, "").as_slice(), body].concat()).body.text;
    assert_eq!(text("Subject: x", b"Gr\xfc\xdfe \x80"), "Grüße €");
    assert_eq!(text("Subject: x", "Grüße".as_bytes()), "Grüße");
    assert_eq!(text("Content-Type: text/plain; charset=us-ascii", "Grüße".as_bytes()), "Grüße");
    assert_eq!(text("Content-Type: text/plain; charset=utf-8", b"Gr\xfc\xdfe"), "Grüße");
    assert_eq!(text("Content-Type: text/plain; charset=nonsense-9", b"Gr\xfc\xdfe"), "Grüße");
    assert_eq!(text("Subject: x", b"\x1b$B2q5D\x1b(B"), "会議");
    let page = b"<meta charset=\"windows-1251\"><p>\xcf\xf0\xe8\xe2\xe5\xf2</p>";
    assert_eq!(text("Content-Type: text/html", page), "Привет");
}

#[test]
fn survives_a_broken_header() {
    let read = content(&sample("broken"));
    assert_eq!(read.envelope.from, person("Jörg Müller", "joerg@old.example"));
    assert_eq!(read.envelope.subject, "Grüße aus Köln");
    assert_eq!((read.envelope.date, read.envelope.message_id), (None, None));
    assert_eq!(read.envelope.references, ["a@old.example", "b@old.example"]);
    assert!(read.envelope.to.is_empty());
    assert_eq!(read.body.text, "Schöne Grüße");
    assert_eq!(read.files.len(), 1);

    assert_eq!(content(b"").body.text, "");
    assert_eq!(content(b"just some words").body.text, "just some words");
    assert_eq!(content(b"\r\n\r\nno header").body.text, "no header");
}

#[test]
fn finds_a_sender_whenever_there_is_one() {
    assert_eq!(header("Subject: x").from, Person::default());
    assert_eq!(header("Sender: Robot <robot@x.example>").from, person("Robot", "robot@x.example"));
    assert_eq!(header("Return-Path: <bounce@x.example>").from, person("", "bounce@x.example"));
    assert_eq!(header("From: Only A Name").from, person("Only A Name", ""));
    assert_eq!(header("From: a@x.example, b@x.example\nSender: b@x.example").from.address, "a@x.example");
    assert_eq!(header("From: first@x.example\nFrom: second@x.example").from.address, "first@x.example");
    assert_eq!(header("From: Doe, John <john@x.example>").from, person("Doe, John", "john@x.example"));
    assert_eq!(header("From: x@x.example (Eva)").from, person("Eva", "x@x.example"));
    // The address is not repeated as a name.
    assert_eq!(header("From: \"'eva@x.example'\" <eva@x.example>").from, person("", "eva@x.example"));
}

#[test]
fn a_name_cannot_hide_the_address() {
    let read = content(&sample("spoofed")).envelope;
    assert_eq!(read.from, person("boss@bank.example", "x@evil.example"));
    assert_eq!(read.to, [person("elpmaxe.knab", "mara@studio.example")]);
    assert_eq!(read.reply_to, [person("Bank Service", "collect@evil.example")]);
    assert_eq!(read.subject, "Ihre Bcc: x@evil.example Rechnung");
}

#[test]
fn lists_keep_everybody_once() {
    let read = header("To: \"Roe, Jane\" <jane@x.example>, Doe, John <john@x.example>, Team: a@x.example, b@x.example;, Friends");
    let to = [("Roe, Jane", "jane@x.example"), ("Doe, John", "john@x.example"), ("", "a@x.example"), ("", "b@x.example")];
    let mut to = to.map(|(name, address)| person(name, address)).to_vec();
    to.push(person("Friends", ""));
    assert_eq!(read.to, to);
    assert!(header("To: undisclosed-recipients:;").to.is_empty());
}

#[test]
fn lines_have_no_tricks_in_them() {
    let line = |text| text::line(text, 200);
    assert_eq!(line(" a\r\n\tb\u{0}\u{7}  c "), "a b c");
    assert_eq!(line("\u{202e}gnp.exe\u{202c}\u{2066}x\u{2069}"), "gnp.exex");
    assert_eq!(line("a\u{200b}\u{feff}b\u{ad}"), "ab");
    // Persian needs the joiner inside a word, a family of emoji too.
    assert_eq!(line("می\u{200c}خواهم 👩\u{200d}👧"), "می\u{200c}خواهم 👩\u{200d}👧");
    assert_eq!(line("Sale \u{200c}\u{a0}\u{200c}\u{a0}\u{34f}\u{200c}"), "Sale");
    assert_eq!(text::line("äöü ß", 4), "äöü");
}

#[test]
fn snippet_starts_with_the_message() {
    let of = |name: &str| content(&sample(name)).envelope.snippet;
    assert_eq!(of("gmail-reply"), "Friday works, see you at noon!");
    assert!(of("flowed").starts_with("Sure, the cover is fine."));
    assert!(of("newsletter").starts_with("Drei Romane, die in den Bergen spielen. Neue Bücher im März Liebe Leserin"));
    assert_eq!(of("attached-mail"), "See the mail below.");

    let snippet = |text: &str| content(&mail("Subject: x", text)).envelope.snippet;
    assert_eq!(snippet("View this email in your browser: https://x.example/1\n\n[image: Logo]\n=====\nHello Eva"), "Hello Eva");
    assert_eq!(snippet("Look at this (https://x.example/a) today <https://x.example/b>!"), "Look at this today !");
    assert_eq!(
        snippet(
            "Please unsubscribe me from the course next week, I have to look after the children and will not find the time to read all that you send."
        ),
        "Please unsubscribe me from the course next week, I have to look after the children and will not find the time to read all that you send."
    );
    // Rather a note than nothing.
    assert_eq!(snippet("Unsubscribe"), "Unsubscribe");
    assert_eq!(snippet("> only a quote"), "> only a quote");

    let long = snippet(&"wörter ".repeat(100));
    assert!(long.chars().count() <= 200 && long.chars().count() > 190);
}

#[test]
fn snippet_of_pictures_is_what_they_show() {
    let read = content(&html_mail("<a href='https://x.example/'><img src='https://x.example/1.png' alt='Summer sale'></a>"));
    assert_eq!(read.envelope.snippet, "[Summer sale]");
}

#[test]
fn a_beginning_is_enough_to_see_files() {
    let start = |name: &str, bytes: usize| {
        let raw = sample(name);
        let (header, body) = split(&raw);
        envelope(header, &body[..bytes.min(body.len())])
    };
    // Nothing but the text has arrived in all of these.
    assert!(start("outlook-reply", 400).has_files);
    assert!(start("spoofed", 60).has_files);
    assert!(!start("newsletter", 700).has_files);
    assert!(!start("signed", 80).has_files);
    // Exchange says that nothing is attached.
    let header = b"Content-Type: multipart/mixed; boundary=b\r\nX-MS-Has-Attach:\r\n\r\n";
    assert!(!envelope(header, b"--b\r\n\r\ntext").has_files);

    let related = "Content-Type: multipart/related; boundary=b";
    let html = "--b\r\nContent-Type: text/html\r\n\r\n<img src='cid:a%40x'>\r\n--b\r\nContent-Type: image/png";
    assert!(!envelope(related.as_bytes(), html.as_bytes()).has_files);
    assert!(!envelope(related.as_bytes(), format!("{html}\r\nContent-ID: <a@x>\r\n\r\n").as_bytes()).has_files);
    assert!(envelope(related.as_bytes(), format!("{html}\r\nContent-ID: <b@x>\r\n\r\n").as_bytes()).has_files);
}
