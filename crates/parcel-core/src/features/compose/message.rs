//! From what the person wrote to a message that every mail program can read. No network, no database.

use lol_html::html_content::ContentType;
use lol_html::{RewriteStrSettings, element, rewrite_str};
use mail_builder::MessageBuilder;
use mail_builder::headers::address::Address;
use mail_builder::headers::message_id::MessageId;
use parcel_model::{Answer, ApiError, ApiResult, Person};

/// A finished mail. All addresses are clean.
#[derive(Debug, Clone, Default)]
pub struct Outgoing {
    pub from: Person,
    pub to: Vec<Person>,
    pub cc: Vec<Person>,
    pub bcc: Vec<Person>,
    pub subject: String,
    pub text: String,
    pub original: Option<Quoted>,
    pub files: Vec<OutgoingFile>,
    /// Without angle brackets, like all of them.
    pub message_id: String,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    /// Milliseconds since 1970.
    pub date: i64,
}

/// The original mail below the text.
#[derive(Debug, Clone)]
pub struct Quoted {
    pub how: Answer,
    pub intro: String,
    pub text: String,
    /// Cleaned HTML, ready to be sent along.
    pub html: Option<String>,
}

#[derive(Debug, Clone)]
pub struct OutgoingFile {
    pub name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

/// Only drafts, the own copy and Microsoft Graph get to see the hidden recipients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bcc {
    Shown,
    Left,
}

pub fn build(mail: &Outgoing, bcc: Bcc) -> ApiResult<Vec<u8>> {
    let mut message = MessageBuilder::new()
        .message_id(mail.message_id.as_str())
        .date(mail.date.div_euclid(1000))
        .from(address(&mail.from))
        .subject(one_line(&mail.subject));
    if !mail.to.is_empty() {
        message = message.to(addresses(&mail.to));
    }
    if !mail.cc.is_empty() {
        message = message.cc(addresses(&mail.cc));
    }
    if !mail.bcc.is_empty() && bcc == Bcc::Shown {
        message = message.bcc(addresses(&mail.bcc));
    }
    if let Some(id) = &mail.in_reply_to {
        message = message.in_reply_to(id.as_str());
    }
    if !mail.references.is_empty() {
        message = message.references(MessageId::new_list(mail.references.iter().map(String::as_str)));
    }
    message = message.text_body(plain(mail)).html_body(html(mail));
    for file in &mail.files {
        let mime = if is_mime(&file.mime) { file.mime.as_str() } else { "application/octet-stream" };
        message = message.attachment(mime, one_line(&file.name), file.bytes.as_slice());
    }
    message.write_to_vec().map_err(ApiError::internal)
}

fn address(person: &Person) -> Address<'_> {
    let name = one_line(&person.name);
    Address::new_address((!name.is_empty()).then_some(name), person.address.as_str())
}

fn addresses(people: &[Person]) -> Address<'_> {
    Address::new_list(people.iter().map(address).collect())
}

fn one_line(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

fn is_mime(text: &str) -> bool {
    let part = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || "!#$&-^_.+".contains(c));
    // A file that calls itself a whole mail would be taken apart on the way.
    text.split_once('/').is_some_and(|(kind, sub)| part(kind) && part(sub) && kind != "multipart" && kind != "message")
}

fn plain(mail: &Outgoing) -> String {
    let mut text = mail.text.trim_end().to_owned();
    if let Some(original) = &mail.original {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(original.intro.trim_end());
        text.push('\n');
        if original.how == Answer::Forward {
            text.push('\n');
            text.push_str(original.text.trim_end());
        } else {
            for line in original.text.trim_end().lines() {
                text.push_str(if line.starts_with('>') || line.is_empty() { ">" } else { "> " });
                text.push_str(line);
                text.push('\n');
            }
        }
    }
    text.push('\n');
    text
}

fn html(mail: &Outgoing) -> String {
    let mut html = format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"></head><body>{}", lines(mail.text.trim_end()));
    if let Some(original) = &mail.original {
        let body = original.html.clone().unwrap_or_else(|| lines(original.text.trim_end()));
        html.push_str("<div><br></div>");
        html.push_str(&lines(original.intro.trim_end()));
        if original.how == Answer::Forward {
            html.push_str(&format!("<div><br></div><div>{body}</div>"));
        } else {
            html.push_str(&format!(
                "<blockquote type=\"cite\" style=\"margin:0 0 0 .8ex;border-inline-start:1px solid #ccc;padding-inline-start:1ex\">{body}</blockquote>"
            ));
        }
    }
    html.push_str("</body></html>");
    html
}

/// One block per line, so that every line finds its own writing direction. Links can be clicked.
fn lines(text: &str) -> String {
    let mut html = String::new();
    for line in text.lines() {
        html.push_str("<div dir=\"auto\">");
        if line.trim().is_empty() {
            html.push_str("<br>");
        } else {
            for span in linkify::LinkFinder::new().spans(line) {
                let shown = escape(span.as_str());
                match span.kind() {
                    Some(linkify::LinkKind::Url) => html.push_str(&format!("<a href=\"{shown}\">{shown}</a>")),
                    Some(linkify::LinkKind::Email) => html.push_str(&format!("<a href=\"mailto:{shown}\">{shown}</a>")),
                    // Several spaces in a row would melt into one.
                    _ => html.push_str(&shown.replace("  ", "&nbsp; ")),
                }
            }
        }
        html.push_str("</div>\n");
    }
    html
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The reader shows pictures from the web only after a click and keeps their address aside. Whoever gets
/// the mail decides that alone, so the address goes back. Pictures inside the HTML stay out: most
/// providers cut them, and then a mail is only large.
pub fn for_sending(html: &str) -> Option<String> {
    let settings = RewriteStrSettings::new()
        .append_element_content_handler(element!("[data-remote-src]", |el| {
            if let Some(address) = el.get_attribute("data-remote-src") {
                el.set_attribute("src", &address)?;
                el.remove_attribute("data-remote-src");
            }
            Ok(())
        }))
        .append_element_content_handler(element!("img[src^='data:']", |el| {
            let words = el.get_attribute("alt").unwrap_or_default();
            // The words come out of the source and are written there as they were.
            el.replace(&words, ContentType::Html);
            Ok(())
        }));
    rewrite_str(html, settings).ok()
}

#[cfg(test)]
mod tests {
    use mail_parser::MessageParser;

    use super::*;

    fn person(name: &str, address: &str) -> Person {
        Person { name: name.into(), address: address.into() }
    }

    fn sample() -> Outgoing {
        Outgoing {
            from: person("Mara Lindhölm, Studio", "mara@studio.example"),
            to: vec![person("Jonas \"Jo\" Weber", "jonas@weber.example"), person("", "info@weber.example")],
            bcc: vec![person("", "secret@studio.example")],
            subject: "Regal – zweite Runde\r\nBcc: evil@example.com".into(),
            text: "Hi Jonas,\n\n.a dot & <b>\n  two spaces https://example.com/?a=1&b=2\n".into(),
            message_id: "one@studio.example".into(),
            date: 1_798_662_437_824,
            ..Outgoing::default()
        }
    }

    #[test]
    fn a_mail_survives_the_way_through_a_parser() {
        let mut mail = sample();
        let file = OutgoingFile {
            name: "Maße 🪵.pdf".into(),
            mime: "application/pdf".into(),
            bytes: (0..=255).cycle().take(5000).collect(),
        };
        mail.files = vec![
            file.clone(),
            OutgoingFile { name: "x.eml".into(), mime: "message/rfc822".into(), bytes: b"Subject: x\n\ny".into() },
        ];
        let raw = build(&mail, Bcc::Left).unwrap();
        assert!(raw.is_ascii(), "every server takes it");
        assert!(raw.split(|byte| *byte == b'\n').all(|line| line.len() < 999 && (line.is_empty() || line.ends_with(b"\r"))));
        assert!(!String::from_utf8_lossy(&raw).to_lowercase().contains("secret"), "nobody learns about hidden recipients");

        let read = MessageParser::default().parse(&raw).unwrap();
        assert_eq!(read.subject(), Some("Regal – zweite Runde Bcc: evil@example.com"));
        assert_eq!(read.message_id(), Some("one@studio.example"));
        assert_eq!(read.date().unwrap().to_timestamp(), 1_798_662_437);
        let from = read.from().unwrap().first().unwrap();
        assert_eq!((from.name(), from.address()), (Some("Mara Lindhölm, Studio"), Some("mara@studio.example")));
        let to: Vec<_> = read.to().unwrap().mailboxes().collect();
        assert_eq!((to[0].name(), to[0].address()), (Some("Jonas \"Jo\" Weber"), Some("jonas@weber.example")));
        assert_eq!((to[1].name(), to[1].address()), (None, Some("info@weber.example")));
        assert_eq!(read.body_text(0).unwrap().trim_end().replace("\r\n", "\n"), mail.text.trim_end());
        let html = read.body_html(0).unwrap();
        assert!(html.contains("&lt;b&gt;") && html.contains("&nbsp; two spaces"), "{html}");
        assert!(html.contains("<a href=\"https://example.com/?a=1&amp;b=2\">"), "{html}");
        let files: Vec<_> = read.attachments().collect();
        assert_eq!(files.len(), 2);
        assert_eq!((files[0].attachment_name(), files[0].decoded().as_ref()), (Some("Maße 🪵.pdf"), file.bytes.as_slice()));
        assert_eq!(files[1].decoded().as_ref(), b"Subject: x\n\ny");
    }

    #[test]
    fn the_own_copy_knows_the_hidden_recipients() {
        let raw = build(&sample(), Bcc::Shown).unwrap();
        let read = MessageParser::default().parse(&raw).unwrap();
        assert_eq!(read.bcc().unwrap().first().unwrap().address(), Some("secret@studio.example"));
    }

    #[test]
    fn an_answer_stays_in_its_thread_and_quotes() {
        let mail = Outgoing {
            in_reply_to: Some("b@x.example".into()),
            references: (0..40).map(|n| format!("reference-number-{n}@x.example")).chain(["b@x.example".into()]).collect(),
            original: Some(Quoted {
                how: Answer::Reply,
                intro: "On 12 January, Jonas wrote:".into(),
                text: "Hello\n> older\n\nBye\n".into(),
                html: Some("<p>Hello</p>".into()),
            }),
            ..sample()
        };
        let raw = build(&mail, Bcc::Left).unwrap();
        let read = MessageParser::default().parse(&raw).unwrap();
        assert_eq!(read.in_reply_to().unwrap().first(), Some("b@x.example"));
        assert_eq!(read.references().unwrap().len(), 41);
        let text = read.body_text(0).unwrap().replace("\r\n", "\n");
        assert!(text.ends_with("b=2\n\nOn 12 January, Jonas wrote:\n> Hello\n>> older\n>\n> Bye\n\n"), "{text:?}");
        let html = read.body_html(0).unwrap();
        assert!(html.contains("<blockquote") && html.contains("<p>Hello</p></blockquote>"));
    }

    #[test]
    fn a_forwarded_mail_is_not_marked_as_a_quote() {
        let original =
            Quoted { how: Answer::Forward, intro: "Forwarded mail\nFrom: Jo".into(), text: "Hello <there>".into(), html: None };
        let mail = Outgoing { text: String::new(), original: Some(original), ..sample() };
        assert_eq!(plain(&mail), "Forwarded mail\nFrom: Jo\n\nHello <there>\n");
        let html = html(&mail);
        assert!(!html.contains("blockquote") && html.contains("Hello &lt;there&gt;"));
    }

    #[test]
    fn pictures_get_their_address_back() {
        let html = r#"<p><img alt="a &lt;b&gt;" src="data:image/png;base64,AAAA"><img data-remote-src="https://x.example/a.png?b&amp;c" width="4"></p>"#;
        assert_eq!(for_sending(html).unwrap(), r#"<p>a &lt;b&gt;<img width="4" src="https://x.example/a.png?b&amp;c"></p>"#);
    }
}
