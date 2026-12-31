//! The mail feature against servers that Dovecot cannot play: Gmail, old ones, and ones that fail.

mod mail_support;
#[path = "mail_support/fake.rs"]
mod server;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use mail_support::{Boxes, Parcel, a_moment, date, number, pace, until};
use parcel_core::Db;
use parcel_core::features::mail::Pace;
use parcel_core::model::{AccountState, ErrorCode, FolderRole, View};
use serde_json::{Value, json};
use server::{Fake, Twist, plain};

const ALL: &str = "[Gmail]/All Mail";
const TRASH: &str = "[Gmail]/Trash";
const SENT: &str = "[Gmail]/Sent Mail";

async fn gmail() -> Fake {
    let folders = [
        ("INBOX", "\\HasNoChildren"),
        ("[Gmail]", "\\HasChildren \\Noselect"),
        (ALL, "\\All \\HasNoChildren"),
        ("[Gmail]/Drafts", "\\Drafts \\HasNoChildren"),
        ("[Gmail]/Important", "\\Important \\HasNoChildren"),
        (SENT, "\\HasNoChildren \\Sent"),
        ("[Gmail]/Spam", "\\HasNoChildren \\Junk"),
        ("[Gmail]/Starred", "\\Flagged \\HasNoChildren"),
        (TRASH, "\\HasNoChildren \\Trash"),
        ("Archive", "\\HasNoChildren"),
    ];
    Fake::start("IDLE MOVE UIDPLUS X-GM-EXT-1 ID", &folders).await
}

async fn rows(parcel: &Parcel) -> i64 {
    parcel.db.run(|tx| tx.query_row("SELECT count(*) FROM mails", [], |row| row.get(0))).await.unwrap()
}

#[tokio::test]
async fn gmail_shows_every_mail_once() {
    let fake = gmail().await;
    {
        let mut world = fake.world();
        world.put("INBOX", 0..3, "");
        world.put(ALL, 3..6, "\\Seen");
        world.put(SENT, [10], "\\Seen");
        world.put("[Gmail]/Spam", [20], "");
        world.put(TRASH, [30], "\\Seen");
        for (letter, folder) in [(1, "[Gmail]/Important"), (4, "[Gmail]/Starred"), (3, "Archive")] {
            let uid = world.uid(ALL, letter);
            world.copy(ALL, uid, folder);
        }
    }
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, [2, 1, 0]);
    assert_eq!(parcel.letters(View::Archive).await, [5, 4, 3], "all other mail is the archive");
    assert_eq!(parcel.letters(View::Sent).await, [10]);
    assert_eq!(parcel.letters(View::Spam).await, [20]);
    assert_eq!(parcel.letters(View::Bin).await, [30]);
    assert_eq!(rows(&parcel).await, 9);

    // Into the archive and back.
    let id = parcel.id(View::Inbox, 1).await;
    parcel.move_to(id, "archive").await;
    parcel.settled().await;
    assert_eq!(fake.world().letters("INBOX"), [0, 2]);
    assert!(fake.world().letters(ALL).contains(&1));
    assert_eq!(parcel.id(View::Archive, 1).await, id);
    parcel.move_to(id, "inbox").await;
    parcel.settled().await;
    assert_eq!(fake.world().letters("INBOX"), [0, 2, 1]);
    assert_eq!(parcel.id(View::Inbox, 1).await, id);

    // Deleted from the inbox and from the archive. At Gmail that is the only way to get rid of a mail.
    let both = [parcel.id(View::Inbox, 2).await, parcel.id(View::Archive, 5).await];
    parcel.call("move", json!({ "ids": both, "to": "bin" })).await.unwrap();
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Bin).await, [30, 5, 2]);
    assert!(!fake.world().letters(ALL).iter().any(|letter| [2, 5].contains(letter)));
    parcel.call("erase", json!({ "ids": [both[0]] })).await.unwrap();
    parcel.settled().await;
    assert_eq!(fake.world().letters(TRASH), [30, 5]);
    parcel.move_to(both[1], "archive").await;
    parcel.settled().await;
    assert_eq!(parcel.id(View::Archive, 5).await, both[1]);
    assert_eq!(fake.world().letters(TRASH), [30]);

    // Another program archives a mail and takes one out of the archive. New mail comes in between.
    let (zero, four) = (parcel.id(View::Inbox, 0).await, parcel.id(View::Archive, 4).await);
    fake.change(|world| {
        world.remove("INBOX", 0);
        let uid = world.uid(ALL, 4);
        world.copy(ALL, uid, "INBOX");
        world.put("INBOX", [40], "");
    });
    parcel.shows(View::Inbox, &[40, 4, 1]).await;
    parcel.shows(View::Archive, &[5, 3, 0]).await;
    assert_eq!((parcel.id(View::Archive, 0).await, parcel.id(View::Inbox, 4).await), (zero, four));
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    let new = parcel.id(View::Inbox, 40).await;
    assert_eq!(parcel.announced(1).await, [new], "one mail, one message");
    assert_eq!(parcel.letters(View::Archive).await, [5, 3, 0]);
    assert_eq!(rows(&parcel).await, 9);
    let world = fake.world();
    assert_eq!(world.commands("STORE") + world.commands("EXPUNGE"), 0);
}

/// Somebody writes to themselves, so the mail is in the inbox and in sent mail.
async fn own_note() -> (Fake, Parcel) {
    let fake = gmail().await;
    {
        let mut world = fake.world();
        world.put("INBOX", [0, 1, 2, 5], "\\Seen");
        let uid = world.uid("INBOX", 5);
        world.copy("INBOX", uid, SENT);
    }
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    parcel.settled().await;
    assert_eq!((parcel.letters(View::Inbox).await, parcel.letters(View::Sent).await), (vec![5, 2, 1, 0], vec![5]));
    (fake, parcel)
}

#[tokio::test]
async fn a_note_to_oneself_shows_once_in_the_inbox() {
    let (fake, parcel) = own_note().await;
    fake.world().remove(SENT, 5);
    parcel.call("refresh", json!({})).await.unwrap();
    // The lost row is still there when everything gets new numbers.
    until("the copy is gone", async || parcel.letters(View::Sent).await.is_empty()).await;
    fake.count_anew(ALL);
    for _ in 0..3 {
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
    }
    assert_eq!((parcel.letters(View::Inbox).await, parcel.letters(View::Archive).await), (vec![5, 2, 1, 0], vec![]));
}

#[tokio::test]
async fn a_note_to_oneself_stays_in_sent_mail() {
    let (fake, parcel) = own_note().await;
    let id = parcel.id(View::Inbox, 5).await;
    parcel.move_to(id, "archive").await;
    parcel.settled().await;
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    assert_eq!((parcel.letters(View::Inbox).await, parcel.letters(View::Sent).await), (vec![2, 1, 0], vec![5]));
    assert_eq!(fake.world().letters("INBOX"), [0, 1, 2]);
    assert_eq!(fake.world().letters(SENT), [5]);
    parcel.move_to(id, "inbox").await;
    parcel.settled().await;
    assert_eq!((parcel.letters(View::Inbox).await, parcel.letters(View::Sent).await), (vec![5, 2, 1, 0], vec![5]));
    assert_eq!(fake.world().letters(SENT), [5]);
}

#[tokio::test]
async fn gmail_keeps_what_it_sends() {
    let fake = gmail().await;
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let raw =
        |id: &str| format!("Message-ID: <{id}@x.example>\r\nFrom: ana@x.example\r\nSubject: {id}\r\n\r\nHello\r\n").into_bytes();

    let sent = parcel.mail.store(&"ana".into(), FolderRole::Sent, raw("one"), None).await.unwrap();
    // While Parcel waits, the copy from Gmail turns up.
    a_moment_of(100).await;
    fake.change(|world| {
        world.put_mail(SENT, 7, raw("one"), "\\Seen");
    });
    parcel.settled().await;
    assert_eq!(parcel.list(View::Sent).await.iter().map(|row| row.id).collect::<Vec<_>>(), [sent]);
    assert_eq!(fake.world().commands("APPEND"), 0);
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    assert_eq!((parcel.list(View::Sent).await.len(), parcel.list(View::Archive).await.len()), (1, 0));

    // This one was sent through another server. Nobody else puts it there.
    parcel.mail.store(&"ana".into(), FolderRole::Sent, raw("two"), None).await.unwrap();
    parcel.settled().await;
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    assert_eq!(fake.world().commands("APPEND"), 1);
    assert_eq!(fake.world().folder(SENT).mails.len(), 2);
    assert_eq!((parcel.list(View::Sent).await.len(), parcel.list(View::Archive).await.len()), (2, 0));
}

#[tokio::test]
async fn gmail_gets_a_draft_once() {
    for lose in [false, true] {
        let fake = gmail().await;
        let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
        parcel.settled().await;
        // The draft is there, but the question for its id does not get through.
        let mut left = 3;
        fake.script(move |command| {
            let hit = left > 0 && command.ends_with("(UID X-GM-MSGID)") && !command.contains('*');
            left -= i32::from(hit);
            match hit {
                true if lose => Twist::Lose,
                true => Twist::No("[UNAVAILABLE] Temporary System Error"),
                false => Twist::Normal,
            }
        });
        let raw = b"From: ana@x.example\r\nSubject: Plans\r\n\r\nHello\r\n".to_vec();
        parcel.mail.store(&"ana".into(), FolderRole::Drafts, raw, None).await.unwrap();
        parcel.settled().await;
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
        assert_eq!(fake.world().folder("[Gmail]/Drafts").mails.len(), 1);
        assert_eq!((parcel.list(View::Drafts).await.len(), parcel.list(View::Archive).await.len()), (1, 0));
    }
}

async fn a_moment_of(millis: u64) {
    tokio::time::sleep(Duration::from_millis(millis)).await;
}

#[tokio::test]
async fn an_old_server_without_move() {
    let fake = plain("IDLE").await;
    fake.world().put("INBOX", 0..4, "");
    // Another program marked it. It must not go because Parcel moves something else.
    fake.world().put("INBOX", [9], "\\Deleted");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Arc::new(Parcel::open(&boxes).await);
    parcel.settled().await;
    let id = parcel.id(View::Inbox, 1).await;

    // Nobody ever sees a mail twice or not at all, however the server does it.
    let over = Arc::new(AtomicBool::new(false));
    let watcher = tokio::spawn({
        let (parcel, over) = (parcel.clone(), over.clone());
        async move {
            let mut looks = 0;
            while !over.load(Ordering::Relaxed) {
                let shown = parcel.db.run(|tx| {
                    tx.prepare("SELECT date FROM mails WHERE role IS NOT NULL ORDER BY date")?
                        .query_map([], |row| row.get::<_, i64>(0))?
                        .collect::<Result<Vec<_>, _>>()
                });
                let shown = shown.await.unwrap();
                let once = shown.windows(2).all(|two| two[0] < two[1]);
                assert!(once && shown.len() == 4, "{} mails show, some twice: {}", shown.len(), !once);
                looks += 1;
                tokio::task::yield_now().await;
            }
            looks
        }
    });
    for to in ["archive", "inbox", "bin"] {
        parcel.move_to(id, to).await;
        parcel.settled().await;
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
    }
    over.store(true, Ordering::Relaxed);
    assert!(watcher.await.unwrap() > 20);
    assert_eq!(parcel.letters(View::Inbox).await, [3, 2, 0]);
    assert_eq!(parcel.id(View::Bin, 1).await, id);
    let world = fake.world();
    assert_eq!(world.commands("EXPUNGE"), 0, "a plain EXPUNGE would hit the mail of others");
    assert_eq!(world.letters("Trash"), [1]);
    assert_eq!(world.flags_of("Archive", 1), "\\Deleted", "all that can be done without UIDPLUS");
    assert!(world.letters("INBOX").contains(&9));
}

#[tokio::test]
async fn copies_are_cleaned_up_one_by_one() {
    let fake = plain("IDLE UIDPLUS").await;
    fake.world().put("INBOX", 0..4, "");
    fake.world().put("INBOX", [9], "\\Deleted");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let ids: Vec<i64> = parcel.list(View::Inbox).await.iter().map(|row| row.id).collect();
    parcel.call("move", json!({ "ids": ids, "to": "bin" })).await.unwrap();
    parcel.settled().await;
    parcel.call("erase", json!({ "ids": [ids[0]] })).await.unwrap();
    parcel.settled().await;
    assert_eq!(parcel.list(View::Bin).await.iter().map(|row| row.id).collect::<Vec<_>>(), ids[1..]);
    assert!(parcel.list(View::Inbox).await.is_empty());
    assert_eq!(fake.world().letters("INBOX"), [9]);
    assert_eq!(fake.world().letters("Trash"), [0, 1, 2]);
    assert_eq!(fake.world().commands("UID COPY"), 1, "one command for all of them");
}

#[tokio::test]
async fn the_connection_breaks_in_the_middle_of_a_download() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..700, "\\Seen");
    let tries = Arc::new(AtomicUsize::new(0));
    let count = tries.clone();
    // Every third answer with mail in it ends somewhere, also in the middle of a header.
    fake.script(move |command| match command {
        _ if !command.contains("BODY") && !command.contains(":* (UID)") => Twist::Normal,
        _ => match count.fetch_add(1, Ordering::Relaxed) {
            round if round % 3 == 1 => Twist::Half(700 * round),
            _ => Twist::Normal,
        },
    });
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    assert!(tries.load(Ordering::Relaxed) > 6);
    assert_eq!(parcel.letters(View::Inbox).await, (0..700).rev().collect::<Vec<_>>());
    assert!(parcel.arrived().is_empty());
}

/// A page as many services send it: 20 KB of styles, then the code.
fn page_with_code(number: i64, from: &str) -> Vec<u8> {
    let styles = ".box { color: #222222; width: 600px }\r\n".repeat(20 * 1024 / 39);
    let text = "<p>Your verification code is</p><h1>482 913</h1><p>It is valid for 10 minutes.</p>";
    format!(
        "Date: {}\r\nMessage-ID: <{number}@y.example>\r\nFrom: {from}\r\nTo: bea@y.example\r\nSubject: Sign in\r\n\
         MIME-Version: 1.0\r\nContent-Type: text/html; charset=utf-8\r\n\r\n\
         <html><head><style>{styles}</style></head><body>{text}</body></html>\r\n",
        date(number).replace('-', " ")
    )
    .into_bytes()
}

#[tokio::test]
async fn codes_are_kept_with_their_mail() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    {
        let mut world = fake.world();
        world.put_mail("INBOX", 1, page_with_code(1, "shop@y.example"), "");
        world.put_mail("Sent", 2, page_with_code(2, "ana@x.example"), "\\Seen");
    }
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    assert_eq!(parcel.row(View::Inbox, 1).await.code, None, "only the first 8 KB of older mail are here");

    // New mail has its code at once.
    fake.change(|world| {
        world.put_mail("INBOX", 3, page_with_code(3, "shop@y.example"), "");
        world.put("INBOX", [4], "");
    });
    parcel.shows(View::Inbox, &[4, 3, 1]).await;
    parcel.settled().await;
    assert_eq!(parcel.row(View::Inbox, 3).await.code.as_deref(), Some("482913"));
    assert_eq!(parcel.row(View::Inbox, 4).await.code, None);
    assert!(fake.world().log.iter().any(|command| command.contains("BODY.PEEK[TEXT]<0.65536>")));

    // Opening a mail reads all of it. The lists know the code from then on.
    let id = parcel.id(View::Inbox, 1).await;
    let mail = parcel.call("get", json!({ "id": id })).await.unwrap();
    assert_eq!(mail["code"], "482913");
    assert_eq!(parcel.row(View::Inbox, 1).await.code.as_deref(), Some("482913"));

    // Nobody types in what they sent to others.
    let id = parcel.id(View::Sent, 2).await;
    let mail = parcel.call("get", json!({ "id": id })).await.unwrap();
    assert_eq!(mail.get("code"), None);
    assert_eq!(parcel.row(View::Sent, 2).await.code, None);
    let written = page_with_code(5, "ana@x.example");
    parcel.mail.store(&"ana".to_owned(), FolderRole::Sent, written, None).await.unwrap();
    assert_eq!(parcel.row(View::Sent, 5).await.code, None);

    // The code outlives a restart.
    let parcel = Parcel::with(&boxes, parcel.close().await, pace()).await;
    assert_eq!(parcel.row(View::Inbox, 3).await.code.as_deref(), Some("482913"));
}

#[tokio::test]
async fn new_mail_does_not_wait_long_for_its_codes() {
    let asks_for_more = |command: &str| command.contains("<0.65536>");
    for haste in [Duration::from_secs(60), Duration::ZERO] {
        let fake = plain("IDLE MOVE UIDPLUS").await;
        fake.world().put("INBOX", [0], "\\Seen");
        let boxes = Boxes::new(&[("ana", fake.port)]);
        let parcel = Parcel::with(&boxes, Db::in_memory().unwrap(), Pace { haste, ..pace() }).await;
        parcel.settled().await;

        // The line breaks after the first long mails. What was here by then stays, and nothing is announced twice.
        let mut asked = 0;
        fake.script(move |command| {
            asked += usize::from(asks_for_more(command));
            if asks_for_more(command) && asked == 3 { Twist::Lose } else { Twist::Normal }
        });
        fake.change(|world| {
            for number in 1..20 {
                world.put_mail("INBOX", number, page_with_code(number, "shop@y.example"), "");
            }
            world.put("INBOX", [20], "");
        });
        parcel.shows(View::Inbox, &(0..21).rev().collect::<Vec<_>>()).await;
        parcel.settled().await;
        assert_eq!(parcel.announced(20).await.len(), 20);
        let code = parcel.row(View::Inbox, 1).await.code;
        let groups = fake.world().log.iter().filter(|command| asks_for_more(command)).count();
        if haste.is_zero() {
            assert_eq!((code, groups), (None, 0), "a slow line brings the mail first");
        } else {
            assert_eq!(code.as_deref(), Some("482913"));
            // One, two, and four that get lost. Then from the start with the sixteen that are missing.
            assert_eq!(groups, 3 + 5);
        }
    }
}

#[tokio::test]
async fn a_refused_sign_in_is_not_repeated() {
    let fake = plain("IDLE").await;
    fake.world().put("INBOX", [0], "");
    fake.world().password_works = false;
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    until("the refusal", async || boxes.state("ana") == Some(AccountState::SignInNeeded)).await;
    a_moment().await;
    let refused = parcel.call("refresh", json!({})).await.unwrap_err();
    assert_eq!(refused.code, ErrorCode::SignInFailed);
    assert_eq!(fake.world().sign_ins, 1, "more tries could lock the mailbox");

    fake.world().password_works = true;
    boxes.renew("ana");
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, [0]);
}

#[tokio::test]
async fn a_refused_change_is_taken_back() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..5, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let ids: Vec<i64> = parcel.list(View::Inbox).await.iter().rev().map(|row| row.id).collect();
    let bad = fake.world().uid("INBOX", 2);
    // The server does not like one of them, and refuses every group that it is in.
    fake.script(move |command| {
        let set =
            command.strip_prefix("UID MOVE ").or(command.strip_prefix("UID STORE ")).and_then(|rest| rest.split(' ').next());
        let hit = set.is_some_and(|set| {
            set.split(',').any(|range| {
                let (from, to) = range.split_once(':').unwrap_or((range, range));
                (from.parse::<u32>().unwrap()..=to.parse().unwrap()).contains(&bad)
            })
        });
        if hit { Twist::Refuse } else { Twist::Normal }
    });
    parcel.call("mark", json!({ "ids": [ids[2]], "starred": true })).await.unwrap();
    assert!(parcel.row(View::Inbox, 2).await.starred);
    until("the star goes", async || !parcel.row(View::Inbox, 2).await.starred).await;
    parcel.call("move", json!({ "ids": ids, "to": "bin" })).await.unwrap();
    assert!(parcel.list(View::Inbox).await.is_empty());
    parcel.shows(View::Inbox, &[2]).await;
    parcel.settled().await;
    assert_eq!(fake.world().letters("INBOX"), [2]);
    assert_eq!(parcel.letters(View::Bin).await, [4, 3, 1, 0], "the others are not held up");
    assert_eq!(boxes.state("ana"), Some(AccountState::Ready));
    until("the word about both", async || parcel.refused().len() >= 2).await;
    assert_eq!(parcel.refused(), [ids[2], ids[2]], "the person hears about the star and about the move");
}

#[tokio::test]
async fn undo_while_the_server_is_at_it() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..3, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let id = parcel.id(View::Inbox, 1).await;
    fake.script(|command| if command.starts_with("UID MOVE") { Twist::Wait(Duration::from_millis(250)) } else { Twist::Normal });
    parcel.move_to(id, "bin").await;
    until("the command", async || fake.world().commands("UID MOVE") == 1).await;
    parcel.move_to(id, "inbox").await;
    parcel.call("mark", json!({ "ids": [id], "unread": false })).await.unwrap();
    assert_eq!(parcel.letters(View::Inbox).await, [2, 1, 0]);
    parcel.settled().await;
    assert_eq!(parcel.id(View::Inbox, 1).await, id);
    assert_eq!(fake.world().letters("INBOX"), [0, 2, 1]);
    assert_eq!(fake.world().flags_of("INBOX", 1), "\\Seen");
    assert!(parcel.list(View::Bin).await.is_empty() && fake.world().letters("Trash").is_empty());
}

#[tokio::test]
async fn nobody_knows_whether_it_worked() {
    for (abilities, verb) in [("IDLE MOVE UIDPLUS", "UID MOVE"), ("IDLE UIDPLUS", "UID COPY")] {
        for twist in [|| Twist::Lose, || Twist::LoseAnswer] {
            let fake = plain(abilities).await;
            fake.world().put("INBOX", 0..3, "");
            let boxes = Boxes::new(&[("ana", fake.port)]);
            let parcel = Parcel::open(&boxes).await;
            parcel.settled().await;
            let id = parcel.id(View::Inbox, 1).await;
            let mut first = true;
            fake.script(
                move |command| {
                    if command.starts_with(verb) && std::mem::take(&mut first) { twist() } else { Twist::Normal }
                },
            );
            parcel.move_to(id, "archive").await;
            until("the second try", async || fake.world().sign_ins > 3).await;
            parcel.settled().await;
            assert_eq!(fake.world().letters("Archive"), [1], "{verb}: one copy and no more");
            assert_eq!(fake.world().letters("INBOX"), [0, 2]);
            assert_eq!(parcel.id(View::Archive, 1).await, id);
            assert_eq!(rows(&parcel).await, 3);
        }
    }
}

#[tokio::test]
async fn a_similar_message_id_is_another_mail() {
    let fake = plain("IDLE UIDPLUS").await;
    fake.world().put("INBOX", 0..3, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let id = parcel.id(View::Inbox, 1).await;
    let door = lose_the_answer(&fake, "UID COPY", false);
    parcel.move_to(id, "archive").await;
    until("trouble", async || boxes.state("ana") == Some(AccountState::Offline)).await;
    // Its Message-ID ends like the one of the mail that is on its way.
    fake.world().put("Archive", [11], "\\Seen");
    door.store(true, Ordering::Relaxed);
    parcel.settled().await;
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    assert_eq!(fake.world().letters("Archive"), [11, 1]);
    assert_eq!(parcel.letters(View::Archive).await, [11, 1]);
}

/// The answer to the next command like this is lost, and with it the connection. It stays away until somebody opens the door.
fn lose_the_answer(fake: &Fake, start: &'static str, carried_out: bool) -> Arc<AtomicBool> {
    let door = Arc::new(AtomicBool::new(false));
    let (open, mut lost) = (door.clone(), false);
    fake.script(move |command| match () {
        () if lost && !open.load(Ordering::Relaxed) => Twist::Lose,
        () if !lost && command.starts_with(start) => {
            lost = true;
            if carried_out { Twist::LoseAnswer } else { Twist::Lose }
        }
        () => Twist::Normal,
    });
    door
}

#[tokio::test]
async fn what_a_person_took_back_stays_taken_back() {
    for (gmail_like, to, carried_out, read) in [
        (false, "bin", true, false),
        (false, "bin", false, false),
        (false, "archive", true, true),
        (true, "bin", true, false),
        (true, "archive", true, true),
    ] {
        let case = format!("gmail {gmail_like}, to {to}, carried out {carried_out}, read {read}");
        let fake = if gmail_like { gmail().await } else { plain("IDLE MOVE UIDPLUS").await };
        fake.world().put("INBOX", 0..3, "");
        let boxes = Boxes::new(&[("ana", fake.port)]);
        let parcel = Parcel::open(&boxes).await;
        parcel.settled().await;
        let id = parcel.id(View::Inbox, 1).await;
        let door = lose_the_answer(&fake, "UID MOVE", carried_out);
        parcel.move_to(id, to).await;
        until("trouble", async || boxes.state("ana") == Some(AccountState::Offline)).await;
        assert_eq!(fake.world().letters("INBOX") == [0, 2], carried_out, "{case}");
        parcel.move_to(id, "inbox").await;
        if read {
            parcel.call("mark", json!({ "ids": [id], "unread": false })).await.unwrap();
        }
        door.store(true, Ordering::Relaxed);
        parcel.settled().await;
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
        assert_eq!(parcel.id(View::Inbox, 1).await, id, "{case}");
        assert_eq!(parcel.letters(View::Inbox).await, [2, 1, 0], "{case}");
        let world = fake.world();
        let mut there = world.letters("INBOX");
        there.sort_unstable();
        assert_eq!(there, [0, 1, 2], "{case}");
        assert_eq!(world.flags_of("INBOX", 1).contains("Seen"), read, "{case}");
        assert!(world.letters(if gmail_like { TRASH } else { "Trash" }).is_empty(), "{case}");
    }
}

#[tokio::test]
async fn the_last_wish_counts_after_a_lost_answer() {
    for gmail_like in [false, true] {
        let fake = if gmail_like { gmail().await } else { plain("IDLE MOVE UIDPLUS").await };
        fake.world().put("INBOX", 0..3, "");
        let boxes = Boxes::new(&[("ana", fake.port)]);
        let parcel = Parcel::open(&boxes).await;
        parcel.settled().await;
        let id = parcel.id(View::Inbox, 1).await;
        let door = lose_the_answer(&fake, "UID MOVE", true);
        parcel.move_to(id, "archive").await;
        until("trouble", async || boxes.state("ana") == Some(AccountState::Offline)).await;
        parcel.move_to(id, "bin").await;
        door.store(true, Ordering::Relaxed);
        parcel.settled().await;
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
        assert_eq!(parcel.id(View::Bin, 1).await, id, "gmail {gmail_like}");
        assert_eq!((parcel.letters(View::Inbox).await, parcel.letters(View::Archive).await), (vec![2, 0], vec![]));
        assert_eq!(fake.world().letters(if gmail_like { TRASH } else { "Trash" }), [1], "gmail {gmail_like}");
    }
}

#[tokio::test]
async fn a_mark_that_was_taken_back_stays_taken_back() {
    for carried_out in [true, false] {
        let fake = plain("IDLE MOVE UIDPLUS").await;
        fake.world().put("INBOX", 0..3, "");
        let boxes = Boxes::new(&[("ana", fake.port)]);
        let parcel = Parcel::open(&boxes).await;
        parcel.settled().await;
        let id = parcel.id(View::Inbox, 1).await;
        let door = lose_the_answer(&fake, "UID STORE", carried_out);
        parcel.call("mark", json!({ "ids": [id], "unread": false })).await.unwrap();
        until("trouble", async || boxes.state("ana") == Some(AccountState::Offline)).await;
        parcel.call("mark", json!({ "ids": [id], "unread": true })).await.unwrap();
        door.store(true, Ordering::Relaxed);
        parcel.settled().await;
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
        assert!(parcel.row(View::Inbox, 1).await.unread, "{carried_out}");
        assert_eq!(fake.world().flags_of("INBOX", 1), "", "{carried_out}");
    }
}

/// Reads or archives a mail here while the connection breaks. Then somebody moves it on another device.
#[tokio::test]
async fn a_lost_answer_undoes_nothing_from_another_device() {
    for (gmail_like, command, carried_out, there) in [
        (false, "UID STORE", true, "Archive"),
        (false, "UID STORE", false, "Archive"),
        (false, "UID STORE", false, "Trash"),
        (true, "UID STORE", true, "Archive"),
        (false, "UID MOVE", true, "Trash"),
        (false, "UID MOVE", false, "Trash"),
    ] {
        let case = format!("gmail {gmail_like}, {command}, carried out {carried_out}, to {there}");
        let fake = if gmail_like { gmail().await } else { plain("IDLE MOVE UIDPLUS").await };
        fake.world().put("INBOX", 0..3, "");
        let boxes = Boxes::new(&[("ana", fake.port)]);
        let parcel = Parcel::open(&boxes).await;
        parcel.settled().await;
        let id = parcel.id(View::Inbox, 1).await;
        let door = lose_the_answer(&fake, command, carried_out);
        let moves = command == "UID MOVE";
        if moves {
            parcel.move_to(id, "archive").await;
        } else {
            parcel.call("mark", json!({ "ids": [id], "unread": false })).await.unwrap();
        }
        until("trouble", async || boxes.state("ana") == Some(AccountState::Offline)).await;
        match gmail_like {
            true => fake.world().remove("INBOX", 1),
            false => fake.world().shift(if moves && carried_out { "Archive" } else { "INBOX" }, 1, there),
        }
        door.store(true, Ordering::Relaxed);
        parcel.settled().await;
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
        let view = if there == "Trash" { View::Bin } else { View::Archive };
        assert_eq!(parcel.letters(view).await, [1], "{case}");
        assert_eq!(parcel.letters(View::Inbox).await, [2, 0], "{case}");
        assert_eq!(fake.world().letters("INBOX"), [0, 2], "{case}");
        assert!(gmail_like || fake.world().letters(there) == [1], "{case}");
    }
}

/// Marks a mail here while the connection breaks. Then it gets another mark on another device.
#[tokio::test]
async fn a_lost_answer_keeps_the_marks_of_another_device() {
    let (read, star) = (json!({ "unread": false }), json!({ "starred": true }));
    let (unread, no_star) = (json!({ "unread": true }), json!({ "starred": false }));
    for (mine, back, carried_out, theirs, wanted) in [
        (&star, None, false, "\\Seen", "\\Flagged \\Seen"),
        (&read, None, false, "\\Flagged", "\\Flagged \\Seen"),
        (&read, None, false, "\\Answered", "\\Answered \\Seen"),
        // Taken back here before the connection is there again.
        (&read, Some(&unread), false, "\\Flagged", "\\Flagged"),
        (&read, Some(&unread), true, "\\Flagged \\Seen", "\\Flagged"),
        (&star, Some(&no_star), true, "\\Flagged \\Seen", "\\Seen"),
    ] {
        let case = format!("{mine}, back {back:?}, there {theirs}");
        let fake = plain("IDLE MOVE UIDPLUS").await;
        fake.world().put("INBOX", 0..3, "");
        let boxes = Boxes::new(&[("ana", fake.port)]);
        let parcel = Parcel::open(&boxes).await;
        parcel.settled().await;
        let id = parcel.id(View::Inbox, 1).await;
        let door = lose_the_answer(&fake, "UID STORE", carried_out);
        let mark = async |change: &Value| {
            let mut params = change.clone();
            params["ids"] = json!([id]);
            parcel.call("mark", params).await.unwrap();
        };
        mark(mine).await;
        until("trouble", async || boxes.state("ana") == Some(AccountState::Offline)).await;
        if let Some(back) = back {
            mark(back).await;
        }
        fake.world().set_flags("INBOX", 1, theirs);
        door.store(true, Ordering::Relaxed);
        parcel.settled().await;
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
        assert_eq!(fake.world().flags_of("INBOX", 1), wanted, "{case}");
        let row = parcel.row(View::Inbox, 1).await;
        assert_eq!((!row.unread, row.starred), (wanted.contains("Seen"), wanted.contains("Flagged")), "{case}");
    }
}

/// A mark was taken back and the mail moved on, all before the connection is there again.
#[tokio::test]
async fn a_mark_that_was_taken_back_stays_so_in_the_next_folder() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..3, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let id = parcel.id(View::Inbox, 1).await;
    let door = lose_the_answer(&fake, "UID STORE", true);
    parcel.call("mark", json!({ "ids": [id], "unread": false })).await.unwrap();
    until("trouble", async || boxes.state("ana") == Some(AccountState::Offline)).await;
    parcel.call("mark", json!({ "ids": [id], "unread": true })).await.unwrap();
    parcel.move_to(id, "archive").await;
    door.store(true, Ordering::Relaxed);
    parcel.settled().await;
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    assert!(parcel.row(View::Archive, 1).await.unread);
    assert_eq!(fake.world().letters("Archive"), [1]);
    assert_eq!(fake.world().flags_of("Archive", 1), "");
}

#[tokio::test]
async fn a_deleted_copy_is_not_taken_for_the_mail() {
    let fake = plain("IDLE").await;
    fake.world().put("Archive", 0..3, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let id = parcel.id(View::Archive, 1).await;
    parcel.move_to(id, "inbox").await;
    parcel.settled().await;
    // Without UIDPLUS the old copy stays in the archive, marked as deleted.
    assert_eq!(fake.world().letters("Archive"), [0, 1, 2]);
    let mut first = true;
    fake.script(
        move |command| {
            if command.starts_with("UID COPY") && std::mem::take(&mut first) { Twist::Lose } else { Twist::Normal }
        },
    );
    parcel.move_to(id, "archive").await;
    until("the copy", async || fake.world().letters("Archive") == [0, 1, 2, 1]).await;
    parcel.settled().await;
    assert_eq!(
        parcel.list(View::Archive).await.iter().map(|row| (number(row), row.id == id)).collect::<Vec<_>>(),
        [(2, false), (1, true), (0, false)]
    );
    assert_eq!(fake.world().alive("Archive").len(), 3);
    assert!(parcel.list(View::Inbox).await.is_empty());
}

#[tokio::test]
async fn an_upload_that_breaks_is_not_repeated_blindly() {
    let fake = plain("IDLE MOVE").await;
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let mut first = true;
    fake.script(
        move |command| {
            if command.starts_with("APPEND") && std::mem::take(&mut first) { Twist::LoseAnswer } else { Twist::Normal }
        },
    );
    let raw = b"From: ana@x.example\r\nSubject: Plans\r\n\r\nHello\r\n".to_vec();
    let id = parcel.mail.store(&"ana".into(), FolderRole::Drafts, raw, None).await.unwrap();
    parcel.settled().await;
    assert_eq!(fake.world().commands("APPEND"), 1);
    assert_eq!(fake.world().folder("Drafts").mails.len(), 1);
    assert_eq!(parcel.list(View::Drafts).await.iter().map(|row| row.id).collect::<Vec<_>>(), [id]);
}

#[tokio::test]
async fn a_server_that_cannot_tell_is_asked() {
    let fake = plain("UIDPLUS MOVE").await;
    fake.world().put("INBOX", 0..3, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let pace = parcel_core::features::mail::Pace { poll: Duration::from_millis(100), ..pace() };
    let parcel = Parcel::with(&boxes, Db::in_memory().unwrap(), pace).await;
    parcel.settled().await;
    fake.change(|world| {
        world.put("INBOX", [3], "");
        world.set_flags("INBOX", 0, "\\Seen \\Flagged");
        world.remove("INBOX", 1);
    });
    parcel.shows(View::Inbox, &[3, 2, 0]).await;
    until("the flags", async || {
        let row = parcel.row(View::Inbox, 0).await;
        row.starred && !row.unread
    })
    .await;
    assert_eq!(parcel.announced(1).await.len(), 1);
    assert_eq!(fake.world().commands("IDLE"), 0);
}

#[tokio::test]
async fn half_answers_delete_nothing() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..5, "");
    fake.world().put("Archive", 10..12, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let ids: Vec<i64> = parcel.list(View::Inbox).await.iter().map(|row| row.id).collect();

    // One mail is really gone, but the server does not answer the question which one.
    let silent = Arc::new(AtomicBool::new(true));
    let quiet = silent.clone();
    fake.script(move |command| match command {
        _ if !quiet.load(Ordering::Relaxed) => Twist::Normal,
        _ if command.starts_with("UID SEARCH") => Twist::Say(String::new()),
        _ if command.starts_with("LIST") => Twist::Say("* LIST () \"/\" INBOX\r\n".into()),
        _ => Twist::Normal,
    });
    fake.change(|world| world.remove("INBOX", 2));
    until("several tries", async || fake.world().commands("UID SEARCH") > 2).await;
    assert_eq!(parcel.list(View::Inbox).await.iter().map(|row| row.id).collect::<Vec<_>>(), ids);
    assert_eq!(parcel.letters(View::Archive).await, [11, 10], "a folder that is missing in the list still opens");
    silent.store(false, Ordering::Relaxed);
    parcel.shows(View::Inbox, &[4, 3, 1, 0]).await;
}

#[tokio::test]
async fn one_broken_mailbox_does_not_disturb_the_others() {
    let (good, bad) = (plain("IDLE MOVE UIDPLUS").await, plain("IDLE").await);
    good.world().put("INBOX", [0], "");
    bad.world().put("INBOX", [1], "");
    // The parser below panics at this.
    bad.script(|command| {
        if command.contains("BODY") {
            Twist::Say("* 1 FETCH (UID 5 INTERNALDATE NIL FLAGS ())\r\n* 1 FETCH ((((\r\n".into())
        } else {
            Twist::Normal
        }
    });
    let boxes = Boxes::new(&[("good", good.port), ("bad", bad.port)]);
    let parcel = Parcel::open(&boxes).await;
    until("the mistake", async || matches!(boxes.state("bad"), Some(AccountState::Failed { .. }))).await;
    parcel.shows(View::Inbox, &[0]).await;
    good.change(|world| world.put("INBOX", [2], ""));
    parcel.shows(View::Inbox, &[2, 0]).await;
    until("ready", async || boxes.state("good") == Some(AccountState::Ready)).await;
    // It goes on by itself as soon as the server makes sense.
    bad.script(|_| Twist::Normal);
    parcel.shows(View::Inbox, &[2, 1, 0]).await;
    until("ready", async || boxes.state("bad") == Some(AccountState::Ready)).await;
}

#[tokio::test]
async fn a_folder_that_does_not_open_is_left_out() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..3, "");
    fake.script(|command| if command.contains("SELECT \"Archive\"") { Twist::Refuse } else { Twist::Normal });
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    until("ready", async || boxes.state("ana") == Some(AccountState::Ready)).await;
    parcel.shows(View::Inbox, &[2, 1, 0]).await;
    let id = parcel.id(View::Inbox, 1).await;
    parcel.move_to(id, "bin").await;
    until("the bin", async || fake.world().letters("Trash") == [1]).await;
}

#[tokio::test]
async fn who_wants_to_know_is_told_who_asks() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..3, "");
    let mut known = 0;
    // This server does not even say that it knows the command.
    fake.script(move |command| {
        known += u32::from(command.starts_with("ID ("));
        if command.starts_with("SELECT") && known == 0 { Twist::Refuse } else { Twist::Normal }
    });
    let boxes = Boxes::new(&[("ana", fake.port)]);
    boxes.needs_id.store(true, Ordering::Relaxed);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, [2, 1, 0]);
    // Nobody else hears it.
    let quiet = plain("IDLE MOVE UIDPLUS").await;
    let boxes = Boxes::new(&[("ben", quiet.port)]);
    Parcel::open(&boxes).await.settled().await;
    assert_eq!(quiet.world().commands("ID ("), 0);
}

#[tokio::test]
async fn an_expired_session_is_nothing_to_tell() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..3, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    // Longer than a connection has to last to count as a good one.
    a_moment_of(2100).await;
    fake.world().put("INBOX", [3], "");
    fake.throw_everybody_out();
    parcel.shows(View::Inbox, &[3, 2, 1, 0]).await;
    a_moment().await;
    assert_eq!(boxes.states("ana"), [AccountState::Syncing, AccountState::Ready]);
    let new = parcel.id(View::Inbox, 3).await;
    assert_eq!(parcel.announced(1).await, [new]);
    assert_eq!(parcel.list(View::Inbox).await.iter().map(number).collect::<Vec<_>>(), [3, 2, 1, 0]);
}

/// A person, another program and a bad network, all at once. In the end everybody has to agree, nothing may be lost or
/// show twice, and every mail is still the same one.
#[tokio::test]
async fn whatever_happens_everybody_agrees_in_the_end() {
    let number = |name: &str| std::env::var(name).ok().and_then(|value| value.parse::<u64>().ok());
    // These found something once. SEED=1000 SEEDS=50 tries others.
    let mut seeds = vec![10, 95, 104, 116, 207];
    if let Some(first) = number("SEED") {
        seeds = (first..first + number("SEEDS").unwrap_or(1)).collect();
    }
    let mut runs = vec![];
    for seed in seeds {
        for abilities in ["IDLE MOVE UIDPLUS", "IDLE MOVE", "IDLE UIDPLUS", "IDLE", "IDLE MOVE UIDPLUS X-GM-EXT-1"] {
            runs.push(chaos(seed, abilities));
        }
    }
    // More at once only fail because this computer is too slow for them.
    futures_util::stream::iter(runs).buffer_unordered(40).collect::<Vec<()>>().await;
}

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) % sides
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> Option<&'a T> {
        if from.is_empty() { None } else { from.get(self.roll(from.len() as u64) as usize) }
    }
}

async fn chaos(seed: u64, abilities: &'static str) {
    let google = abilities.contains("X-GM-EXT-1");
    let fake = if google { gmail().await } else { plain(abilities).await };
    let places: [(View, &str, &str); 4] = if google {
        [
            (View::Inbox, "inbox", "INBOX"),
            (View::Archive, "archive", ALL),
            (View::Bin, "bin", TRASH),
            (View::Spam, "spam", "[Gmail]/Spam"),
        ]
    } else {
        [
            (View::Inbox, "inbox", "INBOX"),
            (View::Archive, "archive", "Archive"),
            (View::Bin, "bin", "Trash"),
            (View::Spam, "spam", "Junk"),
        ]
    };
    fake.world().put("INBOX", 0..12, "");
    fake.world().put(places[1].2, 12..20, "\\Seen");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let mut parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let mut ids = std::collections::BTreeMap::new();
    for (view, ..) in places {
        ids.extend(parcel.list(view).await.iter().map(|row| (number(row), row.id)));
    }
    assert_eq!(ids.len(), 20);

    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) + 1);
    let mut trouble = Dice(seed + 77);
    fake.script(move |command| {
        let change = ["UID MOVE", "UID COPY", "UID STORE", "UID EXPUNGE"].iter().any(|verb| command.starts_with(verb));
        match trouble.roll(60) {
            0 => Twist::Lose,
            1 => Twist::LoseAnswer,
            2 => Twist::Half(trouble.roll(400) as usize),
            3 | 4 if change => Twist::LoseAnswer,
            5 if change => Twist::Refuse,
            6..12 => Twist::Wait(Duration::from_millis(trouble.roll(12))),
            _ => Twist::Normal,
        }
    });
    let mut newest = 100;
    let mut erased = std::collections::BTreeSet::new();
    for _ in 0..70 {
        let (letter, other) = (dice.roll(20) as i64, dice.roll(4) as usize);
        let (_, role, folder) = places[other];
        let action = dice.roll(24);
        match action {
            0..8 => {
                // It may just be on its way from one folder to another, or erased.
                if let Err(error) = parcel.call("move", json!({ "ids": [ids[&letter]], "to": role })).await {
                    assert_eq!(error.code, ErrorCode::NotFound);
                }
            }
            8..11 => {
                let change = json!({ "ids": [ids[&letter]], "unread": dice.roll(2) == 0, "starred": dice.roll(3) == 0 });
                parcel.call("mark", change).await.unwrap();
            }
            11..15 => {
                let from = places[dice.roll(4) as usize].2;
                let known: Vec<i64> = fake.world().alive(from).into_iter().map(|(letter, _)| letter).collect();
                // What is only a copy in the folder with everything cannot be moved from there.
                let moves = dice.pick(&known).filter(|_| from != folder && from != ALL).copied();
                if let Some(letter) = moves {
                    fake.change(|world| world.shift(from, letter, folder));
                }
            }
            15..17 => {
                newest += 1;
                fake.change(|world| world.put("INBOX", [newest], ""));
            }
            17 => fake.throw_everybody_out(),
            18 => {
                let db = parcel.close().await;
                parcel = Parcel::with(&boxes, db, pace()).await;
            }
            19 | 20 => {
                // Works for mail in the bin and in spam only.
                if parcel.call("erase", json!({ "ids": [ids[&letter]] })).await.is_ok() {
                    erased.insert(letter);
                }
            }
            21 => fake.count_anew(folder),
            _ => drop(parcel.call("refresh", json!({})).await),
        }
        a_moment_of(dice.roll(25)).await;
    }

    fake.script(|_| Twist::Normal);
    let what = format!("seed {seed} with {abilities}");
    until(&what, async || parcel.call("refresh", json!({})).await.is_ok()).await;
    let mut last = (vec![], vec![]);
    for look in 0..200 {
        if look % 30 == 29 {
            // What was missed in one look at all folders is found in the next.
            parcel.call("refresh", json!({})).await.unwrap();
        }
        let (mut here, mut there) = (vec![], vec![]);
        for (view, _, folder) in places {
            let mut rows: Vec<(i64, String)> = parcel.list(view).await.iter().map(|row| (number(row), flags(row))).collect();
            rows.sort();
            here.push(rows);
            there.push(fake.world().alive(folder));
        }
        if google {
            // The archive is what is nowhere else.
            let inbox: Vec<i64> = there[0].iter().map(|(letter, _)| *letter).collect();
            there[1].retain(|(letter, _)| !inbox.contains(letter));
        }
        last = (here, there);
        if last.0 == last.1 {
            break;
        }
        a_moment_of(50).await;
    }
    assert_eq!(last.0, last.1, "{what}: Parcel and the server do not agree");
    // Mail that is really gone is forgotten after one more look at all folders.
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    let mut shown = vec![];
    for (view, ..) in places {
        shown.extend(parcel.list(view).await.iter().map(|row| (number(row), row.id)));
    }
    for id in ids.iter().filter(|id| !erased.contains(id.0)) {
        assert!(shown.contains(&(*id.0, *id.1)), "{what}: letter {} is lost or another mail now", id.0);
    }
    let mut letters: Vec<i64> = shown.into_iter().map(|(letter, _)| letter).collect();
    letters.sort_unstable();
    if !abilities.contains("MOVE") {
        // Two programs that both copy the same mail at the same time make two of it. Nobody can help that.
        letters.dedup();
    }
    let all: Vec<i64> = (0..20).chain(101..=newest).filter(|letter| !erased.contains(letter)).collect();
    letters.retain(|letter| !erased.contains(letter));
    assert_eq!(letters, all, "{what}: a mail is lost or shows twice");
    let mut arrived = parcel.arrived();
    let count = arrived.len();
    arrived.sort_unstable();
    arrived.dedup();
    assert_eq!(arrived.len(), count, "{what}: announced twice");
}

fn flags(row: &parcel_core::model::MailRow) -> String {
    let names = [(row.answered, "\\Answered"), (row.starred, "\\Flagged"), (!row.unread, "\\Seen")];
    names.iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect::<Vec<_>>().join(" ")
}
