use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use parcel_model::{ApiResult, ClosedDraft, Draft, DraftContent, DraftFile, DraftFileContent, ErrorCode, FolderRole, Person};
use serde_json::{Value, json};

use super::testing::{FakeDesk, ask, compose, person};
use super::{Compose, Feature, now};

const LETTER: &str = "From: Jonas Weber <jonas@weber.example>
To: mara@studio.example, Ann <ann@weber.example>
Cc: mara@home.example
Subject: Shelf
Message-ID: <two@weber.example>
References: <one@weber.example>

Hello Mara
";

async fn save(compose: &Compose, id: i64, content: &DraftContent) -> ApiResult<()> {
    let mut params = serde_json::to_value(content).unwrap();
    params["id"] = id.into();
    ask(compose, "save", params).await
}

fn text(desk: &FakeDesk, folder: FolderRole) -> Vec<String> {
    desk.folder(folder).into_iter().map(|mail| String::from_utf8(mail.raw).unwrap()).collect()
}

/// Plans a mail, and nobody writes down when it leaves.
async fn plan(compose: &Compose, id: i64) -> ApiResult<super::Summary> {
    compose.plan(id, |_, summary| Ok(Ok(summary))).await
}

async fn change(compose: &Compose, work: fn(&rusqlite::Transaction<'_>, i64) -> rusqlite::Result<()>, id: i64) {
    compose.context.db.run(move |tx| work(tx, id)).await.unwrap();
}

async fn attach(compose: &Compose, id: i64, name: &str, bytes: &[u8]) -> DraftFile {
    let file: DraftFile =
        ask(compose, "attach", json!({ "id": id, "name": name, "mime": "application/pdf", "size": bytes.len() })).await.unwrap();
    for (index, piece) in bytes.chunks(1000).enumerate() {
        let piece = json!({ "file": file.id, "offset": index * 1000, "data": BASE64.encode(piece) });
        // Every piece comes twice, as if the first answer had been lost.
        ask::<()>(compose, "upload", piece.clone()).await.unwrap();
        ask::<()>(compose, "upload", piece).await.unwrap();
    }
    file
}

#[tokio::test]
async fn a_draft_is_kept_changed_and_found_again() {
    let (_, desk, compose) = compose().await;
    let empty: Draft = ask(&*compose, "start", json!({})).await.unwrap();
    assert_eq!(empty.content.account, "studio");
    let closed: ClosedDraft = ask(&*compose, "close", json!({ "id": empty.id })).await.unwrap();
    assert!(!closed.kept && desk.mails.lock().unwrap().is_empty());

    let draft: Draft = ask(&*compose, "start", json!({ "account": "home" })).await.unwrap();
    let mut content = DraftContent { text: "Hello".into(), bcc: vec![person("secret@x.example")], ..draft.content };
    // A wrong address must not keep anybody from closing the window.
    content.to = vec![person("half an address")];
    save(&compose, draft.id, &content).await.unwrap();
    for _ in 0..2 {
        assert!(ask::<ClosedDraft>(&*compose, "close", json!({ "id": draft.id })).await.unwrap().kept);
    }
    let kept = desk.folder(FolderRole::Drafts);
    assert_eq!((kept.len(), kept[0].account.as_str()), (1, "home"));
    assert!(text(&desk, FolderRole::Drafts)[0].contains("secret@x.example"));

    let again: Draft = ask(&*compose, "open", json!({ "mail": kept[0].id })).await.unwrap();
    assert_eq!((again.id, &again.content), (draft.id, &content));
    save(&compose, draft.id, &content).await.unwrap();
    ask::<ClosedDraft>(&*compose, "close", json!({ "id": draft.id })).await.unwrap();
    assert_eq!(desk.folder(FolderRole::Drafts)[0].id, kept[0].id, "nothing changed, so nothing is uploaded");

    content.account = "studio".into();
    save(&compose, draft.id, &content).await.unwrap();
    ask::<ClosedDraft>(&*compose, "close", json!({ "id": draft.id })).await.unwrap();
    let kept = desk.folder(FolderRole::Drafts);
    assert_eq!((kept.len(), kept[0].account.as_str()), (1, "studio"), "the new one replaces the old one");
}

#[tokio::test]
async fn an_answer_knows_its_mail() {
    let (_, desk, compose) = compose().await;
    let mail = desk.put(FolderRole::Inbox, LETTER);
    let start = |how: &str| json!({ "answer": { "mail": mail, "how": how } });
    let mut reply: Draft = ask(&*compose, "start", start("reply_all")).await.unwrap();
    assert_eq!(reply.content.subject, "Re: Shelf");
    assert_eq!(reply.content.to, [Person { name: "Jonas Weber".into(), address: "jonas@weber.example".into() }]);
    assert_eq!(reply.content.cc, [Person { name: "Ann".into(), address: "ann@weber.example".into() }]);
    assert_eq!(reply.original.as_ref().unwrap().text.trim(), "Hello Mara");

    // Only the line above the original was added by the interface. That is nothing the person wrote.
    reply.content.original_intro = Some("Jonas wrote:".into());
    save(&compose, reply.id, &reply.content).await.unwrap();
    assert!(!ask::<ClosedDraft>(&*compose, "close", json!({ "id": reply.id })).await.unwrap().kept);

    let mut reply: Draft = ask(&*compose, "start", start("reply")).await.unwrap();
    assert!(reply.content.cc.is_empty());
    reply.content.text = "Yes".into();
    reply.content.original_intro = Some("Jonas wrote:".into());
    save(&compose, reply.id, &reply.content).await.unwrap();
    ask::<ClosedDraft>(&*compose, "close", json!({ "id": reply.id })).await.unwrap();
    let raw = &text(&desk, FolderRole::Drafts)[0];
    assert!(raw.contains("In-Reply-To: <two@weber.example>"), "{raw}");
    assert!(raw.contains("References: <one@weber.example> <two@weber.example>"), "{raw}");
    assert!(raw.contains("> Hello Mara"), "{raw}");
}

#[tokio::test]
async fn a_forwarded_mail_takes_its_files_along() {
    let (_, desk, compose) = compose().await;
    let draft: Draft = ask(&*compose, "start", json!({ "subject": "Plan" })).await.unwrap();
    let bytes: Vec<u8> = (0..2500u32).map(|n| n as u8).collect();
    attach(&compose, draft.id, "C:\\Users\\me\\plan.pdf", &bytes).await;
    let gone = attach(&compose, draft.id, "wrong.pdf", &bytes).await;
    ask::<()>(&*compose, "detach", json!({ "file": gone.id })).await.unwrap();
    ask::<ClosedDraft>(&*compose, "close", json!({ "id": draft.id })).await.unwrap();

    let mail = desk.folder(FolderRole::Drafts)[0].id;
    let forward: Draft = ask(&*compose, "start", json!({ "answer": { "mail": mail, "how": "forward" } })).await.unwrap();
    assert_eq!((forward.content.subject.as_str(), forward.content.to.len()), ("Fwd: Plan", 0));
    assert_eq!((forward.files[0].name.as_str(), forward.files[0].size, forward.files.len()), ("plan.pdf", 2500, 1));
    let sent = compose.outgoing(compose.row(forward.id).await.unwrap(), now(), false).await.unwrap();
    assert_eq!(sent.files[0].bytes, bytes);

    // Another file instead is something that the person did.
    ask::<()>(&*compose, "detach", json!({ "file": forward.files[0].id })).await.unwrap();
    attach(&compose, forward.id, "better plan.pdf", &bytes).await;
    assert!(ask::<ClosedDraft>(&*compose, "close", json!({ "id": forward.id })).await.unwrap().kept);
}

#[tokio::test]
async fn a_file_can_be_renamed_and_looked_at() {
    let (_, desk, compose) = compose().await;
    let draft: Draft = ask(&*compose, "start", json!({ "subject": "Plan" })).await.unwrap();
    let file = attach(&compose, draft.id, "scan.pdf", b"%PDF").await;
    ask::<()>(&*compose, "rename", json!({ "file": file.id, "name": " C:\\x\\plan.pdf " })).await.unwrap();
    for name in ["", "  ", "folder/"] {
        let wrong = ask::<()>(&*compose, "rename", json!({ "file": file.id, "name": name })).await.unwrap_err();
        assert_eq!(wrong.code, ErrorCode::BadRequest);
    }
    let again: Draft = ask(&*compose, "get", json!({ "id": draft.id })).await.unwrap();
    assert_eq!(again.files[0].name, "plan.pdf");
    let content: DraftFileContent = ask(&*compose, "read", json!({ "file": file.id })).await.unwrap();
    assert_eq!((content.mime.as_str(), BASE64.decode(content.data).unwrap()), ("application/pdf", b"%PDF".to_vec()));

    let half: DraftFile = ask(&*compose, "attach", json!({ "id": draft.id, "name": "a", "mime": "", "size": 9 })).await.unwrap();
    assert_eq!(ask::<Value>(&*compose, "read", json!({ "file": half.id })).await.unwrap_err().code, ErrorCode::NotFound);
    ask::<()>(&*compose, "detach", json!({ "file": half.id })).await.unwrap();

    ask::<ClosedDraft>(&*compose, "close", json!({ "id": draft.id })).await.unwrap();
    assert!(text(&desk, FolderRole::Drafts)[0].contains("plan.pdf"));
}

#[tokio::test]
async fn files_have_limits() {
    let (_, _, compose) = compose().await;
    let draft: Draft = ask(&*compose, "start", json!({})).await.unwrap();
    let file = |size: u64| json!({ "id": draft.id, "name": "a", "mime": "", "size": size });
    let half: DraftFile = ask(&*compose, "attach", file(20 << 20)).await.unwrap();
    assert_eq!(ask::<Value>(&*compose, "attach", file(6 << 20)).await.unwrap_err().code, ErrorCode::TooLarge);
    for (offset, data) in [(5, "AAAA"), (0, "not base64"), (0, "")] {
        let piece = json!({ "file": half.id, "offset": offset, "data": data });
        assert_eq!(ask::<Value>(&*compose, "upload", piece).await.unwrap_err().code, ErrorCode::BadRequest);
    }
    ask::<()>(&*compose, "upload", json!({ "file": half.id, "offset": 0, "data": "AAAA" })).await.unwrap();
    assert!(plan(&compose, draft.id).await.is_err(), "the file is not complete");
    let again: Draft = ask(&*compose, "get", json!({ "id": draft.id })).await.unwrap();
    assert!(again.files.is_empty());
    let next = json!({ "file": half.id, "offset": 3, "data": "AAAA" });
    ask::<()>(&*compose, "upload", next.clone()).await.expect("looking at a draft does not disturb whoever writes it");
    ask::<ClosedDraft>(&*compose, "close", json!({ "id": draft.id })).await.unwrap();
    assert_eq!(ask::<Value>(&*compose, "upload", next).await.unwrap_err().code, ErrorCode::NotFound);
}

#[tokio::test]
async fn a_draft_from_another_device_can_be_continued() {
    let (_, desk, compose) = compose().await;
    let mail = desk.put(FolderRole::Drafts, LETTER);
    let draft: Draft = ask(&*compose, "open", json!({ "mail": mail })).await.unwrap();
    assert_eq!((draft.content.subject.as_str(), draft.content.text.as_str()), ("Shelf", "Hello Mara"));
    assert_eq!((draft.content.to.len(), draft.content.cc.len()), (2, 1));
    let again: Draft = ask(&*compose, "open", json!({ "mail": mail })).await.unwrap();
    assert_eq!(again.id, draft.id);
    ask::<ClosedDraft>(&*compose, "close", json!({ "id": draft.id })).await.unwrap();
    assert_eq!(desk.folder(FolderRole::Drafts)[0].id, mail, "just looking changes nothing");

    let inbox = desk.put(FolderRole::Inbox, LETTER);
    assert_eq!(ask::<Value>(&*compose, "open", json!({ "mail": inbox })).await.unwrap_err().code, ErrorCode::BadRequest);
}

#[tokio::test]
async fn what_was_left_open_goes_to_the_drafts_folder() {
    let (context, desk, compose) = compose().await;
    let empty: Draft = ask(&*compose, "start", json!({})).await.unwrap();
    compose.tidy(now()).await;
    save(&compose, empty.id, &empty.content).await.expect("the window may still be open");
    context.db.run(|tx| tx.execute("UPDATE compose_drafts SET changed_at = 0", [])).await.unwrap();
    compose.tidy(now()).await;
    assert_eq!(save(&compose, empty.id, &empty.content).await.unwrap_err().code, ErrorCode::NotFound);

    let draft: Draft = ask(&*compose, "start", json!({ "account": "home" })).await.unwrap();
    save(&compose, draft.id, &DraftContent { text: "Do not lose me".into(), ..draft.content }).await.unwrap();
    compose.tidy(now() - 1000).await;
    assert!(desk.folder(FolderRole::Drafts).is_empty(), "somebody is writing");
    // The mailbox goes away meanwhile. The text is worth more than the sender. And the clock was a day ahead.
    desk.accounts.lock().unwrap().pop();
    context.db.run(|tx| tx.execute("UPDATE compose_drafts SET changed_at = changed_at + 86400000", [])).await.unwrap();
    Feature::start(&*compose).await.unwrap();
    for _ in 0..100 {
        if !desk.folder(FolderRole::Drafts).is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(text(&desk, FolderRole::Drafts)[0].contains("Do not lose me"));
    let kept: Draft = ask(&*compose, "get", json!({ "id": draft.id })).await.unwrap();
    assert_eq!(kept.content.account, "studio", "it can be sent from there");
    compose.stop().await;
}

#[tokio::test]
async fn a_mail_is_checked_before_it_is_planned() {
    let (_, desk, compose) = compose().await;
    let draft: Draft = ask(&*compose, "start", json!({})).await.unwrap();
    assert_eq!(plan(&compose, draft.id).await.unwrap_err().code, ErrorCode::RecipientMissing);
    let mut content = DraftContent { to: vec![person("jonas")], text: "Hi\n\nthere".into(), ..draft.content };
    save(&compose, draft.id, &content).await.unwrap();
    assert_eq!(plan(&compose, draft.id).await.unwrap_err().code, ErrorCode::RecipientInvalid);
    content.to = vec![person("jonas@weber.example")];
    save(&compose, draft.id, &content).await.unwrap();
    ask::<ClosedDraft>(&*compose, "close", json!({ "id": draft.id })).await.unwrap();
    assert_eq!(desk.folder(FolderRole::Drafts).len(), 1);

    assert_eq!(plan(&compose, draft.id).await.unwrap().snippet, "Hi there");
    assert!(desk.folder(FolderRole::Drafts).is_empty(), "it waits in the outbox now");
    content.text = "Too late".into();
    assert_eq!(save(&compose, draft.id, &content).await.unwrap_err().code, ErrorCode::AlreadySent);
    change(&compose, Compose::pause, draft.id).await;
    save(&compose, draft.id, &content).await.unwrap();
    change(&compose, Compose::free, draft.id).await;
    assert!(ask::<ClosedDraft>(&*compose, "close", json!({ "id": draft.id })).await.unwrap().kept);
}

#[tokio::test]
async fn suggestions_need_words() {
    let (_, _, compose) = compose().await;
    assert_eq!(ask::<Vec<Person>>(&*compose, "people", json!({ "words": " " })).await.unwrap(), []);
    assert_eq!(ask::<Vec<Person>>(&*compose, "people", json!({ "words": " jo " })).await.unwrap()[0].address, "jo@found.example");
}
