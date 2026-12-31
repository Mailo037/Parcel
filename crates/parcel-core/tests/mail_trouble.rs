//! The mail feature against servers that refuse something. Trouble that passes must leave no trace, and what the server
//! never wants must neither hold up the rest nor be asked for all the time.

mod mail_support;
#[path = "mail_support/fake.rs"]
mod server;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use mail_support::{Boxes, Parcel, a_moment, date, mail, number, pace, until};
use parcel_core::features::mail::Pace;
use parcel_core::model::{AccountState, ErrorCode, FolderRole, View};
use parcel_core::{Db, Feature};
use serde_json::json;
use server::{Fake, Twist, plain};

const TROUBLE: &str = "[UNAVAILABLE] Server error. Please come back later.";

/// A server with three mails in the inbox, and Parcel that knows them.
async fn ready(abilities: &'static str) -> (Fake, Parcel) {
    let fake = plain(abilities).await;
    fake.world().put("INBOX", 0..3, "");
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    parcel.settled().await;
    (fake, parcel)
}

fn wants_headers(command: &str) -> bool {
    command.starts_with("UID FETCH") && command.contains("HEADER.FIELDS")
}

#[tokio::test]
async fn new_mail_comes_as_soon_as_the_server_hands_it_out() {
    for words in [TROUBLE, "not today"] {
        let (fake, parcel) = ready("IDLE MOVE UIDPLUS").await;
        fake.script(move |command| if wants_headers(command) { Twist::No(words) } else { Twist::Normal });
        fake.change(|world| world.put("INBOX", 3..40, ""));
        until("a question", async || fake.world().log.iter().any(|command| wants_headers(command))).await;
        a_moment().await;
        assert_eq!(parcel.letters(View::Inbox).await, [2, 1, 0]);
        let asked = fake.world().log.iter().filter(|command| wants_headers(command)).count();
        assert!(asked < 20, "{asked} questions to a server in trouble");
        fake.script(|_| Twist::Normal);
        parcel.shows(View::Inbox, &(0..40).rev().collect::<Vec<_>>()).await;
        parcel.settled().await;
        assert_eq!(parcel.announced(37).await.len(), 37);
        assert_eq!(parcel.boxes.state("ana"), Some(AccountState::Ready));
    }
}

#[tokio::test]
async fn trouble_during_the_first_download_leaves_no_gaps() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..700, "\\Seen");
    fake.world().put("Archive", 700..710, "\\Seen");
    let mut asked = 0;
    fake.script(move |command| {
        asked += usize::from(wants_headers(command));
        // The first question to the archive falls into it as well.
        if wants_headers(command) && (3..12).contains(&asked) { Twist::No(TROUBLE) } else { Twist::Normal }
    });
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, (0..700).rev().collect::<Vec<_>>());
    assert_eq!(parcel.letters(View::Archive).await, (700..710).rev().collect::<Vec<_>>());
}

#[tokio::test]
async fn a_mail_that_the_server_cannot_read_waits_alone() {
    let (fake, parcel) = ready("IDLE MOVE UIDPLUS").await;
    fake.change(|world| world.put("INBOX", 3..8, ""));
    let bad = fake.world().uid("INBOX", 5);
    let tries = Arc::new(AtomicUsize::new(0));
    let count = tries.clone();
    fake.script(move |command| {
        let set = command.split(' ').nth(2).unwrap_or_default();
        let hit = wants_headers(command) && server::within(set, bad, 0);
        count.fetch_add(usize::from(hit), Ordering::Relaxed);
        if hit { Twist::No("[SERVERBUG] Internal error occurred.") } else { Twist::Normal }
    });
    parcel.shows(View::Inbox, &[7, 6, 4, 3, 2, 1, 0]).await;
    fake.change(|world| world.put("INBOX", [8], ""));
    parcel.shows(View::Inbox, &[8, 7, 6, 4, 3, 2, 1, 0]).await;
    a_moment().await;
    let tries = tries.load(Ordering::Relaxed);
    assert!((2..20).contains(&tries), "asked {tries} times");
    fake.script(|_| Twist::Normal);
    parcel.shows(View::Inbox, &(0..9).rev().collect::<Vec<_>>()).await;
    assert_eq!(parcel.announced(6).await.len(), 6, "it is still news");
}

#[tokio::test]
async fn trouble_at_the_sign_in_is_not_a_wrong_password() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", [0], "");
    fake.world().welcomes = ["NO [SERVERBUG] Server error, please try again later", "NO Server Unavailable. 15"].into();
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, [0]);
    let states = parcel.boxes.states("ana");
    assert!(states.contains(&AccountState::Offline) && !states.contains(&AccountState::SignInNeeded), "{states:?}");
}

#[tokio::test]
async fn a_refused_token_is_renewed_once() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().welcomes = ["NO AUTHENTICATE failed."].into();
    let boxes = Boxes::new(&[("ana", fake.port)]);
    boxes.tokens.store(true, Ordering::Relaxed);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    assert_eq!(boxes.forgotten.load(Ordering::Relaxed), 1);
    assert!(!boxes.states("ana").contains(&AccountState::SignInNeeded));

    fake.world().password_works = false;
    fake.world().sign_ins = 0;
    boxes.renew("ana");
    until("the refusal", async || boxes.state("ana") == Some(AccountState::SignInNeeded)).await;
    a_moment().await;
    assert_eq!((fake.world().sign_ins, boxes.forgotten.load(Ordering::Relaxed)), (2, 2));
}

#[tokio::test]
async fn a_new_password_is_noticed_without_many_tries() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let pace = Pace { steady: Duration::from_millis(100), round: Duration::from_millis(500), ..pace() };
    let parcel = Parcel::with(&boxes, Db::in_memory().unwrap(), pace).await;
    parcel.settled().await;
    until("the second connection", async || fake.world().commands("IDLE") > 0).await;
    a_moment().await;
    // Only the second connection ends, and cannot come back.
    fake.world().password_works = false;
    fake.world().sign_ins = 0;
    fake.change(|world| world.hangs_up = true);
    until("the refusal", async || boxes.state("ana") == Some(AccountState::SignInNeeded)).await;
    a_moment().await;
    assert_eq!(fake.world().sign_ins, 3, "two of the second connection and one of the first");
    assert!(!boxes.states("ana").contains(&AccountState::Offline));
}

#[tokio::test]
async fn a_refused_password_that_may_also_be_a_switch_is_not_tried_forever() {
    const YANDEX: &str = "NO [AUTHENTICATIONFAILED] AUTHENTICATE invalid credentials or IMAP is disabled, sc=x1";
    let fake = plain("IDLE MOVE UIDPLUS").await;
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let pace = Pace { steady: Duration::from_millis(100), round: Duration::from_millis(500), ..pace() };
    let parcel = Parcel::with(&boxes, Db::in_memory().unwrap(), pace).await;
    parcel.settled().await;
    until("the second connection", async || fake.world().commands("IDLE") > 0).await;
    a_moment().await;
    fake.world().welcomes = [YANDEX; 100].into();
    fake.world().sign_ins = 0;
    fake.change(|world| world.hangs_up = true);
    until("the refusal", async || boxes.state("ana") == Some(AccountState::SignInNeeded)).await;
    a_moment().await;
    assert_eq!(fake.world().sign_ins, 3, "two of the second connection and one of the first");
}

#[tokio::test]
async fn one_connection_is_enough() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().welcomes = ["OK welcome", "NO Login failed"].into();
    fake.world().password_works = false;
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let pace = Pace { poll: Duration::from_millis(100), ..pace() };
    let parcel = Parcel::with(&boxes, Db::in_memory().unwrap(), pace).await;
    until("the second connection", async || fake.world().sign_ins == 2).await;
    fake.change(|world| world.put("INBOX", [0], ""));
    parcel.shows(View::Inbox, &[0]).await;
    a_moment().await;
    assert_eq!(fake.world().sign_ins, 2, "another try could lock the mailbox");
    assert_eq!(boxes.states("ana"), [AccountState::Syncing, AccountState::Ready]);
}

#[tokio::test]
async fn a_folder_that_did_not_open_once_is_tried_again() {
    let (fake, parcel) = ready("IDLE MOVE UIDPLUS").await;
    fake.world().put("Junk", 10..13, "");
    let mut refusals = 2;
    fake.script(move |command| {
        let hit = command.contains("SELECT \"Junk\"") && refusals > 0;
        refusals -= i32::from(hit);
        if hit { Twist::Refuse } else { Twist::Normal }
    });
    parcel.call("refresh", json!({})).await.unwrap();
    // Nobody asks a second time.
    parcel.shows(View::Spam, &[12, 11, 10]).await;
    let id = parcel.id(View::Spam, 10).await;
    parcel.mail.get(id).await.unwrap();
    parcel.move_to(id, "inbox").await;
    parcel.settled().await;
    assert_eq!(fake.world().letters("Junk"), [11, 12]);
}

#[tokio::test]
async fn nobody_waits_for_a_folder_that_lost_its_numbers() {
    let (fake, parcel) = ready("IDLE MOVE UIDPLUS").await;
    // Read only once it is asked for, so its text is not here.
    fake.change(|world| world.put("Archive", [5], "\\Seen"));
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.shows(View::Archive, &[5]).await;
    let id = parcel.id(View::Archive, 5).await;
    // It opens with new numbers, then the connection breaks, then it does not open anymore.
    let refusals = Arc::new(AtomicUsize::new(0));
    let (count, mut opened, mut lost) = (refusals.clone(), false, false);
    fake.script(move |command| {
        let archive = command.contains("SELECT \"Archive\"");
        if archive && opened {
            count.fetch_add(1, Ordering::Relaxed);
            return Twist::Refuse;
        }
        opened |= archive;
        if opened && !archive && !std::mem::replace(&mut lost, true) { Twist::Lose } else { Twist::Normal }
    });
    fake.count_anew("Archive");
    // Somebody has to look there again. The first look can be over by now.
    parcel.call("refresh", json!({})).await.unwrap();
    until("the refusal", async || refusals.load(Ordering::Relaxed) > 0).await;
    let answer = tokio::time::timeout(Duration::from_secs(5), parcel.mail.get(id)).await.expect("no answer");
    assert_eq!(answer.unwrap_err().code, ErrorCode::Timeout);
}

#[tokio::test]
async fn changes_survive_a_server_in_trouble() {
    let (fake, parcel) = ready("IDLE MOVE UIDPLUS").await;
    let refusals = Arc::new(AtomicUsize::new(0));
    let count = refusals.clone();
    fake.script(move |command| {
        let hit = ["UID MOVE", "UID STORE", "APPEND"].iter().any(|verb| command.starts_with(verb));
        count.fetch_add(usize::from(hit), Ordering::Relaxed);
        if hit { Twist::No(TROUBLE) } else { Twist::Normal }
    });
    let ids = [parcel.id(View::Inbox, 1).await, parcel.id(View::Inbox, 2).await];
    parcel.move_to(ids[0], "archive").await;
    parcel.call("mark", json!({ "ids": [ids[1]], "starred": true })).await.unwrap();
    let raw = b"From: ana@x.example\r\nSubject: Plans\r\n\r\nHello\r\n".to_vec();
    parcel.mail.store(&"ana".into(), FolderRole::Drafts, raw, None).await.unwrap();
    until("many refusals", async || refusals.load(Ordering::Relaxed) > 12).await;
    assert_eq!(parcel.letters(View::Inbox).await, [2, 0]);
    assert!(parcel.row(View::Inbox, 2).await.starred && parcel.refused().is_empty());
    let before = refusals.load(Ordering::Relaxed);
    parcel.call("refresh", json!({})).await.unwrap();
    until("another try right away", async || refusals.load(Ordering::Relaxed) >= before + 3).await;

    fake.script(|_| Twist::Normal);
    parcel.settled().await;
    assert_eq!(fake.world().letters("INBOX"), [0, 2]);
    assert_eq!(fake.world().letters("Archive"), [1]);
    assert_eq!(fake.world().flags_of("INBOX", 2), "\\Flagged");
    assert_eq!(fake.world().folder("Drafts").mails.len(), 1);
    assert!(parcel.refused().is_empty());
}

#[tokio::test]
async fn the_old_copy_of_a_move_goes_in_the_end() {
    let (fake, parcel) = ready("IDLE UIDPLUS").await;
    let mut refusals = 4;
    fake.script(move |command| {
        let hit = command.contains("\\Deleted") && refusals > 0;
        refusals -= i32::from(hit);
        if hit { Twist::Refuse } else { Twist::Normal }
    });
    let id = parcel.id(View::Inbox, 1).await;
    parcel.move_to(id, "bin").await;
    until("the second folder", async || fake.world().letters("Trash") == [1]).await;
    until("the first folder", async || fake.world().letters("INBOX") == [0, 2]).await;
    parcel.settled().await;
    assert_eq!((parcel.letters(View::Inbox).await, parcel.letters(View::Bin).await), (vec![2, 0], vec![1]));
}

#[tokio::test]
async fn a_refused_emptying_brings_everything_back() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("Junk", 0..180, "");
    fake.script(|command| match command {
        _ if command.contains("\\Deleted") => Twist::Refuse,
        // Slow enough that most of it is not loaded yet.
        _ if wants_headers(command) => Twist::Wait(Duration::from_millis(300)),
        _ => Twist::Normal,
    });
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    until("numbers without headers", async || {
        parcel
            .db
            .run(|tx| tx.query_row("SELECT EXISTS (SELECT 1 FROM mail_rest)", [], |row| row.get::<_, bool>(0)))
            .await
            .unwrap()
    })
    .await;
    parcel.call("empty", json!({ "view": "spam" })).await.unwrap();
    assert!(parcel.list(View::Spam).await.is_empty());
    until("the refusal", async || !parcel.refused().is_empty()).await;
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Spam).await, (0..180).rev().collect::<Vec<_>>());
}

#[tokio::test]
async fn a_mail_without_first_words_may_be_gone() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..320, "\\Seen");
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    parcel.settled().await;
    // Another program deletes one that Parcel only knows by its header, and Parcel hears nothing of it.
    fake.world().remove("INBOX", 5);
    // Reading the list asks for the words that are missing. Without an answer it would do so again and again.
    parcel.shows(View::Inbox, &(0..320).rev().filter(|letter| *letter != 5).collect::<Vec<_>>()).await;
}

/// Sizes are the same for all mails with this many letters in the text.
fn draft(day: i64, text: &str) -> Vec<u8> {
    let head = format!("Date: {}\r\nMessage-ID: <offer@x.example>\r\nFrom: ana@x.example\r\n", date(day).replace('-', " "));
    format!("{head}Subject: Offer\r\n\r\n{text}\r\n").into_bytes()
}

#[tokio::test]
async fn the_same_message_id_is_not_the_same_mail() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    let machine = |letter| mail(letter, "Message-ID: <always@the.same>\r\nFrom: Scanner <scan@y.example>\r\n");
    {
        let mut world = fake.world();
        world.put_mail("INBOX", 1, machine(1), "");
        world.put_mail("INBOX", 2, machine(2), "");
        world.put_mail("Drafts", 3, draft(3, "100 euros"), "\\Draft");
    }
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    parcel.settled().await;
    fake.change(|world| world.remove("INBOX", 1));
    parcel.shows(View::Inbox, &[2]).await;
    let row = parcel.row(View::Inbox, 2).await;
    assert!(row.snippet.contains("letter 2"), "{}", row.snippet);
    parcel.move_to(row.id, "bin").await;
    parcel.settled().await;
    assert_eq!(fake.world().letters("Trash"), [2]);

    // Another program saves the draft again. It has the same Message-ID, and not even another size.
    parcel.mail.get(parcel.id(View::Drafts, 3).await).await.unwrap();
    fake.change(|world| {
        world.remove("Drafts", 3);
        world.put_mail("Drafts", 4, draft(4, "250 euros"), "\\Draft");
    });
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.shows(View::Drafts, &[4]).await;
    let open = parcel.mail.get(parcel.id(View::Drafts, 4).await).await.unwrap();
    assert!(open.row.snippet.contains("250 euros"), "{}", open.row.snippet);
    assert!(serde_json::to_string(&open.body).unwrap().contains("250 euros"));
}

#[tokio::test]
async fn old_mail_that_comes_back_is_no_news() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", [0, 1, 2000], "");
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    parcel.settled().await;
    // Another program puts it into a folder that Parcel does not know, and takes it out again.
    fake.change(|world| world.remove("INBOX", 1));
    parcel.shows(View::Inbox, &[2000, 0]).await;
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    fake.change(|world| world.put("INBOX", [1], ""));
    parcel.shows(View::Inbox, &[2000, 1, 0]).await;
    // This one only took a little longer than the newest.
    fake.change(|world| world.put("INBOX", [1900], ""));
    parcel.shows(View::Inbox, &[2000, 1900, 1, 0]).await;
    parcel.settled().await;
    assert_eq!(parcel.announced(1).await, [parcel.id(View::Inbox, 1900).await]);
    // After a long time without a connection the oldest of the new ones is loaded last.
    fake.change(|world| world.put("INBOX", (3000..5000).step_by(20), ""));
    assert_eq!(parcel.announced(101).await.len(), 101);
}

/// The first test app was handed out with the first step only.
#[tokio::test]
async fn an_older_database_goes_on() {
    let (fake, parcel) = ready("IDLE MOVE UIDPLUS").await;
    let db = Db::in_memory().unwrap();
    db.migrate("mail", &parcel.mail.migrations()[..1]).unwrap();
    let (boxes, date) = (parcel.boxes.clone(), parcel.row(View::Inbox, 0).await.date);
    parcel.close().await;
    // One mail as it is, one that was archived without a connection, and one whose header is still missing.
    let rows = format!(
        "INSERT INTO mail_boxes VALUES ('ana');
         INSERT INTO mail_folders (id, account, role, name, everything, validity, next_uid)
             VALUES (1, 'ana', 'inbox', 'INBOX', 0, 70, 8);
         INSERT INTO mails VALUES
             (1, 'ana', 'inbox', 1, 0, 0, 1, 5, NULL, 1, '0@y.example', NULL, '', {date}, 0, 'Bea', '', '[]', '', '', 0, 1, 600),
             (2, 'ana', 'archive', 1, 0, 0, 1, 6, NULL, 1, '1@y.example', NULL, '', {}, 0, 'Bea', '', '[]', '', '', 0, 1, 602);
         INSERT INTO mail_queue (mail, account) VALUES (2, 'ana');
         INSERT INTO mail_rest (folder, uid, state) VALUES (1, 7, 0);",
        date + 60_000
    );
    db.run(move |tx| tx.execute_batch(&rows)).await.unwrap();
    let parcel = Parcel::with(&boxes, db, pace()).await;
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, [2, 0]);
    assert_eq!((parcel.id(View::Inbox, 0).await, parcel.id(View::Archive, 1).await), (1, 2));
    assert_eq!(fake.world().letters("Archive"), [1]);
    fake.change(|world| world.put("INBOX", [3], ""));
    parcel.shows(View::Inbox, &[3, 2, 0]).await;
}

#[tokio::test]
async fn nothing_happens_to_mail_that_is_gone() {
    let (fake, parcel) = ready("IDLE MOVE UIDPLUS").await;
    let id = parcel.id(View::Inbox, 1).await;
    for (method, params) in [("move", json!({ "ids": [98, 99], "to": "bin" })), ("erase", json!({ "ids": [98] }))] {
        assert_eq!(parcel.call(method, params).await.unwrap_err().code, ErrorCode::NotFound, "{method}");
    }
    parcel.call("mark", json!({ "ids": [98], "starred": true })).await.unwrap();
    parcel.call("move", json!({ "ids": [98, id], "to": "bin" })).await.unwrap();
    parcel.call("erase", json!({ "ids": [98, id] })).await.unwrap();
    parcel.settled().await;
    assert_eq!(fake.world().letters("INBOX"), [0, 2]);
    assert_eq!(parcel.list(View::Inbox).await.iter().map(number).collect::<Vec<_>>(), [2, 0]);
}

#[tokio::test]
async fn a_removed_mailbox_leaves_no_words_behind() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..30, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let folder = tempfile::tempdir().unwrap();
    let parcel = Parcel::with(&boxes, Db::open(&folder.path().join("test.db")).unwrap(), pace()).await;
    parcel.settled().await;
    let found = || {
        let files = std::fs::read_dir(folder.path()).unwrap().map(|file| std::fs::read(file.unwrap().path()).unwrap());
        files.filter(|bytes| bytes.windows(11).any(|part| part == b"bea@y.examp")).count()
    };
    assert!(found() > 0);
    boxes.remove("ana");
    until("nothing left", async || found() == 0).await;
}

#[tokio::test]
async fn another_kind_of_server_counts_other_sizes() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..100, "\\Seen");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let (starred, archived) = (parcel.id(View::Inbox, 1).await, parcel.id(View::Inbox, 2).await);
    // The mailbox moves to another server while there is no connection.
    let offline = Arc::new(AtomicBool::new(true));
    let gone = offline.clone();
    fake.script(move |_| if gone.load(Ordering::Relaxed) { Twist::Lose } else { Twist::Normal });
    fake.world().rewrite("INBOX", |raw| [raw, b"\r\n\r\n"].concat());
    fake.count_anew("INBOX");
    parcel.call("mark", json!({ "ids": [starred], "starred": true })).await.unwrap();
    parcel.move_to(archived, "archive").await;
    offline.store(false, Ordering::Relaxed);
    until("both changes", async || {
        let world = fake.world();
        world.letters("Archive") == [2] && world.flags_of("INBOX", 1) == "\\Flagged \\Seen"
    })
    .await;
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, (0..100).rev().filter(|letter| *letter != 2).collect::<Vec<_>>());
    assert_eq!((parcel.id(View::Inbox, 1).await, parcel.id(View::Archive, 2).await), (starred, archived));
}

/// Pauses that relate to each other as the real ones do.
fn real_ratio() -> Pace {
    Pace { refusal: Duration::from_millis(100), round: Duration::from_millis(1500), ..pace() }
}

#[tokio::test]
async fn mail_keeps_its_place_while_its_header_is_refused() {
    // All numbers change, or the server does not tell the number of a mail that was moved.
    for (abilities, anew) in [("IDLE MOVE UIDPLUS", true), ("IDLE MOVE", false)] {
        let fake = plain(abilities).await;
        fake.world().put("INBOX", 0..3, "");
        let parcel = Parcel::with(&Boxes::new(&[("ana", fake.port)]), Db::in_memory().unwrap(), real_ratio()).await;
        parcel.settled().await;
        let id = parcel.id(View::Inbox, 1).await;
        fake.script(move |command| match command {
            _ if command.contains("HEADER.FIELDS") => Twist::No(TROUBLE),
            _ if anew && command.starts_with("UID MOVE") => Twist::No(TROUBLE),
            _ => Twist::Normal,
        });
        parcel.move_to(id, "archive").await;
        if anew {
            fake.count_anew("INBOX");
        }
        for _ in 0..40 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            assert_eq!((parcel.letters(View::Inbox).await, parcel.letters(View::Archive).await), (vec![2, 0], vec![1]));
        }
        if !anew {
            // It was moved before its text was needed again, so forget that it was loaded ahead.
            parcel.db.run(|tx| tx.execute("DELETE FROM mail_texts", [])).await.unwrap();
            let answer = tokio::time::timeout(Duration::from_secs(5), parcel.mail.get(id)).await.expect("no answer");
            assert_eq!(answer.unwrap_err().code, ErrorCode::Timeout);
        }
        fake.script(|_| Twist::Normal);
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
        assert_eq!(parcel.id(View::Archive, 1).await, id);
        assert_eq!((fake.world().letters("INBOX"), parcel.refused()), (vec![0, 2], vec![]));
    }
}

#[tokio::test]
async fn mail_that_is_only_marked_as_deleted_is_still_erased() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("Trash", 0..3, "");
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    parcel.settled().await;
    fake.script(|command| if command.starts_with("UID EXPUNGE") { Twist::No(TROUBLE) } else { Twist::Normal });
    parcel.call("empty", json!({ "view": "bin" })).await.unwrap();
    until("the mark", async || fake.world().alive("Trash").is_empty()).await;
    // A look at the bin finds the marks from Parcel itself.
    let before = fake.world().commands("UID FETCH");
    parcel.call("refresh", json!({})).await.unwrap();
    until("the look", async || fake.world().commands("UID FETCH") > before).await;
    a_moment().await;
    a_moment().await;
    fake.script(|_| Twist::Normal);
    until("an empty bin", async || fake.world().letters("Trash").is_empty()).await;
    parcel.settled().await;
    assert!(parcel.list(View::Bin).await.is_empty() && parcel.refused().is_empty());
}

#[tokio::test]
async fn a_draft_that_waits_is_not_the_one_of_another_program() {
    for offline in [false, true] {
        let fake = plain("IDLE MOVE UIDPLUS").await;
        fake.world().put_mail("Drafts", 3, draft(3, "100 euros"), "\\Draft");
        let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
        parcel.settled().await;
        let old = parcel.id(View::Drafts, 3).await;
        let trouble = Arc::new(AtomicBool::new(true));
        let troubled = trouble.clone();
        fake.script(move |command| match troubled.load(Ordering::Relaxed) {
            true if offline => Twist::Lose,
            true if command.starts_with("APPEND") => Twist::No(TROUBLE),
            _ => Twist::Normal,
        });
        if offline {
            fake.throw_everybody_out();
        }
        parcel.mail.store(&"ana".into(), FolderRole::Drafts, draft(5, "250 euros"), Some(old)).await.unwrap();
        fake.change(|world| {
            world.put_mail("Drafts", 4, draft(4, "300 euros"), "\\Draft");
        });
        if !offline {
            parcel.call("refresh", json!({})).await.unwrap();
            until("the other draft", async || parcel.letters(View::Drafts).await == [5, 4]).await;
        }
        a_moment().await;
        trouble.store(false, Ordering::Relaxed);
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
        assert_eq!(fake.world().letters("Drafts"), [4, 5]);
        let shown: Vec<_> = parcel.list(View::Drafts).await.into_iter().map(|row| row.snippet).collect();
        assert_eq!(shown, ["250 euros", "300 euros"]);
    }
}

#[tokio::test]
async fn time_without_parcel_is_no_trouble_of_the_server() {
    let (fake, parcel) = ready("IDLE MOVE UIDPLUS").await;
    fake.script(|command| if command.starts_with("UID MOVE") { Twist::No(TROUBLE) } else { Twist::Normal });
    parcel.move_to(parcel.id(View::Inbox, 1).await, "archive").await;
    until("a refusal", async || fake.world().commands("UID MOVE") > 0).await;
    a_moment().await;
    // Over the weekend the computer is off.
    let boxes = parcel.boxes.clone();
    let db = parcel.close().await;
    db.run(|tx| tx.execute("UPDATE mail_queue SET since = since - 200000000, due = due - 200000000", [])).await.unwrap();
    let before = fake.world().commands("UID MOVE");
    let parcel = Parcel::with(&boxes, db, pace()).await;
    until("one more refusal", async || fake.world().commands("UID MOVE") > before).await;
    a_moment().await;
    fake.script(|_| Twist::Normal);
    until("the move", async || fake.world().letters("Archive") == [1]).await;
    assert!(parcel.refused().is_empty());
}

#[tokio::test]
async fn the_limits_of_gmail_pass() {
    let (fake, parcel) = ready("IDLE MOVE UIDPLUS").await;
    let words = "[OVERQUOTA] Account exceeded command or bandwidth limits. (Failure)";
    fake.script(move |command| if command.starts_with("UID MOVE") { Twist::No(words) } else { Twist::Normal });
    parcel.move_to(parcel.id(View::Inbox, 1).await, "archive").await;
    until("many refusals", async || fake.world().commands("UID MOVE") > 4).await;
    fake.script(|_| Twist::Normal);
    until("the move", async || fake.world().letters("Archive") == [1]).await;
    assert!(parcel.refused().is_empty());
}

#[tokio::test]
async fn a_second_copy_does_not_follow_while_nobody_knows_of_the_first() {
    for closed in ["SELECT \"Trash\"", "SELECT \"INBOX\""] {
        let (fake, parcel) = ready("IDLE UIDPLUS").await;
        let id = parcel.id(View::Inbox, 1).await;
        let (mut copied, mut refusals) = (false, 2);
        fake.script(move |command| {
            if command.starts_with("UID COPY") && !std::mem::replace(&mut copied, true) {
                return Twist::LoseAnswer;
            }
            let hit = copied && refusals > 0 && command.starts_with(closed);
            refusals -= i32::from(hit);
            if hit { Twist::No(TROUBLE) } else { Twist::Normal }
        });
        parcel.move_to(id, "bin").await;
        until("the end", async || fake.world().letters("INBOX") == [0, 2]).await;
        parcel.settled().await;
        parcel.call("refresh", json!({})).await.unwrap();
        parcel.settled().await;
        assert_eq!(fake.world().letters("Trash"), [1], "{closed}");
        assert_eq!(parcel.id(View::Bin, 1).await, id);
    }
}
