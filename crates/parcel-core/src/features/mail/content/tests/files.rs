use super::*;
use parcel_model::FileKind;

fn names(raw: &[u8]) -> Vec<String> {
    content(raw).files.into_iter().map(|file| file.name).collect()
}

#[test]
fn every_listed_file_can_be_opened() {
    for (name, raw) in samples() {
        for listed in content(&raw).files {
            let file = file(&raw, listed.part).unwrap_or_else(|| panic!("{name}: {listed:?}"));
            assert_eq!((file.name, file.mime, file.bytes.len() as u64), (listed.name, listed.mime, listed.size), "{name}");
        }
    }
    assert_eq!(file(&sample("outlook-reply"), 6).unwrap().bytes[..5], *b"%PDF-");
    assert!(file(&sample("outlook-reply"), 0).is_none());
    assert!(file(&sample("outlook-reply"), 999).is_none());
}

#[test]
fn lists_what_is_a_file_and_nothing_else() {
    // The picture in the text is not a file, the one beside it is.
    assert_eq!(names(&sample("outlook-reply")), ["Angebot März.pdf"]);
    assert_eq!(names(&sample("apple-mail")), ["stand.png", "Besucher – März.csv"]);
    // Neither the other versions of the text nor the same invitation twice.
    assert_eq!(names(&sample("invitation")), ["invite.ics"]);
    assert!(names(&sample("signed")).is_empty());
    // The report repeats what the text says. The mail that came back is worth keeping.
    assert_eq!(names(&sample("bounce")), ["Hello.eml"]);
    assert_eq!(names(&sample("japanese")), ["議事録.txt"]);
}

#[test]
fn an_attached_mail_is_one_file() {
    let raw = sample("attached-mail");
    let read = content(&raw);
    assert_eq!(read.files.len(), 1);
    assert_eq!((&*read.files[0].name, &*read.files[0].mime), ("Prices 3_4_ what now_.eml", "message/rfc822"));
    let inner = content(&file(&raw, read.files[0].part).unwrap().bytes);
    assert_eq!((&*inner.envelope.subject, &*inner.body.text), ("Prices 3/4: what now?", "Old text"));
    assert_eq!(inner.files[0].name, "old.pdf");
}

#[test]
fn names_are_safe_on_every_system() {
    let read = content(&sample("spoofed"));
    let names: Vec<_> = read.files.iter().map(|file| &*file.name).collect();
    assert_eq!(names, ["invoicefdp.exe", "run", "report.docx", "_NUL.txt", "file-6.pdf", "image-7.png"]);
    assert_eq!(read.files[5].kind, FileKind::Image);
    assert!(read.files[2].mime.ends_with("wordprocessingml.document"));

    let named = |header: &str| content(&mail(header, "x")).files.remove(0);
    let long = named(&format!("Content-Type: application/pdf; name=\"{}.pdf\"", "ü".repeat(500))).name;
    assert!(long.len() <= 150 && long.ends_with("ü.pdf"));
    assert_eq!(named("Content-Type: application/pdf; name=Scan").name, "Scan.pdf");
    assert_eq!(named("Content-Type: application/pdf; name=\"a    .pdf   .exe\"").name, "a .pdf .exe");
    assert_eq!(named("Content-Type: application/x-unheard-of").name, "file-0");
    // Drawings can hold scripts, so nobody should take them for a picture.
    assert_eq!(named("Content-Type: image/svg+xml; name=a.svg").kind, FileKind::Document);
}

#[test]
fn a_picture_without_a_place_in_the_text_is_a_file() {
    let related = |html: &str| {
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        let body = format!(
            "--b\r\nContent-Type: text/html\r\n\r\n{html}\r\n\
             --b\r\nContent-Type: image/png; name=one.png\r\nContent-ID: <one@x>\r\nContent-Transfer-Encoding: base64\r\n\r\n{png}\r\n\
             --b\r\nContent-Type: image/png; name=two.png\r\nContent-ID: <two@x>\r\n\r\n<svg onload=alert(1)>\r\n--b--"
        );
        content(&mail("Content-Type: multipart/related; boundary=b", &body))
    };
    let read = related("<img src=\"cid:one@x\"><img src=\"CID:one%40x\">");
    assert_eq!(read.files.len(), 1);
    assert_eq!(read.files[0].name, "two.png");
    assert_eq!(read.body.html.unwrap().matches("src=\"data:image/png;base64,iVBOR").count(), 2);
    // The second only claims to be a picture. Its description stays.
    let read = related("<img src=\"cid:two@x\" alt=\"Chart\">");
    assert_eq!(read.files.len(), 2);
    assert_eq!(read.body.html.as_deref(), Some("<div><img alt=\"Chart\"></div>"));
}

#[test]
fn pictures_in_the_text_have_a_limit() {
    let mut picture = vec![0; 3 * 1024 * 1024];
    picture[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut raw = mail("Content-Type: multipart/related; boundary=b", "--b\r\nContent-Type: text/html\r\n\r\n");
    raw.extend(
        "<img src=cid:0 alt=zero><img src=cid:1 alt=one><img src=cid:2 alt=two><img src=cid:3 alt=three><img src=cid:0>".bytes(),
    );
    for number in 0..4 {
        raw.extend(format!("\r\n--b\r\nContent-Type: image/png; name={number}.png\r\nContent-ID: <{number}>\r\n\r\n").bytes());
        raw.extend(&picture);
    }
    let read = content(&raw);
    let html = read.body.html.unwrap();
    assert_eq!(html.matches("src=\"data:").count(), 3);
    assert!(html.contains("<img alt=\"three\">"));
    assert_eq!(read.files.iter().map(|file| &*file.name).collect::<Vec<_>>(), ["3.png"]);
}
