//! Mail that waits and comes back, and what the server and other programs do meanwhile.

mod mail_support;
#[path = "mail_support/fake.rs"]
mod server;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mail_support::{Boxes, Parcel, a_moment, number, pace, until};
use parcel_core::features::mail::{MailFeature, Pace};
use parcel_core::model::{AccountState, ErrorCode, Event, FolderRole, MailId, View};
use parcel_core::{Context, Db, Feature, MemorySecrets, OauthClients, Platform};
use serde_json::json;
use server::{Fake, Twist, plain};

const MODERN: &str = "IDLE MOVE UIDPLUS";
const HOUR: i64 = 3_600_000;

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64
}

/// Looks at the clock so often that a jump of it is noticed at once.
fn quick() -> Pace {
    Pace { glance: Duration::from_millis(40), ..pace() }
}

/// A test cannot turn the clock, so the mails that wait get another time.
async fn let_time_pass(db: &Db, millis: i64) {
    db.run(move |tx| tx.execute("UPDATE mails SET snoozed = snoozed - ?1", [millis])).await.unwrap();
}

/// Sends mails away for so many milliseconds. Answers with the time at which they come back.
async fn snooze(parcel: &Parcel, ids: &[MailId], millis: i64) -> i64 {
    let until = now() + millis;
    parcel.call("snooze", json!({ "ids": ids, "until": until })).await.unwrap();
    until
}

/// The inbox has the letters 0 to 3 and the archive 10 and 11. Everything was read but 0 and 2.
async fn ready(abilities: &'static str) -> (Fake, Parcel) {
    let fake = plain(abilities).await;
    {
        let mut world = fake.world();
        world.put("INBOX", [0, 2], "");
        world.put("INBOX", [1, 3], "\\Seen");
        world.put("Archive", [10, 11], "\\Seen");
    }
    let parcel = Parcel::with(&Boxes::new(&[("ana", fake.port)]), Db::in_memory().unwrap(), quick()).await;
    parcel.settled().await;
    (fake, parcel)
}

#[tokio::test]
async fn a_mail_goes_out_of_sight_and_comes_back_on_top() {
    let (fake, parcel) = ready(MODERN).await;
    let id = parcel.id(View::Inbox, 2).await;
    parcel.call("mark", json!({ "ids": [id], "unread": false })).await.unwrap();
    parcel.settled().await;
    parcel.call("mark", json!({ "ids": [id], "unread": true })).await.unwrap();
    parcel.settled().await;
    let time = snooze(&parcel, &[id], HOUR).await;
    assert_eq!(parcel.letters(View::Inbox).await, [3, 1, 0]);
    assert_eq!(parcel.row(View::Snoozed, 2).await.snoozed, Some(time));
    assert_eq!((parcel.count("ana", View::Inbox).await, parcel.count("ana", View::Snoozed).await), ((3, 1), (1, 1)));
    assert_eq!(parcel.boxes.unread("ana"), Some(1), "nobody has to look for unread mail that is not there");
    assert_eq!(parcel.mail.wake_at().await.unwrap(), Some(time));

    // What a person does with it meanwhile reaches the server, and it goes on waiting.
    let read = parcel.call("read_all", json!({ "view": "inbox" })).await.unwrap();
    assert_eq!(read, json!([parcel.id(View::Inbox, 0).await]));
    parcel.call("mark", json!({ "ids": [id], "unread": false, "starred": true })).await.unwrap();
    assert_eq!(parcel.letters(View::Starred).await, [2]);
    parcel.settled().await;
    assert_eq!(fake.world().flags_of("INBOX", 2), "\\Flagged \\Seen");
    assert_eq!(parcel.letters(View::Snoozed).await, [2]);
    assert!(parcel.arrived().is_empty());

    let before = now();
    let_time_pass(&parcel.db, HOUR).await;
    parcel.shows(View::Inbox, &[2, 3, 1, 0]).await;
    let row = parcel.row(View::Inbox, 2).await;
    assert!(row.unread && row.starred && row.snoozed.is_none() && row.id == id);
    assert!((before..=now()).contains(&row.back.unwrap()));
    assert_eq!(parcel.announced(1).await, [id]);
    assert_eq!(parcel.boxes.unread("ana"), Some(1));
    assert!(parcel.list(View::Snoozed).await.is_empty());
    assert_eq!(parcel.mail.wake_at().await.unwrap(), None);
    parcel.settled().await;
    assert_eq!(fake.world().flags_of("INBOX", 2), "\\Flagged");
    assert_eq!(fake.world().commands("UID MOVE"), 0);

    // Newer mail stands above it, and after a restart it is where it was.
    let parcel = Parcel::with(&parcel.boxes.clone(), parcel.close().await, pace()).await;
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, [2, 3, 1, 0]);
    // It can wait once more.
    snooze(&parcel, &[id], 100).await;
    assert_eq!(parcel.letters(View::Inbox).await, [3, 1, 0]);
    parcel.shows(View::Inbox, &[2, 3, 1, 0]).await;
    assert!(parcel.row(View::Inbox, 2).await.back > row.back);
}

#[tokio::test]
async fn archived_mail_comes_back_to_the_inbox() {
    for abilities in [MODERN, "IDLE"] {
        let (fake, parcel) = ready(abilities).await;
        let id = parcel.id(View::Archive, 10).await;
        // Its text is loaded meanwhile, so that it opens without a connection when it comes back.
        snooze(&parcel, &[id], HOUR).await;
        assert_eq!(parcel.letters(View::Archive).await, [11]);
        assert_eq!(parcel.count("ana", View::Archive).await, (1, 0));
        let texts = "SELECT count(*) FROM mail_texts WHERE mail = ?1";
        until("the text", async || {
            parcel.db.run(move |tx| tx.query_row(texts, [id], |row| row.get::<_, i64>(0))).await.unwrap() == 1
        })
        .await;
        let_time_pass(&parcel.db, HOUR).await;
        parcel.shows(View::Inbox, &[10, 3, 2, 1, 0]).await;
        parcel.settled().await;
        assert_eq!(parcel.id(View::Inbox, 10).await, id);
        let world = fake.world();
        assert!(world.letters("INBOX").contains(&10) && world.flags_of("INBOX", 10).is_empty());
        assert_eq!(world.alive("Archive"), [(11, "\\Seen".into())]);
    }
}

#[tokio::test]
async fn at_gmail_the_inbox_is_a_label() {
    const ALL: &str = "[Gmail]/All Mail";
    let folders = [("INBOX", ""), (ALL, "\\All"), ("[Gmail]/Trash", "\\Trash")];
    let fake = Fake::start("IDLE MOVE UIDPLUS X-GM-EXT-1", &folders).await;
    fake.world().put("INBOX", 0..3, "\\Seen");
    fake.world().put(ALL, [10, 11], "\\Seen");
    let parcel = Parcel::with(&Boxes::new(&[("ana", fake.port)]), Db::in_memory().unwrap(), quick()).await;
    parcel.settled().await;
    let ids = [parcel.id(View::Archive, 10).await, parcel.id(View::Inbox, 1).await];
    snooze(&parcel, &ids, HOUR).await;
    assert_eq!((parcel.letters(View::Archive).await, parcel.letters(View::Inbox).await), (vec![11], vec![2, 0]));
    parcel.settled().await;
    assert_eq!(fake.world().letters("INBOX"), [0, 1, 2], "the server hears nothing");
    let_time_pass(&parcel.db, HOUR).await;
    parcel.shows(View::Inbox, &[10, 1, 2, 0]).await;
    parcel.settled().await;
    assert_eq!(fake.world().letters("INBOX"), [0, 1, 2, 10]);
    assert_eq!(fake.world().flags_of("INBOX", 10), "");
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, [10, 1, 2, 0]);
    assert_eq!(parcel.letters(View::Archive).await, [11], "and nothing shows twice");

    // Another program archives one, and takes another one out of the archive. Both are done with waiting.
    let ids = [parcel.id(View::Inbox, 2).await, parcel.id(View::Archive, 11).await];
    snooze(&parcel, &ids, HOUR).await;
    fake.change(|world| {
        world.remove("INBOX", 2);
        let uid = world.uid(ALL, 11);
        world.copy(ALL, uid, "INBOX");
    });
    parcel.shows(View::Archive, &[2]).await;
    parcel.shows(View::Inbox, &[10, 1, 11, 0]).await;
    assert!(parcel.list(View::Snoozed).await.is_empty());

    // All numbers change, which is no reason to come back early.
    let id = parcel.id(View::Archive, 2).await;
    snooze(&parcel, &[id], HOUR).await;
    fake.count_anew(ALL);
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    assert_eq!(parcel.id(View::Snoozed, 2).await, id);
}

#[tokio::test]
async fn undo_leaves_no_trace() {
    let (fake, parcel) = ready(MODERN).await;
    let ids = [parcel.id(View::Inbox, 1).await, parcel.id(View::Inbox, 2).await, parcel.id(View::Archive, 11).await];
    let before = (parcel.list(View::Inbox).await, parcel.list(View::Archive).await);
    let later = snooze(&parcel, &ids, 2 * HOUR).await;
    let sooner = snooze(&parcel, &ids[..1], HOUR).await;
    assert_eq!(parcel.letters(View::Snoozed).await, [1, 2, 11], "what comes back next is first");
    assert!(sooner < later);
    let sent = fake.world().log.len();
    parcel.call("snooze", json!({ "ids": ids })).await.unwrap();
    assert_eq!((parcel.list(View::Inbox).await, parcel.list(View::Archive).await), before);
    assert_eq!(parcel.mail.wake_at().await.unwrap(), None);
    a_moment().await;
    let world = fake.world();
    assert!(!world.log[sent..].iter().any(|command| command.contains("STORE") || command.contains("MOVE")));
    assert!(parcel.arrived().is_empty());
}

#[tokio::test]
async fn only_received_mail_waits() {
    let fake = plain(MODERN).await;
    {
        let mut world = fake.world();
        world.put("INBOX", [0], "");
        for (letter, folder) in ["Drafts", "Sent", "Junk", "Trash"].into_iter().enumerate() {
            world.put(folder, [letter as i64 + 1], "\\Seen");
        }
        // An own mail that somebody archived.
        let own = mail_support::mail(5, "Message-ID: <5@x.example>\r\nFrom: ana@x.example\r\n");
        world.put_mail("Archive", 5, own, "\\Seen");
    }
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    parcel.settled().await;
    let mut ids = vec![];
    for view in [View::Drafts, View::Sent, View::Spam, View::Bin, View::Archive] {
        ids.extend(parcel.list(view).await.iter().map(|row| row.id));
    }
    assert_eq!(ids.len(), 5);
    snooze(&parcel, &ids, HOUR).await;
    assert!(parcel.list(View::Snoozed).await.is_empty());

    let id = parcel.id(View::Inbox, 0).await;
    for over in [now() - HOUR, now() - 1, 0, -5] {
        let error = parcel.call("snooze", json!({ "ids": [id], "until": over })).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::BadRequest);
    }
    let error = parcel.call("snooze", json!({ "ids": [999], "until": now() + HOUR })).await.unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
    assert_eq!(parcel.letters(View::Inbox).await, [0]);

    // A note to oneself that lies in the inbox waits like all the others there.
    let own = parcel.id(View::Archive, 5).await;
    parcel.move_to(own, "inbox").await;
    parcel.settled().await;
    snooze(&parcel, &[own], HOUR).await;
    assert_eq!((parcel.letters(View::Snoozed).await, parcel.letters(View::Inbox).await), (vec![5], vec![0]));
    snooze(&parcel, &[own], 200).await;
    parcel.shows(View::Inbox, &[5, 0]).await;
}

#[tokio::test]
async fn moving_ends_the_waiting() {
    let (fake, parcel) = ready(MODERN).await;
    let (one, two, ten) = (parcel.id(View::Inbox, 1).await, parcel.id(View::Inbox, 2).await, parcel.id(View::Archive, 10).await);
    snooze(&parcel, &[one, two, ten], HOUR).await;
    parcel.move_to(one, "inbox").await;
    parcel.move_to(two, "bin").await;
    parcel.move_to(ten, "archive").await;
    let check = async || {
        assert_eq!(parcel.letters(View::Inbox).await, [3, 1, 0]);
        assert_eq!((parcel.letters(View::Bin).await, parcel.letters(View::Archive).await), (vec![2], vec![11, 10]));
        assert!(parcel.list(View::Snoozed).await.is_empty());
    };
    check().await;
    parcel.settled().await;
    let_time_pass(&parcel.db, HOUR).await;
    a_moment().await;
    check().await;
    assert!(!parcel.row(View::Inbox, 1).await.unread);
    assert!(parcel.arrived().is_empty());
    assert_eq!(fake.world().letters("Trash"), [2]);
}

#[tokio::test]
async fn other_programs_move_a_mail_that_waits() {
    let (fake, parcel) = ready(MODERN).await;
    let mut ids = vec![];
    for (view, letter) in [(View::Inbox, 0), (View::Inbox, 1), (View::Inbox, 2), (View::Inbox, 3), (View::Archive, 10)] {
        ids.push(parcel.id(view, letter).await);
    }
    snooze(&parcel, &ids, HOUR).await;
    assert_eq!(parcel.letters(View::Snoozed).await.len(), 5);
    fake.change(|world| {
        world.shift("INBOX", 0, "Archive");
        world.shift("INBOX", 1, "Trash");
        world.remove("INBOX", 2);
        world.set_flags("INBOX", 3, "\\Flagged");
        world.shift("Archive", 10, "INBOX");
    });
    // Whoever did that is done with waiting. Only the mail that nobody moved waits on.
    parcel.shows(View::Snoozed, &[3]).await;
    parcel.shows(View::Archive, &[11, 0]).await;
    parcel.shows(View::Bin, &[1]).await;
    parcel.shows(View::Inbox, &[10]).await;
    let row = parcel.row(View::Snoozed, 3).await;
    assert!(row.unread && row.starred);
    assert_eq!((parcel.id(View::Archive, 0).await, parcel.id(View::Bin, 1).await), (ids[0], ids[1]), "still the same mails");
    let_time_pass(&parcel.db, HOUR).await;
    parcel.shows(View::Inbox, &[3, 10]).await;
    parcel.settled().await;
    a_moment().await;
    assert_eq!(parcel.arrived(), [ids[3]]);
    let world = fake.world();
    assert_eq!((world.letters("Trash"), world.letters("INBOX")), (vec![1], vec![3, 10]));
}

#[tokio::test]
async fn a_mail_that_was_lost_waits_on() {
    let (fake, parcel) = ready(MODERN).await;
    let ids = [parcel.id(View::Inbox, 1).await, parcel.id(View::Archive, 10).await];
    let time = snooze(&parcel, &ids, HOUR).await;
    // Every mail gets a new number, and one goes on a trip through another folder.
    fake.count_anew("Archive");
    fake.change(|world| {
        world.shift("INBOX", 1, "Archive");
        world.shift("Archive", 1, "INBOX");
    });
    let uid = fake.world().uid("INBOX", 1);
    let place = "SELECT coalesce(max(uid), 0) FROM mails WHERE id = ?1";
    let id = ids[0];
    until("the new number", async || {
        parcel.db.run(move |tx| tx.query_row(place, [id], |row| row.get::<_, u32>(0))).await.unwrap() == uid
    })
    .await;
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.settled().await;
    let waiting: Vec<_> = parcel.list(View::Snoozed).await.iter().map(|row| (row.id, row.snoozed)).collect();
    assert_eq!(waiting, [(ids[0], Some(time)), (ids[1], Some(time))]);
    let_time_pass(&parcel.db, HOUR).await;
    until("both are back", async || parcel.letters(View::Inbox).await.len() == 5).await;
    parcel.settled().await;
    assert_eq!(fake.world().letters("INBOX").len(), 5);
    assert_eq!(parcel.arrivals(), [("ana".into(), ids.to_vec())]);
}

#[tokio::test]
async fn a_move_is_still_on_its_way() {
    // It comes back after the move, and in the middle of it.
    for after in [true, false] {
        let (fake, parcel) = ready(MODERN).await;
        let id = parcel.id(View::Inbox, 1).await;
        fake.script(
            |command| if command.starts_with("UID MOVE") { Twist::Wait(Duration::from_millis(300)) } else { Twist::Normal },
        );
        parcel.move_to(id, "archive").await;
        until("the command", async || fake.world().commands("UID MOVE") == 1).await;
        snooze(&parcel, &[id], HOUR).await;
        assert_eq!(parcel.letters(View::Archive).await, [11, 10]);
        if after {
            parcel.settled().await;
            assert!(fake.world().letters("Archive").contains(&1));
            assert_eq!(parcel.letters(View::Snoozed).await, [1], "the server only did what was asked before");
        }
        let_time_pass(&parcel.db, HOUR).await;
        parcel.shows(View::Inbox, &[1, 3, 2, 0]).await;
        parcel.settled().await;
        assert_eq!(parcel.id(View::Inbox, 1).await, id);
        assert_eq!(fake.world().letters("INBOX"), [0, 2, 3, 1]);
        assert_eq!(fake.world().flags_of("INBOX", 1), "");
        assert_eq!(parcel.arrived(), [id]);
    }

    // The server does not want to archive it. Then it is in the inbox as before, and nobody has to look for it.
    let (fake, parcel) = ready(MODERN).await;
    let id = parcel.id(View::Inbox, 1).await;
    fake.script(|command| if command.starts_with("UID MOVE") { Twist::Refuse } else { Twist::Normal });
    parcel.move_to(id, "archive").await;
    snooze(&parcel, &[id], HOUR).await;
    parcel.shows(View::Inbox, &[3, 2, 1, 0]).await;
    until("the word about it", async || parcel.refused() == [id]).await;
    assert!(parcel.list(View::Snoozed).await.is_empty());
}

#[tokio::test]
async fn a_mail_comes_back_without_a_connection() {
    for needs_sign_in in [false, true] {
        let (fake, parcel) = ready(MODERN).await;
        let id = parcel.id(View::Archive, 10).await;
        if needs_sign_in {
            fake.world().password_works = false;
        } else {
            fake.script(|_| Twist::Lose);
        }
        fake.throw_everybody_out();
        until("trouble", async || parcel.boxes.state("ana") != Some(AccountState::Ready)).await;
        snooze(&parcel, &[id], 200).await;
        parcel.shows(View::Inbox, &[10, 3, 2, 1, 0]).await;
        assert_eq!(parcel.announced(1).await, [id]);
        assert_eq!(fake.world().letters("INBOX"), [0, 2, 1, 3]);

        fake.world().password_works = true;
        fake.script(|_| Twist::Normal);
        parcel.boxes.renew("ana");
        until("the server knows", async || fake.world().letters("INBOX").contains(&10)).await;
        parcel.settled().await;
        assert_eq!(fake.world().flags_of("INBOX", 10), "");
        assert_eq!(parcel.arrived(), [id]);
    }
}

#[tokio::test]
async fn mails_that_are_due_together_are_one_piece_of_news() {
    let (ana, ben) = (plain(MODERN).await, plain(MODERN).await);
    ana.world().put("INBOX", 0..3, "\\Seen");
    ben.world().put("INBOX", 5..7, "\\Seen");
    let boxes = Boxes::new(&[("ana", ana.port), ("ben", ben.port)]);
    let parcel = Parcel::open(&boxes).await;
    parcel.settled().await;
    let ids: Vec<MailId> = parcel.list(View::Inbox).await.iter().rev().map(|row| row.id).collect();
    snooze(&parcel, &ids, 300).await;
    parcel.announced(5).await;
    let mut arrivals = parcel.arrivals();
    arrivals.iter_mut().for_each(|(_, ids)| ids.sort_unstable());
    let of = |letters: std::ops::Range<usize>| {
        let mut ids = ids[letters].to_vec();
        ids.sort_unstable();
        ids
    };
    assert_eq!(arrivals, [("ana".to_owned(), of(0..3)), ("ben".to_owned(), of(3..5))]);

    // With a mailbox its mail goes, whatever it waits for.
    snooze(&parcel, &ids, 700).await;
    boxes.remove("ben");
    until("the mail is gone", async || parcel.list(View::Snoozed).await.len() == 3).await;
    parcel.announced(5 + 3).await;
    a_moment().await;
    assert_eq!(parcel.arrived().len(), 5 + 3);
    assert_eq!(parcel.letters(View::Inbox).await.len(), 3);
}

#[tokio::test]
async fn mail_comes_back_after_parcel_was_closed() {
    let (fake, parcel) = ready(MODERN).await;
    let id = parcel.id(View::Archive, 10).await;
    snooze(&parcel, &[id], HOUR).await;
    let boxes = parcel.boxes.clone();
    let db = parcel.close().await;
    let_time_pass(&db, 2 * HOUR).await;

    // Whoever starts Parcel only listens afterwards, and hears of it all the same.
    let context = Context::new(db.clone(), Arc::new(MemorySecrets::default()), Platform::Desktop, OauthClients::default());
    let mail = MailFeature::with_pace(context.clone(), boxes, pace());
    mail.start().await.unwrap();
    let mut events = context.events();
    loop {
        match tokio::time::timeout(Duration::from_secs(10), events.recv()).await.unwrap().unwrap() {
            Event::MailArrived { account, ids } => break assert_eq!((account.as_str(), ids), ("ana", vec![id])),
            _ => continue,
        }
    }
    until("the server knows", async || fake.world().letters("INBOX").contains(&10)).await;
    mail.stop().await;
}

#[tokio::test]
async fn mail_that_was_moved_while_nobody_looked_is_no_news() {
    for (to, asleep) in [("Trash", false), ("Archive", false), ("", false), ("Trash", true), ("Archive", true), ("", true)] {
        let (fake, parcel) = ready(MODERN).await;
        let ids = [parcel.id(View::Inbox, 1).await, parcel.id(View::Inbox, 2).await];
        snooze(&parcel, &ids, HOUR).await;
        parcel.settled().await;
        // Nobody hears of this, neither when Parcel is closed nor when the computer sleeps.
        let change = || {
            let mut world = fake.world();
            if to.is_empty() { world.remove("INBOX", 1) } else { world.shift("INBOX", 1, to) }
        };
        let parcel = if asleep {
            change();
            let_time_pass(&parcel.db, 2 * HOUR).await;
            parcel
        } else {
            let boxes = parcel.boxes.clone();
            let db = parcel.close().await;
            change();
            let_time_pass(&db, 2 * HOUR).await;
            fake.script(
                |command| {
                    if command.starts_with("LIST") { Twist::Wait(Duration::from_millis(300)) } else { Twist::Normal }
                },
            );
            Parcel::with(&boxes, db, quick()).await
        };
        assert_eq!(parcel.announced(1).await, ids[1..], "{to}, asleep: {asleep}");
        parcel.settled().await;
        assert_eq!(parcel.arrived(), ids[1..], "{to}, asleep: {asleep}");
        assert_eq!(parcel.letters(View::Inbox).await, [2, 3, 0]);
        assert_eq!(
            (parcel.letters(View::Bin).await.len(), parcel.list(View::Snoozed).await.len()),
            (usize::from(to == "Trash"), 0)
        );
    }
}

#[tokio::test]
async fn a_mail_comes_back_although_an_answer_was_lost() {
    let (fake, parcel) = ready(MODERN).await;
    let id = parcel.id(View::Inbox, 1).await;
    let offline = Arc::new(AtomicBool::new(true));
    let (away, mut lost) = (offline.clone(), false);
    fake.script(move |command| match () {
        () if !lost && command.starts_with("UID MOVE") => {
            lost = true;
            Twist::LoseAnswer
        }
        () if lost && away.load(Ordering::Relaxed) => Twist::Lose,
        () => Twist::Normal,
    });
    parcel.move_to(id, "archive").await;
    until("trouble", async || parcel.boxes.state("ana") == Some(AccountState::Offline)).await;
    assert!(fake.world().letters("Archive").contains(&1));
    snooze(&parcel, &[id], 200).await;
    assert_eq!(parcel.announced(1).await, [id]);
    offline.store(false, Ordering::Relaxed);
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Inbox).await, [1, 3, 2, 0]);
    assert_eq!(fake.world().letters("INBOX"), [0, 2, 3, 1]);
    assert_eq!(fake.world().flags_of("INBOX", 1), "");
}

/// What Android does about every fifteen minutes and when the alarm rings.
#[tokio::test]
async fn a_phone_brings_mail_back_before_it_looks_for_new() {
    let (fake, parcel) = ready(MODERN).await;
    let ids = [parcel.id(View::Inbox, 1).await, parcel.id(View::Inbox, 2).await];
    snooze(&parcel, &ids[..1], HOUR).await;
    let time = snooze(&parcel, &ids[1..], 5 * HOUR).await;
    let boxes = parcel.boxes.clone();
    let db = parcel.close().await;
    let_time_pass(&db, 2 * HOUR).await;
    let sleepy = Pace { greeting: Duration::from_secs(600), ..pace() };

    fake.script(|_| Twist::Lose);
    let parcel = Parcel::with(&boxes, db, sleepy.clone()).await;
    assert!(parcel.mail.catch_up().await.is_err(), "the run is repeated, because the mailbox could not be read");
    assert_eq!(parcel.announced(1).await, ids[..1]);
    assert_eq!(parcel.letters(View::Inbox).await, [1, 3, 0]);
    assert_eq!(parcel.mail.wake_at().await.unwrap(), Some(time - 2 * HOUR));

    fake.script(|_| Twist::Normal);
    let db = parcel.close().await;
    let_time_pass(&db, 4 * HOUR).await;
    let parcel = Parcel::with(&boxes, db, sleepy).await;
    parcel.mail.catch_up().await.unwrap();
    assert_eq!(parcel.announced(1).await, ids[1..]);
    assert_eq!(fake.world().flags_of("INBOX", 1), "", "the server knows before the phone goes back to sleep");
    assert_eq!(parcel.mail.wake_at().await.unwrap(), None);
    let rows = parcel.list(View::Inbox).await;
    assert_eq!(
        rows.iter().map(|row| (number(row), row.folder)).collect::<Vec<_>>(),
        [2, 1, 3, 0].map(|n| (n, FolderRole::Inbox))
    );
}
