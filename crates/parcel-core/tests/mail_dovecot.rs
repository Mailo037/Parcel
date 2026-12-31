//! The mail feature against a real server. Without Dovecot these tests are skipped.

mod mail_support;
#[path = "mail_support/dovecot.rs"]
mod server;

use std::time::Duration;

use mail_support::{Boxes, PASSWORD, Parcel, a_moment, address, date, letter, mail, number, pace, until};
use parcel_core::model::{Account, AccountState, Call, ErrorCode, Event, FolderRole, Mail, View};
use parcel_core::{Config, Db, Engine, Feature, MemorySecrets, OauthClients, Platform};
use serde_json::{Value, json};
use server::{Client, Door, Dovecot};

#[tokio::test]
async fn the_first_download_brings_everything() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    other.put("INBOX", "\\Seen", 0..100).await;
    other.put("INBOX", "", 100..120).await;
    other.put("INBOX", "\\Seen \\Flagged \\Answered", [120]).await;
    other.put("INBOX", "\\Deleted", [121]).await;
    other.put("Outbox", "\\Seen", 200..205).await;
    other.put("Spam", "", [300]).await;
    other.ask("CREATE Projects").await;
    other.put("Projects", "", [400]).await;

    let boxes = Boxes::new(&[("ana", dovecot.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, (0..=120).rev().collect::<Vec<_>>());
    assert_eq!(parcel.letters(View::Sent).await, [204, 203, 202, 201, 200]);
    assert_eq!(parcel.letters(View::Spam).await, [300], "known by its name only");
    assert_eq!(parcel.letters(View::Starred).await, [120]);
    assert_eq!(parcel.count("ana", View::Inbox).await, (121, 20));
    assert_eq!(boxes.unread("ana"), Some(20));
    let first = parcel.row(View::Inbox, 120).await;
    assert!(first.answered && first.starred && !first.unread && !first.outgoing);
    assert!(parcel.row(View::Sent, 204).await.outgoing);
    assert!(parcel.arrived().is_empty(), "old mail is no news");
    assert_eq!(boxes.states("ana"), [AccountState::Syncing, AccountState::Ready]);

    let page = parcel.call("list", json!({ "view": "inbox", "unread_only": true, "limit": 5 })).await.unwrap();
    assert_eq!(page["mails"].as_array().unwrap().len(), 5);
    assert_eq!(first.subject, "Letter 120");
    assert_eq!(first.from.address, "bea@y.example");
    assert_eq!(first.snippet, "Words of letter 120.");
}

#[tokio::test]
async fn new_mail_is_announced_once() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    other.put("INBOX", "", 0..3).await;
    let boxes = Boxes::new(&[("ana", dovecot.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    a_moment().await;

    other.put("INBOX", "", [3]).await;
    parcel.shows(View::Inbox, &[3, 2, 1, 0]).await;
    let new = parcel.id(View::Inbox, 3).await;
    until("the news", async || parcel.arrived() == [new]).await;
    assert_eq!(boxes.unread("ana"), Some(4));

    other.put("INBOX", "\\Seen", [4]).await;
    other.put("Spam", "", [5]).await;
    parcel.shows(View::Inbox, &[4, 3, 2, 1, 0]).await;
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.shows(View::Spam, &[5]).await;
    a_moment().await;
    assert_eq!(parcel.arrived(), [new], "read mail and spam are not announced, and nothing twice");
}

#[tokio::test]
async fn flags_go_both_ways() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    other.put("INBOX", "", 0..4).await;
    let boxes = Boxes::new(&[("ana", dovecot.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;

    let ids = [parcel.id(View::Inbox, 0).await, parcel.id(View::Inbox, 1).await];
    parcel.call("mark", json!({ "ids": ids, "unread": false, "starred": true })).await.unwrap();
    assert!(parcel.row(View::Inbox, 0).await.starred, "it shows at once");
    parcel.mail.mark_answered(ids[1]).await.unwrap();
    parcel.settled().await;
    assert_eq!(other.flags("INBOX", 0).await, "\\Flagged \\Seen");
    assert_eq!(other.flags("INBOX", 1).await, "\\Answered \\Flagged \\Seen");
    assert_eq!(parcel.letters(View::Starred).await, [1, 0]);

    let uid = other.uid("INBOX", 0).await;
    other.ask(&format!("UID STORE {uid} -FLAGS (\\Flagged \\Seen)")).await;
    until("the other program", async || {
        let row = parcel.row(View::Inbox, 0).await;
        row.unread && !row.starred
    })
    .await;

    let read = parcel.call("read_all", json!({ "view": "inbox" })).await.unwrap();
    assert_eq!(read.as_array().unwrap().len(), 3);
    assert_eq!(boxes.unread("ana"), Some(0));
    parcel.settled().await;
    let unread = other.look("INBOX").await.into_values().filter(|(_, flags)| !flags.contains("\\Seen")).count();
    assert_eq!(unread, 0);
    // The list of ids is what it takes to undo it.
    parcel.call("mark", json!({ "ids": read, "unread": true })).await.unwrap();
    assert_eq!(boxes.unread("ana"), Some(3));
    parcel.settled().await;
    assert_eq!(other.flags("INBOX", 1).await, "\\Answered \\Flagged \\Seen");
    assert_eq!(other.flags("INBOX", 3).await, "");
}

#[tokio::test]
async fn a_move_and_its_undo() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    other.put("INBOX", "", 0..3).await;
    let parcel = Parcel::open(&Boxes::new(&[("ana", dovecot.port)])).await;
    parcel.settled().await;
    let id = parcel.id(View::Inbox, 1).await;

    parcel.move_to(id, "bin").await;
    assert_eq!(parcel.letters(View::Inbox).await, [2, 0]);
    assert_eq!(parcel.letters(View::Bin).await, [1]);
    parcel.settled().await;
    assert_eq!(other.letters("Trash").await, [1]);
    assert_eq!(other.letters("INBOX").await, [0, 2]);

    parcel.move_to(id, "inbox").await;
    parcel.settled().await;
    assert_eq!(other.letters("INBOX").await, [0, 1, 2]);
    assert!(other.letters("Trash").await.is_empty());
    assert_eq!(parcel.id(View::Inbox, 1).await, id, "it is still the same mail");
    assert!(parcel.row(View::Inbox, 1).await.unread, "moving is not reading");

    // Back and forth faster than any server.
    for to in ["spam", "inbox", "bin", "inbox", "archive", "bin", "inbox", "archive"] {
        parcel.move_to(id, to).await;
        tokio::time::sleep(Duration::from_millis(3)).await;
    }
    parcel.settled().await;
    assert_eq!(parcel.id(View::Archive, 1).await, id);
    assert_eq!(parcel.letters(View::Inbox).await, [2, 0]);
    assert_eq!(other.letters("Archive").await, [1], "the folder was missing and was made for this");
    assert_eq!(other.letters("INBOX").await, [0, 2]);
    assert!(other.letters("Spam").await.is_empty() && other.letters("Trash").await.is_empty());
    assert!(parcel.arrived().is_empty(), "coming back is not arriving");
}

#[tokio::test]
async fn changes_wait_for_the_network() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    other.put("INBOX", "", 0..6).await;
    let door = Door::to(dovecot.port).await;
    let boxes = Boxes::new(&[("ana", door.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let ids: Vec<i64> = parcel.list(View::Inbox).await.iter().rev().map(|row| row.id).collect();

    door.close();
    until("offline", async || boxes.state("ana") == Some(AccountState::Offline)).await;
    parcel.move_to(ids[0], "bin").await;
    parcel.move_to(ids[1], "archive").await;
    parcel.move_to(ids[1], "inbox").await;
    parcel.call("mark", json!({ "ids": [ids[2]], "unread": false })).await.unwrap();
    parcel.move_to(ids[2], "spam").await;
    assert_eq!(parcel.letters(View::Inbox).await, [5, 4, 3, 1]);
    // Meanwhile the other program does something else with the same mail.
    let uid = other.uid("INBOX", 2).await;
    other.ask(&format!("UID STORE {uid} +FLAGS (\\Flagged)")).await;
    let uid = other.uid("INBOX", 3).await;
    other.ask(&format!("UID MOVE {uid} Trash")).await;
    other.put("INBOX", "", [6]).await;
    let refused = parcel.call("refresh", json!({})).await.unwrap_err();
    assert!(matches!(refused.code, ErrorCode::Offline | ErrorCode::ServerUnreachable), "{refused}");

    // The app is closed and opened again before the network is back.
    let db = parcel.close().await;
    let parcel = Parcel::with(&boxes, db, pace()).await;
    assert_eq!(parcel.letters(View::Inbox).await, [5, 4, 3, 1]);
    door.open();
    parcel.shows(View::Inbox, &[6, 5, 4, 1]).await;
    parcel.shows(View::Bin, &[3, 0]).await;
    parcel.settled().await;
    assert_eq!(other.letters("INBOX").await, [1, 4, 5, 6]);
    assert_eq!(other.letters("Trash").await, [0, 3]);
    assert_eq!(other.flags("Spam", 2).await, "\\Flagged \\Seen", "both changes count");
    assert!(parcel.row(View::Spam, 2).await.starred);
    assert_eq!(parcel.id(View::Bin, 3).await, ids[3], "moved elsewhere, still the same mail");
    let new = parcel.id(View::Inbox, 6).await;
    until("the news", async || parcel.arrived() == [new]).await;
}

#[tokio::test]
async fn erased_mail_is_gone() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    other.put("INBOX", "", 0..3).await;
    other.put("Trash", "", 10..14).await;
    other.put("Spam", "", 20..23).await;
    // Another program marked this one. Whether it goes is not up to Parcel.
    other.put("Trash", "\\Deleted", [30]).await;
    let boxes = Boxes::new(&[("ana", dovecot.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;

    let inbox = parcel.id(View::Inbox, 0).await;
    let refused = parcel.call("erase", json!({ "ids": [inbox] })).await.unwrap_err();
    assert_eq!(refused.code, ErrorCode::BadRequest);
    let id = parcel.id(View::Bin, 12).await;
    parcel.call("erase", json!({ "ids": [id] })).await.unwrap();
    assert_eq!(parcel.letters(View::Bin).await, [13, 11, 10]);
    parcel.settled().await;
    assert_eq!(other.letters("Trash").await, [10, 11, 13, 30]);
    assert_eq!(parcel.mail.get(id).await.unwrap_err().code, ErrorCode::NotFound);

    parcel.call("empty", json!({ "view": "spam" })).await.unwrap();
    assert!(parcel.letters(View::Spam).await.is_empty());
    parcel.settled().await;
    assert!(other.letters("Spam").await.is_empty());
    assert_eq!(parcel.letters(View::Bin).await, [13, 11, 10]);
    assert_eq!(parcel.call("empty", json!({ "view": "inbox" })).await.unwrap_err().code, ErrorCode::BadRequest);
    assert_eq!(parcel.count("ana", View::Spam).await, (0, 0));
}

#[tokio::test]
async fn a_big_mailbox_is_usable_at_once_and_complete_in_the_end() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    other.put("INBOX", "\\Seen", 0..3000).await;
    other.put("Outbox", "\\Seen", 5000..5100).await;
    let boxes = Boxes::new(&[("ana", dovecot.port)]);
    let start = std::time::Instant::now();
    let parcel = Parcel::open(&boxes).await;
    until("the newest mail", async || parcel.letters(View::Inbox).await.first() == Some(&2999)).await;
    println!("the newest mail shows after {:?}", start.elapsed());
    until("everything recent", async || boxes.state("ana") == Some(AccountState::Ready)).await;
    println!("ready after {:?}", start.elapsed());
    assert_eq!(parcel.count("ana", View::Sent).await.0, 100, "other folders do not wait for old mail");

    // Closed in the middle of it, and mail goes and comes meanwhile.
    let db = parcel.close().await;
    let known: i64 = db.run(|tx| tx.query_row("SELECT count(*) FROM mails", [], |row| row.get(0))).await.unwrap();
    println!("{known} mails when it was closed");
    other.ask("SELECT INBOX").await;
    other.ask("STORE 100:149,2990 +FLAGS.SILENT (\\Deleted)").await;
    other.ask("EXPUNGE").await;
    other.put("INBOX", "", 3000..3003).await;
    let parcel = Parcel::with(&boxes, db, pace()).await;
    parcel.settled().await;
    println!("complete after {:?}", start.elapsed());
    let expected: Vec<i64> = (0..3003).rev().filter(|letter| !(99..149).contains(letter) && *letter != 2989).collect();
    assert_eq!(parcel.letters(View::Inbox).await, expected);
    assert_eq!(parcel.announced(3).await.len(), 3);

    // Old mail that nobody has seen yet gets its first words when it is on screen.
    let bare = "SELECT count(*) FROM mails WHERE peeked = 0";
    let count = async || parcel.db.run(move |tx| tx.query_row(bare, [], |row| row.get::<_, i64>(0))).await.unwrap();
    until("the first words", async || {
        parcel.list(View::Inbox).await;
        count().await == 0
    })
    .await;
}

#[tokio::test]
async fn mail_keeps_its_id_when_all_numbers_change() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    other.put("INBOX", "", 0..30).await;
    other.ask("SELECT INBOX").await;
    other.ask("STORE 1:5 +FLAGS.SILENT (\\Deleted)").await;
    other.ask("EXPUNGE").await;
    let door = Door::to(dovecot.port).await;
    let boxes = Boxes::new(&[("ana", door.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let before: Vec<(i64, i64)> = parcel.list(View::Inbox).await.iter().map(|row| (number(row), row.id)).collect();
    let numbers = other.look("INBOX").await;

    door.close();
    until("offline", async || boxes.state("ana") == Some(AccountState::Offline)).await;
    parcel.move_to(before[0].1, "bin").await;
    // Without its list of numbers Dovecot counts anew.
    other.ask("UNSELECT").await;
    for file in std::fs::read_dir(dovecot.files("ana")).unwrap().map(|file| file.unwrap()) {
        if file.file_name().to_string_lossy().starts_with("dovecot") && file.file_type().unwrap().is_file() {
            std::fs::remove_file(file.path()).unwrap();
        }
    }
    drop(other);
    // The number of the folder is the time in seconds.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let mut other = Client::open(&dovecot, "ana").await;
    assert_ne!(other.look("INBOX").await, numbers);
    other.put("INBOX", "", [31]).await;

    door.open();
    parcel.shows(View::Bin, &[29]).await;
    parcel.settled().await;
    let after: Vec<(i64, i64)> = parcel.list(View::Inbox).await.iter().map(|row| (number(row), row.id)).collect();
    assert_eq!(after[0].0, 31);
    assert_eq!(after[1..], before[1..], "every mail is still the same");
    assert_eq!(other.letters("Trash").await, [29]);
    assert_eq!(parcel.id(View::Bin, 29).await, before[0].1);
}

#[tokio::test]
async fn two_mailboxes_in_one_list() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let (mut ana, mut ben) = (Client::open(&dovecot, "ana").await, Client::open(&dovecot, "ben").await);
    ana.put("INBOX", "", [0, 2, 4, 6]).await;
    ben.put("INBOX", "\\Flagged", [1, 3, 5]).await;
    ben.put("Trash", "\\Flagged", [9]).await;
    let boxes = Boxes::new(&[("ana", dovecot.port), ("ben", dovecot.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, [6, 5, 4, 3, 2, 1, 0]);
    assert_eq!(parcel.letters(View::Starred).await, [5, 3, 1], "not the one in the bin");
    let page = parcel.call("list", json!({ "view": "inbox", "account": "ben" })).await.unwrap();
    assert_eq!(page["mails"].as_array().unwrap().len(), 3);
    assert_eq!((boxes.unread("ana"), boxes.unread("ben")), (Some(4), Some(3)));

    // A page stays where it was when new mail comes in above it.
    let first = parcel.call("list", json!({ "view": "inbox", "limit": 3 })).await.unwrap();
    ana.put("INBOX", "", [8]).await;
    parcel.shows(View::Inbox, &[8, 6, 5, 4, 3, 2, 1, 0]).await;
    let second = parcel.call("list", json!({ "view": "inbox", "limit": 3, "cursor": first["next"] })).await.unwrap();
    let dates: Vec<&Value> = second["mails"].as_array().unwrap().iter().map(|mail| &mail["date"]).collect();
    let expected = [parcel.row(View::Inbox, 3).await, parcel.row(View::Inbox, 2).await, parcel.row(View::Inbox, 1).await];
    assert_eq!(dates, expected.iter().map(|row| row.date).collect::<Vec<_>>().iter().collect::<Vec<_>>());

    let both = [parcel.id(View::Inbox, 5).await, parcel.id(View::Inbox, 6).await];
    parcel.call("move", json!({ "ids": both, "to": "archive" })).await.unwrap();
    parcel.settled().await;
    assert_eq!(ana.letters("Archive").await, [6]);
    assert_eq!(ben.letters("Archive").await, [5]);

    boxes.remove("ben");
    parcel.shows(View::Inbox, &[8, 4, 2, 0]).await;
    let left = "SELECT (SELECT count(*) FROM mails WHERE account = 'ben') + (SELECT count(*) FROM mail_folders WHERE account = 'ben')
                     + (SELECT count(*) FROM mail_people WHERE account = 'ben') + (SELECT count(*) FROM mail_boxes WHERE account = 'ben')";
    until("nothing left of it", async || {
        parcel.db.run(move |tx| tx.query_row(left, [], |row| row.get::<_, i64>(0))).await.unwrap() == 0
    })
    .await;
    assert_eq!(parcel.call("refresh", json!({ "account": "ben" })).await.unwrap_err().code, ErrorCode::NotFound);
}

#[tokio::test]
async fn catching_up_is_one_look() {
    use parcel_core::Feature;
    let Some(dovecot) = Dovecot::start().await else { return };
    let (mut ana, mut ben) = (Client::open(&dovecot, "ana").await, Client::open(&dovecot, "ben").await);
    ana.put("INBOX", "", [0]).await;
    ben.put("INBOX", "", [1]).await;
    let boxes = Boxes::new(&[("ana", dovecot.port), ("ben", dovecot.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let db = parcel.close().await;

    ana.put("INBOX", "", [2, 3]).await;
    ben.put("INBOX", "", [4]).await;
    // As the phone does it: open, catch up, close.
    let parcel = Parcel::with(&boxes, db, pace()).await;
    parcel.mail.catch_up().await.unwrap();
    assert_eq!(parcel.letters(View::Inbox).await, [4, 3, 2, 1, 0], "it is there when the call returns");
    tokio::task::yield_now().await;
    until("the news", async || parcel.arrived().len() == 3).await;
    let db = parcel.close().await;

    let parcel = Parcel::with(&boxes, db, pace()).await;
    parcel.mail.catch_up().await.unwrap();
    parcel.settled().await;
    assert!(parcel.arrived().is_empty());
}

#[tokio::test]
async fn drafts_and_sent_mail() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    let door = Door::to(dovecot.port).await;
    let boxes = Boxes::new(&[("ana", door.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let draft =
        |text: &str| format!("From: ana@x.example\r\nTo: Bea <bea@y.example>\r\nSubject: Plans\r\n\r\n{text}\r\n").into_bytes();
    let ana = "ana".to_owned();

    let first = parcel.mail.store(&ana, FolderRole::Drafts, draft("One"), None).await.unwrap();
    assert_eq!(parcel.list(View::Drafts).await[0].id, first, "it shows at once");
    parcel.settled().await;
    let there = other.look("Drafts").await;
    assert_eq!(there.len(), 1);
    assert!(there.values().all(|(_, flags)| flags.contains("\\Draft") && flags.contains("\\Seen")), "{there:?}");

    let second = parcel.mail.store(&ana, FolderRole::Drafts, draft("Two and more"), Some(first)).await.unwrap();
    assert_eq!(parcel.list(View::Drafts).await.iter().map(|row| row.id).collect::<Vec<_>>(), [second]);
    // The next one comes before the last one is uploaded.
    let third = parcel.mail.store(&ana, FolderRole::Drafts, draft("Three, and still more"), Some(second)).await.unwrap();
    parcel.settled().await;
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    assert_eq!(parcel.list(View::Drafts).await.iter().map(|row| row.id).collect::<Vec<_>>(), [third]);
    let texts = async |other: &mut Client, folder: &str| {
        other.ask(&format!("SELECT {folder}")).await;
        other.ask("UID FETCH 1:* (BODY.PEEK[TEXT])").await.join("")
    };
    let there = texts(&mut other, "Drafts").await;
    assert!(there.contains("Three") && !there.contains("One") && !there.contains("Two"), "{there}");

    // Sent without a network: the draft goes, the mail stays, and both happen at the server later.
    door.close();
    until("offline", async || boxes.state("ana") == Some(AccountState::Offline)).await;
    let sent = parcel.mail.store(&ana, FolderRole::Sent, draft("Three, and still more!"), Some(third)).await.unwrap();
    assert!(parcel.list(View::Drafts).await.is_empty());
    let row = parcel.list(View::Sent).await.remove(0);
    assert!(row.id == sent && row.outgoing && !row.unread);
    door.open();
    parcel.settled().await;
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    assert_eq!(parcel.list(View::Sent).await.iter().map(|row| row.id).collect::<Vec<_>>(), [sent], "one mail, not two");
    assert!(other.look("Drafts").await.is_empty());
    assert_eq!(texts(&mut other, "Outbox").await.matches("Three").count(), 1);
    let (own, _) = parcel.mail.message_ids(sent).await.unwrap();
    assert!(own.unwrap().ends_with("@x.example"));
    assert_eq!(parcel.mail.people("be", 5).await.unwrap()[0].address, "bea@y.example");
    let wrong = parcel.mail.store(&ana, FolderRole::Inbox, draft("One"), None).await.unwrap_err();
    assert_eq!(wrong.code, ErrorCode::BadRequest);

    let secret = [b"Bcc: eva@z.example\r\n", draft("Four").as_slice()].concat();
    let fourth = parcel.mail.store(&ana, FolderRole::Drafts, secret, None).await.unwrap();
    parcel.settled().await;
    assert_eq!(parcel.mail.get(fourth).await.unwrap().bcc[0].address, "eva@z.example");
    parcel.mail.erase(fourth).await.unwrap();
    parcel.mail.erase(sent).await.unwrap();
    parcel.settled().await;
    assert!(parcel.list(View::Drafts).await.is_empty() && other.look("Drafts").await.is_empty());
    assert_eq!(parcel.list(View::Sent).await.len(), 1, "only drafts are erased this way");
}

#[tokio::test]
async fn texts_are_loaded_once_and_stay() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    other.put("INBOX", "", 0..70).await;
    let door = Door::to(dovecot.port).await;
    let boxes = Boxes::new(&[("ana", door.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let texts = "SELECT count(*) FROM mail_texts";
    until("the texts that are loaded ahead", async || {
        parcel.db.run(move |tx| tx.query_row(texts, [], |row| row.get::<_, i64>(0))).await.unwrap() == 60
    })
    .await;
    let opened = parcel.call("get", json!({ "id": parcel.id(View::Inbox, 3).await })).await.unwrap();
    assert_eq!(opened["unread"], true, "opening is not reading");
    assert_eq!(other.flags("INBOX", 3).await, "", "and not at the server either");

    door.close();
    until("offline", async || boxes.state("ana") == Some(AccountState::Offline)).await;
    for letter in [3, 69] {
        let mail = parcel.mail.get(parcel.id(View::Inbox, letter).await).await.unwrap();
        assert!(mail.body.text.contains(&format!("Words of letter {letter}.")));
    }
    let far = parcel.mail.get(parcel.id(View::Inbox, 4).await).await.unwrap_err();
    assert!(matches!(far.code, ErrorCode::Offline | ErrorCode::ServerUnreachable), "{far}");
}

#[tokio::test]
async fn big_files_are_loaded_when_somebody_wants_them() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    let bytes: Vec<u8> = (0..1_500_000u32).map(|index| (index.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let big = with_file(&bytes);
    other.put_mail("INBOX", "", 0, &big).await;
    other.put("INBOX", "", [1]).await;
    let parcel = Parcel::open(&Boxes::new(&[("ana", dovecot.port)])).await;
    parcel.settled().await;
    let id = parcel.id(View::Inbox, 0).await;
    let mail: Mail = parcel.mail.get(id).await.unwrap();
    let kept: i64 = parcel
        .db
        .run(move |tx| tx.query_row("SELECT size FROM mail_texts WHERE mail = ?1", [id], |row| row.get(0)))
        .await
        .unwrap();
    assert!(kept < 2000, "{kept} bytes are kept, the file stays at the server");
    assert_eq!(mail.body.text.trim(), "See the file.");
    assert_eq!(mail.files.len(), 1);
    let near = mail.files[0].size.abs_diff(bytes.len() as u64);
    assert!(near < 1000, "{} is not the size of the file", mail.files[0].size);
    let file = parcel.mail.file(id, mail.files[0].part).await.unwrap();
    assert_eq!(file.name, "noise.bin");
    assert!(file.bytes == bytes, "the file is the one that was sent");
    assert_eq!(parcel.mail.file(id, 77).await.unwrap_err().code, ErrorCode::NotFound);
}

fn with_file(bytes: &[u8]) -> Vec<u8> {
    use base64::Engine;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    let mut mail = format!(
        "Date: {}\r\nMessage-ID: <big@y.example>\r\nFrom: bea@y.example\r\nTo: {}\r\nSubject: File\r\nMIME-Version: 1.0\r\n\
         Content-Type: multipart/mixed; boundary=\"b 1\"\r\n\r\n--b 1\r\nContent-Type: text/plain\r\n\r\nSee the file.\r\n\
         --b 1\r\nContent-Type: application/octet-stream; name=noise.bin\r\nContent-Transfer-Encoding: base64\r\n\
         Content-Disposition: attachment; filename=noise.bin\r\n\r\n",
        date(0).replace('-', " "),
        address("ana")
    );
    for line in encoded.as_bytes().chunks(76) {
        mail.push_str(std::str::from_utf8(line).unwrap());
        mail.push_str("\r\n");
    }
    mail.push_str("--b 1--\r\n");
    mail.into_bytes()
}

#[tokio::test]
async fn answers_and_people_are_known() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    let sent = mail(0, "Message-ID: <ours@x.example>\r\nFrom: ana@x.example\r\nTo: Zoë Bär <zoe@z.example>\r\n");
    let reply = mail(
        1,
        "Message-ID: <reply@z.example>\r\nIn-Reply-To: <ours@x.example>\r\nFrom: Zoë Bär <zoe@z.example>\r\nTo: ana@x.example\r\n",
    );
    other.put_mail("Outbox", "\\Seen", 0, &sent).await;
    let boxes = Boxes::new(&[("ana", dovecot.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    assert!(!parcel.mail.has_reply("ours@x.example").await.unwrap());
    other.put_mail("INBOX", "", 1, &reply).await;
    other.put_mail("INBOX", "", 2, &letter(2)).await;
    parcel.shows(View::Inbox, &[2, 1]).await;
    assert!(parcel.mail.has_reply("<ours@x.example>").await.unwrap());
    let ids = parcel.mail.message_ids(parcel.id(View::Inbox, 1).await).await.unwrap();
    assert_eq!(ids, (Some("reply@z.example".into()), vec!["ours@x.example".into()]));
    assert_eq!(parcel.mail.people("", 9).await.unwrap()[0].address, "zoe@z.example", "written to counts most");
    for words in ["zoe b", "BAR", "z.ex"] {
        assert_eq!(parcel.mail.people(words, 9).await.unwrap()[0].name, "Zoë Bär", "{words}");
    }
    assert!(parcel.mail.people("ana", 9).await.unwrap().is_empty(), "nobody writes to themselves");
}

#[tokio::test]
async fn a_database_on_disk_survives() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    other.put("INBOX", "", 0..3).await;
    let folder = tempfile::tempdir().unwrap();
    let boxes = Boxes::new(&[("ana", dovecot.port)]);
    let parcel = Parcel::with(&boxes, Db::open(&folder.path().join("parcel.db")).unwrap(), pace()).await;
    parcel.settled().await;
    let ids: Vec<i64> = parcel.list(View::Inbox).await.iter().map(|row| row.id).collect();
    drop(parcel.close().await);
    let parcel = Parcel::with(&boxes, Db::open(&folder.path().join("parcel.db")).unwrap(), pace()).await;
    assert_eq!(parcel.list(View::Inbox).await.iter().map(|row| row.id).collect::<Vec<_>>(), ids);
    parcel.settled().await;
    assert_eq!(parcel.list(View::Inbox).await.iter().map(|row| row.id).collect::<Vec<_>>(), ids);
}

/// The way of the interface: from an empty Parcel to a mail, only with calls.
#[tokio::test]
async fn from_connecting_to_reading() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana@x.example").await;
    other.put("INBOX", "", 0..3).await;
    let folder = tempfile::tempdir().unwrap();
    let secrets = std::sync::Arc::new(MemorySecrets::default());
    let config = || Config {
        data_dir: folder.path().into(),
        secrets: secrets.clone(),
        platform: Platform::Phone,
        oauth: OauthClients::default(),
    };
    let engine = Engine::open(config()).await.unwrap();
    let mut events = engine.events();
    let call = async |engine: &Engine, method: &str, params: Value| engine.call(Call { method: method.into(), params }).await;

    let here = json!({ "host": "127.0.0.1", "port": dovecot.port, "security": "none" });
    let params = json!({
        "provider": "other", "address": "ana@x.example", "password": PASSWORD,
        "servers": { "imap": here, "smtp": here, "user_name": "ana@x.example" },
    });
    let account = call(&engine, "accounts.add", params).await.unwrap();
    let first = async |engine: &Engine| -> Account {
        serde_json::from_value(call(engine, "accounts.list", json!({})).await.unwrap()[0].take()).unwrap()
    };
    until("ready", async || first(&engine).await.state == AccountState::Ready).await;
    assert_eq!(first(&engine).await.unread, 3);
    let list = call(&engine, "mail.list", json!({ "view": "inbox" })).await.unwrap();
    assert_eq!(list["mails"].as_array().unwrap().len(), 3);
    let opened = call(&engine, "mail.get", json!({ "id": list["mails"][0]["id"] })).await.unwrap();
    assert!(opened["body"]["text"].as_str().unwrap().contains("Words of letter 2."));
    other.put("INBOX", "", [3]).await;
    until("the news", async || {
        std::iter::from_fn(|| events.try_recv().ok()).any(|event| matches!(event, Event::MailArrived { .. }))
    })
    .await;
    engine.stop().await;

    // Woken up in the background, as the phone does it.
    other.put("INBOX", "", [4, 5]).await;
    let engine = Engine::open(config()).await.unwrap();
    engine.catch_up().await.unwrap();
    assert_eq!(first(&engine).await.unread, 6);
    call(&engine, "accounts.remove", json!({ "id": account["id"] })).await.unwrap();
    until("an empty list", async || {
        call(&engine, "mail.list", json!({ "view": "inbox" })).await.unwrap()["mails"].as_array().unwrap().is_empty()
    })
    .await;
    engine.stop().await;
}

/// The first test app took every header that the server refused once for a deleted mail.
#[tokio::test]
async fn mail_that_the_first_app_hid_comes_back() {
    let Some(dovecot) = Dovecot::start().await else { return };
    let mut other = Client::open(&dovecot, "ana").await;
    other.put("INBOX", "", 0..5).await;
    other.put("INBOX", "\\Deleted", [5]).await;
    let boxes = Boxes::new(&[("ana", dovecot.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let folder = parcel.db.run(|tx| {
        tx.query_row("SELECT validity, next_uid, modseq FROM mail_folders WHERE role = 'inbox'", [], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, Option<i64>>(2)?))
        })
    });
    let (validity, next_uid, modseq) = folder.await.unwrap();
    let modseq = modseq.expect("Dovecot keeps track");
    let mut rows = format!(
        "INSERT INTO mail_boxes VALUES ('ana');
         INSERT INTO mail_folders (id, account, role, name, everything, validity, next_uid, modseq)
             VALUES (1, 'ana', 'inbox', 'INBOX', 0, {validity}, {next_uid}, {modseq});
         INSERT INTO mail_rest (folder, uid, state) VALUES (1, 6, 2);"
    );
    for row in parcel.list(View::Inbox).await {
        let (letter, date) = (number(&row), row.date);
        let uid = other.uid("INBOX", letter).await;
        rows += &match letter {
            2 => format!("INSERT INTO mail_rest (folder, uid, state) VALUES (1, {uid}, 2);"),
            _ => format!(
                "INSERT INTO mails (account, role, unread, starred, answered, folder, uid, server, key, refs, date, outgoing,
                                    from_name, from_address, recipients, subject, snippet, has_files, peeked, size)
                 VALUES ('ana', 'inbox', 1, 0, 0, 1, {uid}, 1, '{letter}@y.example', '', {date}, 0, '', '', '[]', '', '', 0, 1, 0);"
            ),
        };
    }
    let db = Db::in_memory().unwrap();
    db.migrate("mail", &parcel.mail.migrations()[..1]).unwrap();
    parcel.close().await;
    db.run(move |tx| tx.execute_batch(&rows)).await.unwrap();
    let parcel = Parcel::with(&boxes, db, pace()).await;
    parcel.settled().await;
    for _ in 0..3 {
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
    }
    a_moment().await;
    assert_eq!(parcel.letters(View::Inbox).await, [4, 3, 2, 1, 0]);
    assert!(parcel.arrived().is_empty());
}
