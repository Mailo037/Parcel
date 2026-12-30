//! The mail feature against servers that Dovecot cannot play: Gmail, old ones, and ones that fail.

mod mail_support;
#[path = "mail_support/fake.rs"]
mod server;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use mail_support::{Boxes, Parcel, a_moment, mails_are_read, number, pace, until};
use parcel_core::Db;
use parcel_core::model::{AccountState, ErrorCode, FolderRole, View};
use serde_json::json;
use server::{Fake, Twist};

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

/// A server with the most common folders and these abilities.
async fn plain(abilities: &'static str) -> Fake {
    let folders = [
        ("INBOX", ""),
        ("Drafts", "\\Drafts"),
        ("Sent", "\\Sent"),
        ("Archive", "\\Archive"),
        ("Junk", "\\Junk"),
        ("Trash", "\\Trash"),
    ];
    Fake::start(abilities, &folders).await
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
    assert_eq!(parcel.arrived(), [new], "one mail, one message");
    assert_eq!(parcel.letters(View::Archive).await, [5, 3, 0]);
    assert_eq!(rows(&parcel).await, 9);
    let world = fake.world();
    assert_eq!(world.commands("STORE") + world.commands("EXPUNGE"), 0);
}

#[tokio::test]
async fn gmail_keeps_what_it_sends() {
    if !mails_are_read() {
        eprintln!("SKIPPED: nothing reads mails yet");
        return;
    }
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
            if verb == "UID COPY" && !mails_are_read() {
                eprintln!("SKIPPED: nothing reads mails yet");
                continue;
            }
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
async fn an_upload_that_breaks_is_not_repeated_blindly() {
    if !mails_are_read() {
        eprintln!("SKIPPED: nothing reads mails yet");
        return;
    }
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
    assert_eq!(parcel.arrived().len(), 1);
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
    assert_eq!(parcel.arrived(), [new]);
    assert_eq!(parcel.list(View::Inbox).await.iter().map(number).collect::<Vec<_>>(), [3, 2, 1, 0]);
}
