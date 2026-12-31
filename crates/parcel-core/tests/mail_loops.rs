//! Trouble that takes a while: nothing may stop for good, run in circles or hold up the rest.
mod mail_support;
#[path = "mail_support/fake.rs"]
mod server;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use mail_support::{Boxes, Parcel, a_moment, pace, until};
use parcel_core::Db;
use parcel_core::features::mail::Pace;
use parcel_core::model::{AccountState, View};
use serde_json::json;
use server::{Fake, Twist, plain};
use tokio::time::{Instant, sleep};

const TROUBLE: &str = "[UNAVAILABLE] Server error. Please come back later.";

async fn ready(abilities: &'static str) -> (Fake, Parcel) {
    let fake = plain(abilities).await;
    fake.world().put("INBOX", 0..3, "");
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    parcel.settled().await;
    (fake, parcel)
}

fn wants_headers(command: &str) -> bool {
    command.contains("FETCH") && command.contains("HEADER.FIELDS")
}

/// loops-1: the second connection drops, and the server refuses sign-ins for a moment.
#[tokio::test]
async fn l1_a_moment_without_sign_ins_does_not_stop_the_mailbox() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..3, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let pace = Pace { steady: Duration::from_millis(100), round: Duration::from_millis(1500), ..pace() };
    let parcel = Parcel::with(&boxes, Db::in_memory().unwrap(), pace).await;
    parcel.settled().await;
    until("the second connection", async || fake.world().commands("IDLE") > 0).await;
    a_moment().await;
    fake.world().welcomes = ["NO LOGIN failed.", "NO LOGIN failed."].into();
    fake.world().sign_ins = 0;
    fake.change(|world| world.hangs_up = true);
    sleep(Duration::from_millis(500)).await;
    fake.world().hangs_up = false;
    fake.change(|world| world.put("INBOX", [3], ""));
    sleep(Duration::from_secs(5)).await;
    let refreshed = parcel.call("refresh", json!({})).await.map(|_| ()).map_err(|error| error.code);
    let sign_ins = fake.world().sign_ins;
    println!(
        "states {:?}, sign-ins {sign_ins}, inbox {:?}, refresh {refreshed:?}",
        boxes.states("ana"),
        parcel.letters(View::Inbox).await
    );
    assert_eq!(boxes.state("ana"), Some(AccountState::Ready));
    assert_eq!(parcel.letters(View::Inbox).await, [3, 2, 1, 0]);
}

/// loops-1, other branch: the first sign-in of the second connection is refused once.
#[tokio::test]
async fn l1_push_comes_back_after_an_early_refusal() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().welcomes = ["OK welcome", "NO LOGIN failed."].into();
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let pace = Pace { round: Duration::from_millis(1500), ..pace() };
    let parcel = Parcel::with(&boxes, Db::in_memory().unwrap(), pace).await;
    parcel.settled().await;
    sleep(Duration::from_secs(6)).await;
    let sign_ins = fake.world().sign_ins;
    println!("sign-ins {sign_ins}, IDLE {}", fake.world().commands("IDLE"));
    assert!(fake.world().commands("IDLE") > 0);
}

/// loops-2: refused once, then the computer slept for three days, then refused once more.
#[tokio::test]
async fn l2_a_sleeping_computer_does_not_use_up_the_patience() {
    let (fake, parcel) = ready("IDLE MOVE UIDPLUS").await;
    let refusals = Arc::new(AtomicUsize::new(0));
    let (count, open) = (refusals.clone(), Arc::new(AtomicBool::new(false)));
    let door = open.clone();
    fake.script(move |command| {
        let hit = command.starts_with("UID MOVE") && !door.load(Ordering::Relaxed);
        count.fetch_add(usize::from(hit), Ordering::Relaxed);
        if hit { Twist::No(TROUBLE) } else { Twist::Normal }
    });
    let id = parcel.id(View::Inbox, 1).await;
    parcel.move_to(id, "archive").await;
    until("the first refusal", async || refusals.load(Ordering::Relaxed) > 0).await;
    a_moment().await;
    let boxes = parcel.boxes.clone();
    let db = parcel.close().await;
    let before = refusals.load(Ordering::Relaxed);
    let days = 3 * 86_400_000_i64;
    let row: (i64, i64) = db
        .run(move |tx| {
            tx.execute("UPDATE mail_queue SET since = since - ?1, due = due - ?1", [days])?;
            tx.query_row("SELECT since, due FROM mail_queue", [], |row| Ok((row.get(0)?, row.get(1)?)))
        })
        .await
        .unwrap();
    let parcel = Parcel::with(&boxes, db, pace()).await;
    until("one more refusal", async || refusals.load(Ordering::Relaxed) > before).await;
    open.store(true, Ordering::Relaxed);
    a_moment().await;
    println!(
        "row {row:?}, refusals before {before}, after {}, inbox {:?}, given up {:?}",
        refusals.load(Ordering::Relaxed),
        parcel.letters(View::Inbox).await,
        parcel.refused()
    );
    parcel.settled().await;
    assert_eq!(parcel.letters(View::Archive).await, [1]);
    assert!(parcel.refused().is_empty());
}

/// loops-3: many changes, and a server that throttles for a while.
#[tokio::test]
async fn l3_many_changes_and_a_throttling_server() {
    let many = 700;
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..many, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let pace = Pace { refusal: Duration::from_millis(500), ..pace() };
    let parcel = Parcel::with(&boxes, Db::in_memory().unwrap(), pace).await;
    parcel.settled().await;
    let ids: Vec<i64> = parcel.list(View::Inbox).await.iter().map(|row| row.id).collect();
    let (stores, refused) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let trouble = Arc::new(AtomicBool::new(true));
    let (all, no, bad) = (stores.clone(), refused.clone(), trouble.clone());
    fake.script(move |command| {
        if !command.starts_with("UID STORE") {
            return Twist::Normal;
        }
        all.fetch_add(1, Ordering::Relaxed);
        if bad.load(Ordering::Relaxed) {
            no.fetch_add(1, Ordering::Relaxed);
            Twist::No("Request is throttled. Suggested Backoff Time: 9000 milliseconds")
        } else {
            Twist::Wait(Duration::from_millis(20))
        }
    });
    parcel.call("mark", json!({ "ids": ids, "unread": false })).await.unwrap();
    sleep(Duration::from_secs(12)).await;
    println!("while throttled for 12 s: {} commands", refused.load(Ordering::Relaxed));
    trouble.store(false, Ordering::Relaxed);
    let start = Instant::now();
    let before = stores.load(Ordering::Relaxed);
    until("sending again", async || stores.load(Ordering::Relaxed) > before + 5).await;
    let sending = start.elapsed();
    fake.change(|world| world.put("INBOX", [many], ""));
    let at = Instant::now();
    parcel.call("refresh", json!({})).await.unwrap();
    println!(
        "sending began after {sending:?}, refresh took {:?} and {} more commands",
        at.elapsed(),
        stores.load(Ordering::Relaxed) - before
    );
    let quick = at.elapsed();
    parcel.settled().await;
    println!("all sent after {:?}, {} commands", start.elapsed(), stores.load(Ordering::Relaxed) - before);
    assert!(refused.load(Ordering::Relaxed) < 200, "hammers a throttling server");
    assert!(quick < Duration::from_secs(2), "refresh waits for the whole queue");
}

/// loops-3: one mail whose change is always refused with a temporary word must not hold up its group.
#[tokio::test]
async fn l3_one_bad_mail_does_not_hold_up_the_others() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..100, "");
    let parcel = Parcel::open(&Boxes::new(&[("ana", fake.port)])).await;
    parcel.settled().await;
    let bad = fake.world().uid("INBOX", 50);
    fake.script(move |command| {
        let set = command.split(' ').nth(2).unwrap_or_default();
        let hit = command.starts_with("UID STORE") && server::within(set, bad, 0);
        if hit { Twist::No("[SERVERBUG] Internal error occurred.") } else { Twist::Normal }
    });
    let ids: Vec<i64> = parcel.list(View::Inbox).await.iter().map(|row| row.id).collect();
    parcel.call("mark", json!({ "ids": ids, "unread": false })).await.unwrap();
    let start = Instant::now();
    until("all others", async || (0..100).filter(|n| fake.world().flags_of("INBOX", *n).contains("Seen")).count() == 99).await;
    println!("the other 99 after {:?}", start.elapsed());
}

/// loops-3: a folder that does not open.
#[tokio::test]
async fn l3_selects_of_a_folder_that_does_not_open() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", [0], "");
    fake.world().put("Junk", 1..401, "");
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let parcel = Parcel::with(&boxes, Db::in_memory().unwrap(), Pace { refusal: Duration::from_millis(500), ..pace() }).await;
    parcel.settled().await;
    // So that another folder is open.
    fake.change(|world| world.put("INBOX", [500], ""));
    parcel.shows(View::Inbox, &[500, 0]).await;
    a_moment().await;
    let selects = Arc::new(AtomicUsize::new(0));
    let count = selects.clone();
    fake.script(move |command| {
        let hit = command.contains("SELECT \"Junk\"");
        count.fetch_add(usize::from(hit), Ordering::Relaxed);
        if hit { Twist::Refuse } else { Twist::Normal }
    });
    parcel.call("empty", json!({ "view": "spam" })).await.unwrap();
    sleep(Duration::from_secs(6)).await;
    println!("SELECTs of a folder that does not open, in 6 s: {}", selects.load(Ordering::Relaxed));
    assert!(selects.load(Ordering::Relaxed) < 100);
}

/// loops-5: no header at all for a while during the first download.
#[tokio::test]
async fn l5_the_newest_mail_comes_with_the_rest() {
    let fake = plain("IDLE MOVE UIDPLUS").await;
    fake.world().put("INBOX", 0..400, "\\Seen");
    let trouble = Arc::new(AtomicBool::new(true));
    let bad = trouble.clone();
    fake.script(
        move |command| {
            if wants_headers(command) && bad.load(Ordering::Relaxed) { Twist::No(TROUBLE) } else { Twist::Normal }
        },
    );
    let boxes = Boxes::new(&[("ana", fake.port)]);
    let pace = Pace { refusal: Duration::from_millis(100), round: Duration::from_millis(400), ..pace() };
    let parcel = Parcel::with(&boxes, Db::in_memory().unwrap(), pace).await;
    // Not a multiple of the pauses.
    sleep(Duration::from_millis(7000)).await;
    trouble.store(false, Ordering::Relaxed);
    let start = Instant::now();
    let count = async || parcel.letters(View::Inbox).await;
    until("older mail", async || count().await.len() >= 200).await;
    let older = start.elapsed();
    let (len, newest) = (count().await.len(), count().await[0]);
    println!("after {older:?}: {len} mails, the newest is {newest}, state {:?}", boxes.state("ana"));
    until("the newest", async || count().await.first() == Some(&399)).await;
    println!("the newest after {:?}, states {}", start.elapsed(), boxes.states("ana").len());
    assert!(start.elapsed() - older < Duration::from_millis(700), "the newest mail came much later");
}

fn cpu() -> Duration {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    let rest = stat.rsplit(')').next().unwrap().split_whitespace().collect::<Vec<_>>();
    Duration::from_millis((rest[11].parse::<u64>().unwrap() + rest[12].parse::<u64>().unwrap()) * 10)
}

/// loops-8: the archive and the bin get other names while Parcel is connected.
#[tokio::test]
async fn l8_a_folder_that_was_renamed_meanwhile() {
    let (fake, parcel) = ready("IDLE MOVE UIDPLUS").await;
    fake.change(|world| world.put("Archive", [5], "\\Seen"));
    parcel.call("refresh", json!({})).await.unwrap();
    parcel.shows(View::Archive, &[5]).await;
    parcel.settled().await;
    let archived = parcel.id(View::Archive, 5).await;
    fake.world().folder("Archive").name = "Archiv";
    fake.world().folder("Trash").name = "Papierkorb";
    fake.script(|command| {
        if command.contains("\"Archive\"") || command.contains("\"Trash\"") {
            Twist::No("[TRYCREATE] no such folder")
        } else {
            Twist::Normal
        }
    });
    let id = parcel.id(View::Inbox, 1).await;
    parcel.move_to(id, "bin").await;
    until("the bin", async || fake.world().letters("Papierkorb") == [1]).await;
    a_moment().await;
    let before = cpu();
    let answer = tokio::time::timeout(Duration::from_secs(5), parcel.mail.get(archived)).await;
    println!("answer: {:?}, {:?} of CPU time in up to 5 s", answer.as_ref().map(|got| got.is_ok()), cpu() - before);
    let before = cpu();
    sleep(Duration::from_secs(3)).await;
    println!("afterwards {:?} of CPU time in 3 s", cpu() - before);
    assert!(answer.expect("no answer").is_ok());
}
