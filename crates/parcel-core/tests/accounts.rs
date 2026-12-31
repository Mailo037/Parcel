//! Connecting mailboxes as the interface does it, against mail servers on this computer.

use std::path::Path;
use std::sync::Arc;

use parcel_core::model::{Account, AccountState, Call, Color, ErrorCode, Event, Security, ServerSettings, Stamp};
use parcel_core::{Config, Engine, MemorySecrets, OauthClients, Platform, SecretStore};
use serde_json::{Value, json};

#[allow(dead_code)] // The unit tests need the rest.
#[path = "../src/features/accounts/tests/imap.rs"]
mod imap;

use imap::Imap;

struct Parcel {
    engine: Engine,
    secrets: Arc<MemorySecrets>,
    dir: tempfile::TempDir,
}

impl Parcel {
    async fn on(platform: Platform) -> Self {
        let (dir, secrets) = (tempfile::tempdir().unwrap(), Arc::new(MemorySecrets::default()));
        Self { engine: open(dir.path(), secrets.clone(), platform).await, secrets, dir }
    }

    async fn call(&self, method: &str, params: Value) -> Result<Value, ErrorCode> {
        self.engine.call(Call { method: format!("accounts.{method}"), params }).await.map_err(|error| error.code)
    }

    async fn add(&self, provider: &str, address: &str, password: &str, servers: &ServerSettings) -> Result<Account, ErrorCode> {
        let params = json!({ "provider": provider, "address": address, "password": password, "servers": servers });
        self.call("add", params).await.map(|account| serde_json::from_value(account).unwrap())
    }

    async fn list(&self) -> Vec<Account> {
        serde_json::from_value(self.call("list", json!({})).await.unwrap()).unwrap()
    }

    async fn password(&self, id: &str) -> Option<String> {
        self.secrets.get(&format!("account/{id}/password")).await.unwrap()
    }
}

async fn open(dir: &Path, secrets: Arc<MemorySecrets>, platform: Platform) -> Engine {
    Engine::open(Config { data_dir: dir.into(), secrets, platform, oauth: OauthClients::default() }).await.unwrap()
}

/// The user names that were tried for a new mailbox. Mailboxes that are connected sign in as well, to load their mail.
fn tries(imap: &Imap, start: &str) -> Vec<String> {
    let mut tries = imap.tries();
    tries.retain(|name| name.starts_with(start));
    tries.dedup();
    tries
}

#[tokio::test]
async fn a_mailbox_is_connected_and_still_there_after_a_restart() {
    let mut parcel = Parcel::on(Platform::Desktop).await;
    let imap = Imap::plain(&[("ana@studio.example", "correct horse"), ("ana@gmail.com", "abcdefghijklmnop")]).await;
    let mut events = parcel.engine.events();

    let first = parcel.add("other", " ana@Studio.example ", "correct horse", &imap.servers("")).await.unwrap();
    assert_eq!((first.address.as_str(), first.name.as_str()), ("ana@studio.example", "Studio"));
    assert_eq!((first.state.clone(), first.provider.as_str(), first.unread), (AccountState::Syncing, "other", 0));
    assert_eq!(parcel.password(&first.id).await.as_deref(), Some("correct horse"));
    assert_eq!(events.recv().await.unwrap(), Event::AccountsChanged);

    // Google shows app passwords in groups of four.
    let second = parcel.add("gmail", "ana@gmail.com", "abcd efgh\u{a0}ijkl mnop ", &imap.servers("")).await.unwrap();
    assert_eq!((second.name.as_str(), second.provider.as_str()), ("Gmail", "gmail"));
    assert_eq!(parcel.password(&second.id).await.as_deref(), Some("abcdefghijklmnop"));
    assert_ne!((first.id.as_str(), first.stamp), (second.id.as_str(), second.stamp));

    parcel.engine.stop().await;
    parcel.engine = open(parcel.dir.path(), parcel.secrets.clone(), Platform::Desktop).await;
    let mut list = parcel.list().await;
    // The sync is at work already and finds out that this server has no mail.
    list.iter_mut().for_each(|account| account.state = AccountState::Syncing);
    assert_eq!(list, [first, second], "in the order of adding");
    let file = std::fs::read(parcel.dir.path().join("parcel.db")).unwrap();
    let journal = std::fs::read(parcel.dir.path().join("parcel.db-wal")).unwrap_or_default();
    for part in [b"correct horse".as_slice(), b"abcdefghijklmnop"] {
        assert!(!file.windows(part.len()).chain(journal.windows(part.len())).any(|bytes| bytes == part));
    }
}

#[tokio::test]
async fn names_stamps_and_colors_are_shared_out() {
    let parcel = Parcel::on(Platform::Desktop).await;
    let users: Vec<_> = (0..6).map(|number| format!("ana{number}@studio.example")).collect();
    let imap = Imap::plain(&users.iter().map(|user| (user.as_str(), "x")).collect::<Vec<_>>()).await;
    for user in &users {
        parcel.add("other", user, "x", &imap.servers(user)).await.unwrap();
    }
    let list = parcel.list().await;
    let names: Vec<_> = list.iter().map(|account| account.name.as_str()).collect();
    assert_eq!(names, ["Studio", "Studio 2", "Studio 3", "Studio 4", "Studio 5", "Studio 6"]);
    let stamps: Vec<_> = list.iter().map(|account| account.stamp).collect();
    assert_eq!(stamps, Stamp::PICTURES[..6]);
    let colors: Vec<_> = list.iter().map(|account| account.color).collect();
    assert_eq!(colors, Color::ALL[..6]);
}

#[tokio::test]
async fn a_refused_sign_in_saves_nothing() {
    let parcel = Parcel::on(Platform::Desktop).await;
    let imap = Imap::plain(&[("ana", "right")]).await;
    let refused = parcel.add("other", "ana@x.example", "wrong", &imap.servers("ana@x.example")).await;
    assert_eq!(refused.unwrap_err(), ErrorCode::SignInFailed);
    assert_eq!(imap.tries(), ["ana@x.example", "ana"], "the address, then the part before the @");
    assert!(parcel.list().await.is_empty());

    // Somebody who types a user name knows it.
    let refused = parcel.add("other", "ana@x.example", "right", &imap.servers("someone")).await;
    assert_eq!((refused.unwrap_err(), imap.tries()), (ErrorCode::SignInFailed, vec!["someone".to_owned()]));

    parcel.add("other", "ana@x.example", "right", &imap.servers("")).await.unwrap();
    assert_eq!(tries(&imap, "ana"), ["ana@x.example", "ana"]);
}

#[tokio::test]
async fn icloud_takes_the_short_name_first() {
    let parcel = Parcel::on(Platform::Desktop).await;
    let imap = Imap::plain(&[("ana", "x"), ("ben@icloud.com", "x")]).await;
    parcel.add("icloud", "ana@icloud.com", "x", &imap.servers("")).await.unwrap();
    assert_eq!(tries(&imap, "ana"), ["ana"]);
    parcel.add("icloud", "ben@icloud.com", "x", &imap.servers("ben")).await.unwrap();
    assert_eq!(tries(&imap, "ben"), ["ben", "ben@icloud.com"]);
}

#[tokio::test]
async fn yandex_may_mean_the_password_or_the_switch() {
    let parcel = Parcel::on(Platform::Desktop).await;
    let imap = Imap::plain(&[("ana@yandex.com", "right")]).await;
    *imap.refusal.lock().unwrap() = "NO [AUTHENTICATIONFAILED] AUTHENTICATE invalid credentials or IMAP is disabled, sc=x1";
    let refused = parcel.add("yandex", "ana@yandex.com", "wrong", &imap.servers("")).await;
    assert_eq!(refused.unwrap_err(), ErrorCode::ImapDisabled);
    assert_eq!(imap.tries(), ["ana", "ana@yandex.com"]);
    parcel.add("yandex", "ana@yandex.com", "right", &imap.servers("")).await.unwrap();
}

#[tokio::test]
async fn a_self_signed_certificate_needs_an_agreement() {
    let parcel = Parcel::on(Platform::Desktop).await;
    let imap = Imap::self_signed(&[("ana@x.example", "x"), ("ana@x.example", "new")]).await;
    let mut params = json!({
        "provider": "other", "address": "ana@x.example", "password": "x", "servers": imap.servers("ana@x.example"),
    });
    let call = Call { method: "accounts.add".into(), params: params.clone() };
    let error = parcel.engine.call(call).await.unwrap_err();
    assert_eq!((error.code, error.detail.as_ref()), (ErrorCode::CertificateUntrusted, Some(&imap.fingerprint)));
    assert!(imap.tries().is_empty(), "no password before the agreement");

    params["trust_certificate"] = json!("0".repeat(64));
    assert_eq!(parcel.call("add", params.clone()).await, Err(ErrorCode::CertificateUntrusted));
    params["trust_certificate"] = json!(imap.fingerprint);
    let id = parcel.call("add", params).await.unwrap()["id"].clone();
    // The agreement is saved with the mailbox.
    parcel.call("sign_in", json!({ "id": id, "password": "new" })).await.unwrap();
}

#[tokio::test]
async fn bridge_is_trusted_on_this_computer_only() {
    let parcel = Parcel::on(Platform::Desktop).await;
    let bridge = Imap::self_signed(&[("ana@proton.me", "from bridge")]).await;
    let account = parcel.add("proton", "ana@proton.me", "from bridge", &bridge.servers("")).await.unwrap();
    assert_eq!(account.name, "Proton Mail");
    parcel.call("sign_in", json!({ "id": account.id, "password": "from bridge" })).await.unwrap();

    let mut nobody = bridge.servers("");
    nobody.imap.port = 1;
    let error = parcel.add("proton", "ben@proton.me", "x", &nobody).await.unwrap_err();
    assert_eq!(error, ErrorCode::BridgeNotRunning);
    let error = parcel.add("other", "ben@x.example", "x", &nobody).await.unwrap_err();
    assert_eq!(error, ErrorCode::ServerUnreachable);

    let phone = Parcel::on(Platform::Phone).await;
    let error = phone.add("proton", "ana@proton.me", "from bridge", &bridge.servers("")).await.unwrap_err();
    assert_eq!(error, ErrorCode::Unsupported);
}

#[tokio::test]
async fn the_same_mailbox_is_connected_once() {
    let parcel = Parcel::on(Platform::Desktop).await;
    let imap = Imap::plain(&[("ana@x.example", "x"), ("Ana@x.example", "x"), ("ana.bell@gmail.com", "x")]).await;
    parcel.add("other", "ana@x.example", "x", &imap.servers("")).await.unwrap();
    parcel.add("gmail", "ana.bell@gmail.com", "x", &imap.servers("")).await.unwrap();
    let other = Imap::plain(&[]).await;
    for address in ["ana@x.example", "ANA@X.example", "anabell@googlemail.com"] {
        assert_eq!(parcel.add("other", address, "x", &other.servers("")).await.unwrap_err(), ErrorCode::AlreadyConnected);
    }
    assert!(other.tries().is_empty());

    // Two at the same time: one of them wins, and the other leaves no password behind.
    let imap = Imap::plain(&[("ben@x.example", "x")]).await;
    let servers = imap.servers("");
    let (one, two) =
        tokio::join!(parcel.add("other", "ben@x.example", "x", &servers), parcel.add("other", "ben@x.example", "x", &servers));
    assert_eq!([one.is_ok(), two.is_ok()].iter().filter(|good| **good).count(), 1);
    assert_eq!(one.and(two).unwrap_err(), ErrorCode::AlreadyConnected);
    assert_eq!(parcel.list().await.len(), 3);
}

#[tokio::test]
async fn a_new_password_replaces_the_old_one_only_when_it_works() {
    let parcel = Parcel::on(Platform::Desktop).await;
    let imap = Imap::plain(&[("ana@x.example", "old")]).await;
    let id = parcel.add("other", "ana@x.example", "old", &imap.servers("")).await.unwrap().id;
    let wrong = parcel.call("sign_in", json!({ "id": id, "password": "new" })).await;
    assert_eq!(wrong, Err(ErrorCode::SignInFailed));
    assert_eq!(parcel.password(&id).await.as_deref(), Some("old"));
    imap.allow("ana@x.example", "new");
    parcel.call("sign_in", json!({ "id": id, "password": "new" })).await.unwrap();
    assert_eq!(parcel.password(&id).await.as_deref(), Some("new"));
    assert_eq!(parcel.call("sign_in", json!({ "id": "gone", "password": "new" })).await, Err(ErrorCode::NotFound));
}

#[tokio::test]
async fn a_mailbox_can_be_renamed_and_removed() {
    let parcel = Parcel::on(Platform::Desktop).await;
    let imap = Imap::plain(&[("ana@x.example", "x")]).await;
    let id = parcel.add("other", "ana@x.example", "x", &imap.servers("")).await.unwrap().id;

    let change =
        json!({ "id": id, "name": " Work ", "sender_name": "Ana Bell\r\nBcc: x@x.example", "stamp": "club", "color": "rose" });
    let account: Account = serde_json::from_value(parcel.call("update", change).await.unwrap()).unwrap();
    assert_eq!((account.name.as_str(), account.stamp, account.color), ("Work", Stamp::Club, Color::Rose));
    assert!(!account.sender_name.contains(['\r', '\n']) && account.sender_name.starts_with("Ana Bell"));
    parcel.call("update", json!({ "id": id, "sender_name": "" })).await.unwrap();
    let account = parcel.list().await.remove(0);
    assert_eq!((account.name.as_str(), account.sender_name.as_str(), account.stamp), ("Work", "", Stamp::Club));
    assert_eq!(parcel.call("update", json!({ "id": id, "name": " " })).await, Err(ErrorCode::BadRequest));
    assert_eq!(parcel.call("update", json!({ "id": "gone", "name": "x" })).await, Err(ErrorCode::NotFound));

    let mut events = parcel.engine.events();
    parcel.call("remove", json!({ "id": id })).await.unwrap();
    assert_eq!(events.recv().await.unwrap(), Event::AccountsChanged);
    assert!(parcel.list().await.is_empty());
    assert_eq!(parcel.password(&id).await, None);
    assert_eq!(parcel.call("remove", json!({ "id": id })).await, Err(ErrorCode::NotFound));
    parcel.add("other", "ana@x.example", "x", &imap.servers("")).await.unwrap();
}

#[tokio::test]
async fn what_cannot_work_is_refused_before_a_password_is_sent() {
    let parcel = Parcel::on(Platform::Desktop).await;
    let imap = Imap::plain(&[]).await;
    let good = imap.servers("");
    for (provider, address, code) in [
        ("other", "nonsense", ErrorCode::BadRequest),
        ("outlook", "ana@outlook.com", ErrorCode::OauthNotConfigured),
        ("tuta", "ana@tuta.com", ErrorCode::Unsupported),
    ] {
        assert_eq!(parcel.add(provider, address, "x", &good).await.unwrap_err(), code, "{provider}");
    }
    assert_eq!(parcel.add("other", "ana@x.example", "", &good).await.unwrap_err(), ErrorCode::BadRequest);

    let mut open = good.clone();
    open.smtp.host = "smtp.x.example".into();
    assert_eq!(parcel.add("other", "ana@x.example", "x", &open).await.unwrap_err(), ErrorCode::TlsFailed);
    let mut odd = good.clone();
    odd.imap.host = "imap x".into();
    odd.imap.security = Security::Tls;
    assert_eq!(parcel.add("other", "ana@x.example", "x", &odd).await.unwrap_err(), ErrorCode::BadRequest);
    assert!(imap.tries().is_empty());

    let unknown = json!({ "provider": "other", "address": "ana@x.example", "password": "x" });
    assert_eq!(parcel.call("add", unknown).await, Err(ErrorCode::ServerUnknown));

    // An error goes into the log, so it must not repeat what was in the wrong place.
    let call = Call { method: "accounts.sign_in".into(), params: json!({ "id": 7, "password": ["hunter2"] }) };
    assert!(!parcel.engine.call(call).await.unwrap_err().to_string().contains("hunter2"));
}
