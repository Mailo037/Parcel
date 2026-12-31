//! Tells about new mail while the person looks at something else.

use std::time::Duration;

use parcel_core::Engine;
use parcel_core::model::{AccountId, Call, Event, MailPage, MailRow};
use tauri::{AppHandle, Manager};
use tokio::sync::broadcast::{Receiver, error::RecvError};
use tokio::time::{Instant, timeout_at};

/// Mail often arrives in several mailboxes at the same time. That is one notification.
const GATHER: Duration = Duration::from_secs(2);
/// How many senders and subjects a notification names.
const NAMED: usize = 3;

type Arrived = (AccountId, Vec<i64>);

pub fn start(app: &AppHandle, engine: &Engine) {
    let (app, engine) = (app.clone(), engine.clone());
    let mut events = engine.events();
    tauri::async_runtime::spawn(async move {
        while let Some(new) = gather(&mut events).await {
            if !in_view(&app)
                && let Some((title, text)) = words(&rows(&engine, new).await)
            {
                show(&app, &title, &text);
            }
        }
    });
}

fn in_view(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|window| window.is_focused().unwrap_or_default())
}

/// Waits for new mail and a moment longer. None when the engine is gone.
async fn gather(events: &mut Receiver<Event>) -> Option<Vec<Arrived>> {
    let mut all = vec![arrived(events).await?];
    let end = Instant::now() + GATHER;
    while let Ok(Some(more)) = timeout_at(end, arrived(events)).await {
        all.push(more);
    }
    Some(all)
}

async fn arrived(events: &mut Receiver<Event>) -> Option<Arrived> {
    loop {
        match events.recv().await {
            Ok(Event::MailArrived { account, ids }) => return Some((account, ids)),
            Ok(_) | Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return None,
        }
    }
}

/// The new mails that are still unread in the inbox, newest first.
async fn rows(engine: &Engine, new: Vec<Arrived>) -> Vec<MailRow> {
    let mut found: Vec<MailRow> = vec![];
    for (account, ids) in new {
        let params = serde_json::json!({ "view": "inbox", "account": account, "unread_only": true, "limit": 200 });
        let Ok(answer) = engine.call(Call { method: "mail.list".into(), params }).await else { continue };
        let page: MailPage = serde_json::from_value(answer).unwrap_or_default();
        found.extend(page.mails.into_iter().filter(|mail| ids.contains(&mail.id)));
    }
    found.sort_by_key(|mail| std::cmp::Reverse(mail.back.unwrap_or(mail.date)));
    found.dedup_by_key(|mail| mail.id);
    found
}

/// Title and text. Only words from the mails and numbers, so there is nothing to translate.
fn words(mails: &[MailRow]) -> Option<(String, String)> {
    let mut senders: Vec<String> = vec![];
    for mail in mails {
        let name = one_line(if mail.from.name.trim().is_empty() { &mail.from.address } else { &mail.from.name });
        if !senders.contains(&name) {
            senders.push(name);
        }
    }
    let subject = |mail: &MailRow| {
        let text = one_line(if mail.subject.trim().is_empty() { &mail.snippet } else { &mail.subject });
        // A code is what the person waits for. A click then brings up Parcel, which offers to copy it.
        match &mail.code {
            Some(code) => format!("{} · {text}", one_line(code)),
            None => text,
        }
    };
    let mut lines: Vec<String> = mails.iter().take(NAMED).map(subject).filter(|line| !line.is_empty()).collect();
    if mails.len() > NAMED {
        lines.push(format!("+{}", mails.len() - NAMED));
    }
    let title = match senders.len() {
        0 => return None,
        count if count > NAMED => format!("{} +{}", senders[..NAMED].join(", "), count - NAMED),
        _ => senders.join(", "),
    };
    Some((title, lines.join("\n")))
}

/// A notification is small, and strange characters could make it fail.
fn one_line(text: &str) -> String {
    let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(300).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(100) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text,
    }
}

fn show(app: &AppHandle, title: &str, text: &str) {
    let mut note = notify_rust::Notification::new();
    note.summary(title);
    #[cfg(not(target_os = "linux"))]
    note.body(text);
    // The desktops on Linux read HTML in the text.
    #[cfg(target_os = "linux")]
    note.appname("Parcel").action("default", "").body(&escape(text));
    #[cfg(windows)]
    note.sound_name("Mail");
    // Windows takes the name and the icon from the shortcut with this ID, which the installer makes.
    #[cfg(windows)]
    if !tauri::is_dev() {
        note.app_id(&app.config().identifier);
    }
    #[cfg(target_os = "macos")]
    let _ = notify_rust::set_application(&app.config().identifier);

    let app = app.clone();
    // It waits here until the person clicks or the notification is gone.
    std::thread::spawn(move || {
        use notify_rust::NotificationResponse;
        let clicked = |response: &NotificationResponse| {
            if matches!(response, NotificationResponse::Default) {
                crate::window::front(&app);
            }
        };
        if let Err(error) = note.show().and_then(|shown| shown.wait_for_response(clicked)) {
            tracing::warn!(%error, "no notification");
        }
    });
}

#[cfg(target_os = "linux")]
fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use parcel_core::model::{FolderRole, Person};
    use tokio::sync::broadcast;

    fn mail(name: &str, subject: &str) -> MailRow {
        MailRow {
            id: 1,
            account: "a".into(),
            folder: FolderRole::Inbox,
            from: Person { name: name.into(), address: "someone@x.example".into() },
            to: vec![],
            outgoing: false,
            subject: subject.into(),
            snippet: "The first words".into(),
            date: 0,
            unread: true,
            starred: false,
            answered: false,
            has_files: false,
            code: None,
            snoozed: None,
            back: None,
        }
    }

    fn pair(title: &str, text: &str) -> Option<(String, String)> {
        Some((title.into(), text.into()))
    }

    #[test]
    fn one_mail_shows_sender_and_subject() {
        assert_eq!(words(&[mail("Ada", "Lunch?")]), pair("Ada", "Lunch?"));
        assert_eq!(words(&[mail(" ", " ")]), pair("someone@x.example", "The first words"));
        assert_eq!(words(&[mail("Ada\r\n\u{0}Byte", "a\tb")]), pair("Ada Byte", "a b"));
        assert_eq!(words(&[]), None);
    }

    #[test]
    fn several_mails_share_one_notification() {
        let two = [mail("Ada", "One"), mail("Ada", "Two")];
        assert_eq!(words(&two), pair("Ada", "One\nTwo"));
        let five = ["Ada", "Ben", "Ada", "Cleo", "Dan"].map(|name| mail(name, name));
        assert_eq!(words(&five), pair("Ada, Ben, Cleo +1", "Ada\nBen\nAda\n+2"));
    }

    #[test]
    fn a_code_comes_first() {
        let code = MailRow { code: Some("482913".into()), ..mail("Ada", "Your code") };
        assert_eq!(words(&[code, mail("Ben", "Lunch?")]), pair("Ada, Ben", "482913 · Your code\nLunch?"));
    }

    #[test]
    fn long_texts_are_cut() {
        let (_, text) = words(&[mail("Ada", &"ä".repeat(500))]).unwrap();
        assert_eq!(text.chars().count(), 101);
        assert!(text.ends_with('…'));
    }

    #[tokio::test(start_paused = true)]
    async fn mail_that_arrives_together_is_gathered() {
        let (sender, mut events) = broadcast::channel(16);
        let arrive = |account: &str, id| Event::MailArrived { account: account.into(), ids: vec![id] };
        for event in [Event::AccountsChanged, arrive("a", 1), arrive("b", 2)] {
            sender.send(event).unwrap();
        }
        assert_eq!(gather(&mut events).await.unwrap(), [("a".into(), vec![1]), ("b".into(), vec![2])]);
        sender.send(arrive("a", 3)).unwrap();
        assert_eq!(gather(&mut events).await.unwrap(), [("a".into(), vec![3])]);
        drop(sender);
        assert_eq!(gather(&mut events).await, None);
    }
}
