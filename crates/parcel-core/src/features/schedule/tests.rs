use std::sync::Arc;
use std::time::Duration;

use parcel_model::{
    AccountState, ApiResult, ClosedDraft, Draft, DraftContent, ErrorCode, Event, FolderRole, Outbox, Planned, PlannedState,
    ScheduleEvent,
};
use serde_json::{Value, json};

use super::store::{self, Step};
use super::{Feature, Schedule, now, pause};
use crate::Context;
use crate::features::accounts::Proof;
use crate::features::compose::Compose;
use crate::features::compose::testing::{FakeDesk, Mood, ask, compose, person};

const HOUR: i64 = 60 * 60_000;

struct Office {
    context: Context,
    desk: Arc<FakeDesk>,
    compose: Arc<Compose>,
    schedule: Arc<Schedule>,
}

impl Office {
    async fn new() -> Self {
        let (context, desk, compose) = compose().await;
        let schedule = Schedule::new(context.clone(), compose.clone(), desk.clone());
        context.db.migrate("schedule", schedule.migrations()).unwrap();
        Self { context, desk, compose, schedule }
    }

    /// Writes a mail. "original" is a mail that it answers.
    async fn write(&self, to: &str, change: impl FnOnce(&mut DraftContent)) -> i64 {
        let draft: Draft = ask(&*self.compose, "start", json!({})).await.unwrap();
        let mut content = DraftContent { to: vec![person(to)], subject: "Shelf".into(), text: "Hello".into(), ..draft.content };
        change(&mut content);
        let mut params = serde_json::to_value(content).unwrap();
        params["id"] = draft.id.into();
        ask::<()>(&*self.compose, "save", params).await.unwrap();
        draft.id
    }

    async fn call<T: serde::de::DeserializeOwned>(&self, method: &str, params: Value) -> ApiResult<T> {
        ask(&*self.schedule, method, params).await
    }

    async fn outbox(&self) -> Outbox {
        self.call("list", json!({})).await.unwrap()
    }

    async fn state(&self) -> PlannedState {
        self.outbox().await.planned.remove(0).state
    }

    fn arrived(&self) -> usize {
        self.desk.arrived.lock().unwrap().len()
    }

    async fn sql(&self, sql: &'static str) {
        self.context.db.run(move |tx| tx.execute_batch(sql)).await.unwrap();
    }

    async fn step(&self, id: i64) -> Option<Step> {
        self.context.db.run(move |tx| store::step(tx, id)).await.unwrap()
    }
}

async fn soon(check: impl Fn() -> bool) {
    for _ in 0..300 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("it did not happen in time");
}

#[tokio::test]
async fn undo_works_and_ending_parcel_sends_what_is_left() {
    let office = Office::new().await;
    Feature::start(&*office.schedule).await.unwrap();
    let id = office.write("jonas@weber.example", |mail| mail.bcc = vec![person("secret@x.example")]).await;
    let plan: Planned = office.call("add", json!({ "id": id })).await.unwrap();
    assert!(plan.send_at > now());
    assert_eq!(office.outbox().await, Outbox::default(), "the person thinks of it as sent");
    office.call::<()>("take_back", json!({ "id": id })).await.unwrap();
    assert_eq!(office.call::<()>("take_back", json!({ "id": id })).await.unwrap_err().code, ErrorCode::AlreadySent);
    office.schedule.catch_up().await.unwrap();
    assert_eq!(office.arrived(), 0);

    office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
    office.schedule.stop().await;
    let arrived = office.desk.arrived.lock().unwrap().clone();
    assert_eq!(arrived.len(), 1);
    assert_eq!(arrived[0].0, ["jonas@weber.example", "secret@x.example"]);
    assert!(!arrived[0].1.contains("secret@x.example"));
    let copy = office.desk.folder(FolderRole::Sent);
    assert_eq!(copy.len(), 1);
    assert!(String::from_utf8_lossy(&copy[0].raw).contains("secret@x.example"));
    assert_eq!(office.step(id).await, None);
    assert_eq!(office.call::<Planned>("add", json!({ "id": id })).await.unwrap_err().code, ErrorCode::AlreadySent);
}

#[tokio::test]
async fn a_phone_that_closes_parcel_does_not_end_undo() {
    let office = Office::new().await;
    let (kept, taken) = (office.write("jonas@weber.example", |_| {}).await, office.write("jonas@weber.example", |_| {}).await);
    let plan: Planned = office.call("add", json!({ "id": kept })).await.unwrap();
    office.call::<Planned>("add", json!({ "id": taken })).await.unwrap();
    assert_eq!(office.schedule.wake_at().await.unwrap(), Some(plan.send_at));
    let undo = async {
        office.call::<()>("take_back", json!({ "id": taken })).await.unwrap();
        office.arrived()
    };
    let (done, early) = tokio::join!(office.schedule.catch_up(), undo);
    done.unwrap();
    assert_eq!((early, office.arrived()), (0, 1));
}

#[tokio::test]
async fn a_planned_mail_waits_and_can_be_changed() {
    let office = Office::new().await;
    let id = office.write("jonas@weber.example", |_| {}).await;
    let (early, late) = (now() + HOUR, now() + 2 * HOUR);
    office.call::<Planned>("add", json!({ "id": id, "at": late })).await.unwrap();
    office.call::<Planned>("add", json!({ "id": id, "at": early })).await.unwrap();
    office.schedule.catch_up().await.unwrap();
    assert_eq!((office.arrived(), office.outbox().await.planned[0].send_at), (0, early));
    assert_eq!(office.schedule.wake_at().await.unwrap(), Some(early));

    office.call::<()>("pause", json!({ "id": id })).await.unwrap();
    assert_eq!(office.state().await, PlannedState::Paused);
    assert_eq!(office.schedule.wake_at().await.unwrap(), None);
    office.sql("UPDATE schedule_outbox SET try_at = 0").await;
    office.schedule.catch_up().await.unwrap();
    assert_eq!(office.arrived(), 0, "somebody is changing it");

    office.call::<()>("remove", json!({ "id": id })).await.unwrap();
    assert_eq!(office.outbox().await.planned, []);
    office.call::<Planned>("add", json!({ "id": id, "at": early })).await.unwrap();
    assert_eq!(office.state().await, PlannedState::Waiting);
    let other: Outbox = office.call("list", json!({ "account": "home" })).await.unwrap();
    assert_eq!(other, Outbox::default());
    office.sql("UPDATE schedule_outbox SET try_at = 0").await;
    Feature::start(&*office.schedule).await.unwrap();
    soon(|| office.arrived() == 1).await;
    office.schedule.stop().await;
}

#[tokio::test]
async fn two_at_once_send_a_mail_once() {
    let office = Office::new().await;
    for _ in 0..6 {
        let id = office.write("jonas@weber.example", |_| {}).await;
        office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
    }
    Feature::start(&*office.schedule).await.unwrap();
    let (one, two) = tokio::join!(office.schedule.catch_up(), office.schedule.catch_up());
    one.and(two).unwrap();
    assert_eq!(office.arrived(), 6);
    assert_eq!(office.desk.folder(FolderRole::Sent).len(), 6);
    office.schedule.stop().await;
}

#[tokio::test]
async fn without_a_connection_a_mail_waits_for_one() {
    let office = Office::new().await;
    let mut events = office.context.events();
    let port = office.desk.unplug();
    let id = office.write("jonas@weber.example", |_| {}).await;
    office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
    office.schedule.catch_up().await.unwrap();
    let PlannedState::Retrying { code: ErrorCode::ServerUnreachable, next } = office.state().await else { panic!() };
    assert_eq!(office.schedule.wake_at().await.unwrap(), Some(next));
    // Its mailbox says right after the try that the connection is back.
    office.schedule.is_back().await.unwrap();
    let soon_again = office.schedule.wake_at().await.unwrap().unwrap();
    assert!((1..=20_000).contains(&(soon_again - now())), "{soon_again}");
    // From then on it says nothing new, however often it looks for mail.
    office.sql("UPDATE schedule_outbox SET tried_at = 0, try_at = try_at + 3600000").await;
    for state in [AccountState::Syncing, AccountState::Ready] {
        office.desk.accounts.lock().unwrap()[0].state = state;
        assert!(!office.schedule.is_back().await.unwrap());
    }
    office.desk.accounts.lock().unwrap()[0].state = AccountState::Offline;
    assert!(!office.schedule.is_back().await.unwrap());
    let mut delayed = 0;
    while let Ok(Event::Feature { data, .. }) = events.try_recv() {
        delayed += i32::from(matches!(serde_json::from_value(data).unwrap(), ScheduleEvent::Delayed { .. }));
    }
    assert_eq!(delayed, 1, "the person has to hear that it did not leave");

    *office.desk.port.lock().unwrap() = port;
    Feature::start(&*office.schedule).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(office.arrived(), 0);
    office.desk.accounts.lock().unwrap()[0].state = AccountState::Ready;
    office.context.emit(Event::AccountsChanged);
    soon(|| office.arrived() == 1).await;
    office.schedule.stop().await;
}

#[tokio::test]
async fn a_refused_token_is_renewed_once() {
    let office = Office::new().await;
    *office.desk.proof.lock().unwrap() = Proof::Token("stale".into());
    let id = office.write("jonas@weber.example", |_| {}).await;
    office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
    office.schedule.stop().await;
    assert_eq!(office.arrived(), 1);
}

#[tokio::test]
async fn a_refused_recipient_stops_the_whole_mail() {
    let office = Office::new().await;
    *office.desk.mood.lock().unwrap() = Mood::Picky;
    let id = office.write("jonas@weber.example", |mail| mail.cc = vec![person("nobody@weber.example")]).await;
    office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
    office.schedule.catch_up().await.unwrap();
    assert_eq!(office.arrived(), 0);
    let refused = vec!["nobody@weber.example".to_owned()];
    assert_eq!(office.state().await, PlannedState::Failed { code: ErrorCode::RecipientRefused, refused });
    office.schedule.catch_up().await.unwrap();
    assert_eq!(office.schedule.wake_at().await.unwrap(), None, "it does not help to try again");

    *office.desk.mood.lock().unwrap() = Mood::Friendly;
    office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
    office.schedule.catch_up().await.unwrap();
    assert_eq!(office.arrived(), 1);
}

#[tokio::test]
async fn a_mail_that_may_have_left_is_never_repeated() {
    let office = Office::new().await;
    *office.desk.mood.lock().unwrap() = Mood::Rude;
    let first = office.write("jonas@weber.example", |_| {}).await;
    office.call::<Planned>("add", json!({ "id": first })).await.unwrap();
    office.schedule.catch_up().await.unwrap();
    office.schedule.catch_up().await.unwrap();
    assert_eq!(office.arrived(), 1);
    assert_eq!(office.state().await, PlannedState::Failed { code: ErrorCode::SendUnclear, refused: vec![] });
    office.call::<()>("remove", json!({ "id": first })).await.unwrap();

    // Parcel ends in the middle: one mail was on its way, one was just leaving, one had left.
    *office.desk.mood.lock().unwrap() = Mood::Friendly;
    for state in ["sending", "leaving", "sent"] {
        let id = office.write("jonas@weber.example", |mail| mail.subject = state.into()).await;
        office.call::<Planned>("add", json!({ "id": id, "at": now() + HOUR })).await.unwrap();
    }
    office.sql("UPDATE schedule_outbox SET state = subject, tried_at = 1000").await;
    Feature::start(&*office.schedule).await.unwrap();
    soon(|| office.desk.folder(FolderRole::Sent).len() == 2).await;
    office.schedule.stop().await;
    assert_eq!(office.arrived(), 2, "only the first one leaves again");
    let left = office.outbox().await.planned;
    assert_eq!((left.len(), left[0].subject.as_str()), (1, "leaving"));
    assert_eq!(left[0].state, PlannedState::Failed { code: ErrorCode::SendUnclear, refused: vec![] });
}

#[tokio::test]
async fn a_mail_is_planned_or_stays_a_draft() {
    let office = Office::new().await;
    let id = office.write("jonas@weber.example", |_| {}).await;
    office.sql("ALTER TABLE schedule_outbox RENAME TO away").await;
    assert_eq!(office.call::<Planned>("add", json!({ "id": id })).await.unwrap_err().code, ErrorCode::Storage);
    office.sql("ALTER TABLE away RENAME TO schedule_outbox").await;
    assert!(ask::<Value>(&*office.compose, "close", json!({ "id": id })).await.is_ok());
    assert_eq!(office.desk.folder(FolderRole::Drafts).len(), 1);

    office.desk.accounts.lock().unwrap().remove(0);
    let error = office.call::<Planned>("add", json!({ "id": id })).await.unwrap_err();
    assert_eq!(error.code, ErrorCode::SenderMissing, "it has not left, only its mailbox is gone");
}

#[tokio::test]
async fn a_changed_mail_does_not_look_like_the_one_that_may_have_left() {
    let office = Office::new().await;
    *office.desk.mood.lock().unwrap() = Mood::Rude;
    let id = office.write("jonas@weber.example", |_| {}).await;
    let send = async || {
        office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
        office.schedule.catch_up().await.unwrap();
    };
    send().await;
    send().await;
    // "Try again", "Undo" after all, and then the person opens it and writes something else.
    office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
    office.call::<()>("pause", json!({ "id": id })).await.unwrap();
    let draft: Draft = ask(&*office.compose, "get", json!({ "id": id })).await.unwrap();
    let mut content = serde_json::to_value(DraftContent { text: "The new price is 200".into(), ..draft.content }).unwrap();
    content["id"] = id.into();
    ask::<()>(&*office.compose, "save", content).await.unwrap();
    send().await;
    let arrived = office.desk.arrived.lock().unwrap().clone();
    let name = |mail: usize| arrived[mail].1.lines().find(|line| line.starts_with("Message-ID")).unwrap().to_owned();
    assert_eq!(name(0), name(1), "the same mail again");
    assert_ne!(name(0), name(2));
}

#[tokio::test]
async fn a_full_disk_holds_a_mail_only_for_a_while() {
    let office = Office::new().await;
    let full = "CREATE TRIGGER full BEFORE UPDATE ON schedule_outbox WHEN new.state IN ('leaving', 'sent', 'waiting', 'failed')
                BEGIN SELECT raise(ABORT, 'database or disk is full'); END;";
    let first = office.write("jonas@weber.example", |_| {}).await;
    office.call::<Planned>("add", json!({ "id": first })).await.unwrap();
    office.sql(full).await;
    let (done, ()) = tokio::join!(office.schedule.catch_up(), async {
        tokio::time::sleep(Duration::from_millis(1_300)).await;
        assert_eq!((office.step(first).await, office.arrived()), (Some(Step::Sending), 0));
        office.sql("DROP TRIGGER full").await;
    });
    done.unwrap();
    assert!(matches!(office.state().await, PlannedState::Retrying { code: ErrorCode::Storage, .. }));
    office.call::<()>("remove", json!({ "id": first })).await.unwrap();

    // The mail has left, and only that cannot be written down.
    let second = office.write("jonas@weber.example", |_| {}).await;
    office.call::<Planned>("add", json!({ "id": second })).await.unwrap();
    office.sql("CREATE TRIGGER full BEFORE UPDATE ON schedule_outbox WHEN new.state = 'sent' BEGIN SELECT raise(ABORT, 'full'); END;").await;
    let (done, ()) = tokio::join!(office.schedule.catch_up(), async {
        soon(|| office.arrived() == 1).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(office.step(second).await, Some(Step::Leaving));
        office.sql("DROP TRIGGER full").await;
    });
    done.unwrap();
    assert_eq!((office.arrived(), office.step(second).await), (1, None));
    assert_eq!(office.desk.folder(FolderRole::Sent).len(), 1);
}

#[tokio::test]
async fn a_mail_that_was_taken_back_is_worth_keeping() {
    let office = Office::new().await;
    let mail = office.desk.put(FolderRole::Drafts, "To: jonas@weber.example\nSubject: Shelf\n\nHello\n");
    let draft: Draft = ask(&*office.compose, "open", json!({ "mail": mail })).await.unwrap();
    office.call::<Planned>("add", json!({ "id": draft.id })).await.unwrap();
    assert_eq!(office.desk.folder(FolderRole::Drafts).len(), 0);
    office.call::<()>("take_back", json!({ "id": draft.id })).await.unwrap();
    // Nobody changed a word since the draft was opened.
    let closed: ClosedDraft = ask(&*office.compose, "close", json!({ "id": draft.id })).await.unwrap();
    assert!(closed.kept);
    assert_eq!(office.desk.folder(FolderRole::Drafts).len(), 1);
}

#[tokio::test]
async fn the_last_mail_of_a_removed_mailbox_does_not_stay_forever() {
    let office = Office::new().await;
    let id = office.write("jonas@weber.example", |_| {}).await;
    office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
    office.sql("UPDATE schedule_outbox SET state = 'sent', tried_at = 1000").await;
    office.desk.accounts.lock().unwrap().remove(0);
    office.schedule.file_leftovers().await;
    assert_eq!(office.step(id).await, None);
    assert_eq!(office.schedule.wake_at().await.unwrap(), None);
}

#[tokio::test]
async fn a_provider_may_give_a_mail_another_name() {
    let office = Office::new().await;
    *office.desk.mood.lock().unwrap() = Mood::Renaming;
    let id = office.write("jonas@weber.example", |mail| mail.remind_days = Some(1)).await;
    office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
    office.schedule.catch_up().await.unwrap();
    office.sql("UPDATE schedule_reminders SET due_at = 1000").await;
    let reminder = office.outbox().await.unanswered.remove(0);
    let copy = office.desk.folder(FolderRole::Sent).remove(0);
    assert_eq!((reminder.message_id.as_str(), reminder.mail), ("new@prod.outlook.example", Some(copy.id)));
    assert!(String::from_utf8_lossy(&copy.raw).contains("Message-ID: <new@prod.outlook.example>"));
}

#[tokio::test]
async fn a_wrong_clock_or_a_sudden_end_holds_nothing_back() {
    let office = Office::new().await;
    let id = office.write("jonas@weber.example", |_| {}).await;
    office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
    // The clock was five hours ahead, and now it is right.
    office.sql("UPDATE schedule_outbox SET try_at = try_at + 18000000").await;
    office.schedule.catch_up().await.unwrap();
    assert_eq!(office.arrived(), 1);

    let id = office.write("jonas@weber.example", |_| {}).await;
    office.call::<Planned>("add", json!({ "id": id, "at": now() + 48 * HOUR })).await.unwrap();
    office.sql("UPDATE schedule_outbox SET state = 'sending'").await;
    let back = office.schedule.wake_at().await.unwrap().unwrap() - now();
    assert!((1..HOUR).contains(&back), "somebody has to look after it: {back}");
}

#[tokio::test]
async fn a_reminder_comes_only_without_an_answer() {
    let office = Office::new().await;
    for subject in ["Waiting", "Answered", "Not asked"] {
        let days = (subject != "Not asked").then_some(3);
        let id = office
            .write("jonas@weber.example", |mail| {
                mail.subject = subject.into();
                mail.remind_days = days;
            })
            .await;
        office.call::<Planned>("add", json!({ "id": id })).await.unwrap();
    }
    office.schedule.catch_up().await.unwrap();
    assert_eq!(office.outbox().await.unanswered, []);
    let in_three_days = office.schedule.wake_at().await.unwrap().unwrap() - now();
    assert!((71 * HOUR..=72 * HOUR).contains(&in_three_days));

    office.sql("UPDATE schedule_reminders SET due_at = 1000").await;
    let unanswered = office.outbox().await.unanswered;
    assert_eq!(unanswered.len(), 2);
    assert!(unanswered.iter().all(|one| office.desk.folder(FolderRole::Sent).iter().any(|mail| Some(mail.id) == one.mail)));
    let answered = unanswered.iter().find(|one| one.subject == "Answered").unwrap();
    let sent = office
        .desk
        .arrived
        .lock()
        .unwrap()
        .iter()
        .any(|(_, raw)| raw.contains(&format!("Message-ID: <{}>", answered.message_id)));
    assert!(sent, "the reminder knows the mail by the name it left with");
    office.desk.replies.lock().unwrap().push(answered.message_id.clone());
    office.schedule.catch_up().await.unwrap();
    let left = office.outbox().await.unanswered;
    assert_eq!((left.len(), left[0].subject.as_str()), (1, "Waiting"));

    office.call::<()>("dismiss", json!({ "id": left[0].id })).await.unwrap();
    assert_eq!(office.outbox().await.unanswered, []);
    office.call::<()>("remind", json!({ "id": left[0].id, "at": now() + HOUR })).await.unwrap();
    assert_eq!(office.outbox().await.unanswered, []);
    assert!(office.schedule.wake_at().await.unwrap().is_some());
    assert_eq!(office.call::<()>("dismiss", json!({ "id": 99 })).await.unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn trying_again_gets_slower_and_ends() {
    let minutes = |tries| pause(ErrorCode::Offline, tries, 48 * HOUR).map(|pause| pause / 60_000);
    assert_eq!([1, 2, 3, 6, 7, 49, 50].map(minutes), [Some(1), Some(2), Some(5), Some(60), Some(60), Some(60), None]);
    assert_eq!(pause(ErrorCode::Offline, 80, 47 * HOUR), Some(HOUR), "a bad line uses up its tries quickly");
    assert_eq!(pause(ErrorCode::RecipientRefused, 1, 0), None);
}
