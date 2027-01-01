use std::sync::Arc;
use std::sync::Mutex as Shared;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use parcel_model::{ErrorCode, UpdatePhase};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;
use crate::OauthClients;

const FILE: &[u8] = b"a new Parcel";

/// What the pretended GitHub answers to the question for the newest release.
#[derive(Clone)]
struct Answer {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: String,
}

/// A pretended GitHub: `/releases` answers with [`Answer`], `/file` with [`FILE`]. Keeps the requests.
struct Github {
    address: String,
    answer: Shared<Answer>,
    asked: Shared<Vec<String>>,
    /// The answer to `/hashes`.
    hashes: Shared<String>,
}

impl Github {
    async fn start(answer: Answer) -> Arc<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let github = Arc::new(Self {
            address: format!("http://{}", listener.local_addr().unwrap()),
            answer: Shared::new(answer),
            asked: Shared::default(),
            hashes: Shared::default(),
        });
        let serving = github.clone();
        tokio::spawn(async move {
            loop {
                let (mut tcp, _) = listener.accept().await.unwrap();
                let github = serving.clone();
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut piece = [0; 1024];
                    while !request.ends_with(b"\r\n\r\n") {
                        let length = tcp.read(&mut piece).await.unwrap();
                        if length == 0 {
                            return;
                        }
                        request.extend_from_slice(&piece[..length]);
                    }
                    let request = String::from_utf8(request).unwrap().to_ascii_lowercase();
                    github.asked.lock().unwrap().push(request.clone());
                    let (status, headers, body) = if request.starts_with("get /file") {
                        (200, vec![], FILE.to_vec())
                    } else if request.starts_with("get /hashes") {
                        (200, vec![], github.hashes.lock().unwrap().clone().into_bytes())
                    } else {
                        let answer = github.answer.lock().unwrap().clone();
                        (answer.status, answer.headers, answer.body.into_bytes())
                    };
                    let mut head = format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n", body.len());
                    for (name, value) in headers {
                        head += &format!("{name}: {value}\r\n");
                    }
                    tcp.write_all(head.as_bytes()).await.unwrap();
                    tcp.write_all(b"\r\n").await.unwrap();
                    tcp.write_all(&body).await.unwrap();
                });
            }
        });
        github
    }

    fn set(&self, answer: Answer) {
        *self.answer.lock().unwrap() = answer;
    }

    fn questions(&self) -> Vec<String> {
        self.asked.lock().unwrap().iter().filter(|request| request.starts_with("get /releases")).cloned().collect()
    }

    fn release(&self, version: &str, digest: &str) -> Answer {
        self.releases(&[(version, "- Something new")], digest)
    }

    /// Releases in the order that GitHub gives them. The first number gets the files.
    fn releases(&self, versions: &[(&str, &str)], digest: &str) -> Answer {
        let newest = versions
            .iter()
            .map(|(version, _)| *version)
            .max_by(|one, other| if is_newer(one, other) { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Less });
        let list: Vec<Value> =
            versions.iter().map(|(version, notes)| self.one(version, notes, digest, Some(*version) == newest)).collect();
        Answer { status: 200, headers: vec![("etag", "\"one\"".into())], body: Value::Array(list).to_string() }
    }

    fn one(&self, version: &str, notes: &str, digest: &str, files: bool) -> Value {
        if !files {
            return json!({ "tag_name": format!("v{version}"), "body": notes, "published_at": "2026-12-01T10:00:00Z", "assets": [] });
        }
        json!({
            "tag_name": format!("v{version}"),
            "body": notes,
            "published_at": "2026-12-24T10:00:00Z",
            "assets": [
                { "name": format!("Parcel_{version}_x64-setup.exe"), "size": 3, "browser_download_url": "http://127.0.0.1:1/wrong" },
                { "name": "app-universal-release.apk", "size": FILE.len(), "browser_download_url": format!("{}/file", self.address), "digest": digest },
                { "name": "SHA256SUMS.txt", "size": 9, "browser_download_url": format!("{}/hashes", self.address) },
            ],
        })
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{}", Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect::<String>())
}

async fn updates(github: &Github, platform: Platform, folder: &Path) -> Arc<Updates> {
    updates_with(github, platform, folder, vec![]).await
}

async fn updates_with(github: &Github, platform: Platform, folder: &Path, keys: Vec<Vec<u8>>) -> Arc<Updates> {
    let mut context = Context::for_tests(platform, OauthClients::default());
    context.data_dir = Some(folder.to_owned());
    let source = Source {
        releases: format!("{}/releases", github.address),
        version: "1.0.0".into(),
        target: Target::of(platform),
        keys,
        allowed: |url| url.host_str() == Some("127.0.0.1"),
    };
    let updates = Updates::with(context.clone(), source);
    context.db.migrate(updates.name(), updates.migrations()).unwrap();
    updates
}

async fn call(updates: &Updates, method: &str, params: Value) -> State {
    serde_json::from_value(updates.call(method, params).await.unwrap()).unwrap()
}

/// Waits until the download in the background is over.
async fn settled(updates: &Updates) -> State {
    for _ in 0..200 {
        let state = updates.state().await.unwrap();
        if !matches!(state.phase, UpdatePhase::Downloading { .. })
            && updates.fetching.lock().unwrap().iter().all(|task| task.is_finished())
        {
            return state;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the download does not end");
}

#[tokio::test]
async fn a_new_version_is_fetched_and_checked() {
    let folder = tempfile::tempdir().unwrap();
    let github = Github::start(Answer { status: 404, headers: vec![], body: String::new() }).await;
    github.set(github.release("1.2.0", &digest(FILE)));
    let updates = updates(&github, Platform::Phone, folder.path()).await;

    let state = call(&updates, "check", json!({})).await;
    assert!(state.supported && state.auto);
    let newer = state.newer.unwrap();
    assert_eq!((newer.version.as_str(), newer.size, newer.notes.as_str()), ("1.2.0", FILE.len() as u64, "- Something new"));

    let state = settled(&updates).await;
    assert_eq!(state.phase, UpdatePhase::Ready);
    let path = installer(folder.path(), Platform::Phone).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), FILE);
    let request = &github.questions()[0];
    assert!(request.contains("user-agent: parcel/1.0.0") && request.contains("x-github-api-version"), "{request}");
}

#[tokio::test]
async fn every_version_that_was_skipped_tells_what_it_brought() {
    let folder = tempfile::tempdir().unwrap();
    let github = Github::start(Answer { status: 404, headers: vec![], body: String::new() }).await;
    let mut answer = github.releases(
        &[("1.1.0", "- Fixed"), ("1.3.0", "- Newest"), ("0.9.0", "- Old"), ("1.0.0", "- Runs"), ("1.2.0", "- Between")],
        &digest(FILE),
    );
    // Neither a draft nor a test version counts.
    let mut list: Vec<Value> = serde_json::from_str(&answer.body).unwrap();
    list.push(json!({ "tag_name": "v1.4.0", "draft": true, "body": "- Draft" }));
    list.push(json!({ "tag_name": "v1.5.0", "prerelease": true, "body": "- Test" }));
    answer.body = Value::Array(list).to_string();
    github.set(answer);
    let updates = updates(&github, Platform::Phone, folder.path()).await;

    let newer = call(&updates, "auto", json!({ "on": false })).await;
    assert!(newer.newer.is_none());
    let newer = call(&updates, "check", json!({})).await.newer.unwrap();
    assert_eq!((newer.version.as_str(), newer.notes.as_str(), newer.size), ("1.3.0", "- Newest", FILE.len() as u64));
    let earlier: Vec<(&str, &str)> = newer.earlier.iter().map(|note| (note.version.as_str(), note.notes.as_str())).collect();
    assert_eq!(earlier, [("1.2.0", "- Between"), ("1.1.0", "- Fixed")]);
}

#[tokio::test]
async fn without_any_release_nothing_is_offered() {
    let folder = tempfile::tempdir().unwrap();
    let github = Github::start(Answer { status: 200, headers: vec![], body: "[]".into() }).await;
    let updates = updates(&github, Platform::Phone, folder.path()).await;
    let state = call(&updates, "check", json!({})).await;
    assert_eq!((state.newer, state.phase), (None, UpdatePhase::Idle));
}

#[tokio::test]
async fn github_is_not_asked_more_than_needed() {
    let folder = tempfile::tempdir().unwrap();
    let github = Github::start(Answer { status: 404, headers: vec![], body: String::new() }).await;
    github.set(github.release("1.0.0", &digest(FILE)));
    let updates = updates(&github, Platform::Phone, folder.path()).await;

    // The same version as the one that runs is not offered.
    let state = call(&updates, "check", json!({})).await;
    assert_eq!((state.newer, state.phase), (None, UpdatePhase::Idle));
    // Asked again within a minute, the last answer counts.
    call(&updates, "check", json!({})).await;
    assert_eq!(github.questions().len(), 1);

    // A minute later it asks with the tag of the last answer, and an unchanged release costs nothing.
    let mut saved = updates.load().await.unwrap();
    saved.last_try = Some(now() - FRESH);
    updates.save(saved).await.unwrap();
    github.set(Answer { status: 304, headers: vec![], body: String::new() });
    call(&updates, "check", json!({})).await;
    let questions = github.questions();
    assert_eq!(questions.len(), 2);
    assert!(questions[1].contains("if-none-match: \"one\""), "{}", questions[1]);
    // By itself it only looks again in twelve hours.
    let saved = updates.load().await.unwrap();
    assert_eq!(next_look(&saved), saved.checked_at.unwrap() + EVERY);
}

#[tokio::test]
async fn parcel_waits_as_long_as_github_asks() {
    let folder = tempfile::tempdir().unwrap();
    let reset = now() / 1000 + 3600;
    let github = Github::start(Answer {
        status: 403,
        headers: vec![("x-ratelimit-remaining", "0".into()), ("x-ratelimit-reset", reset.to_string())],
        body: "{}".into(),
    })
    .await;
    let updates = updates(&github, Platform::Desktop, folder.path()).await;
    if Target::of(Platform::Desktop).is_none() {
        // A package of Linux is the business of the system.
        assert!(!call(&updates, "check", json!({})).await.supported);
        return;
    }

    let state = call(&updates, "check", json!({})).await;
    assert_eq!(state.blocked_until, Some(reset * 1000));
    assert!(matches!(state.phase, UpdatePhase::Failed { error } if error.code == ErrorCode::RateLimited));
    // Even a person who asks does not reach GitHub until then.
    let mut saved = updates.load().await.unwrap();
    saved.last_try = Some(0);
    updates.save(saved.clone()).await.unwrap();
    call(&updates, "check", json!({})).await;
    assert_eq!(github.questions().len(), 1);
    assert_eq!(next_look(&saved), reset * 1000);
}

#[tokio::test]
async fn a_damaged_download_is_thrown_away() {
    let folder = tempfile::tempdir().unwrap();
    let github = Github::start(Answer { status: 404, headers: vec![], body: String::new() }).await;
    github.set(github.release("2.0.0", &digest(b"something else")));
    let updates = updates(&github, Platform::Phone, folder.path()).await;
    call(&updates, "check", json!({})).await;

    let state = settled(&updates).await;
    assert!(matches!(state.phase, UpdatePhase::Failed { error } if error.code == ErrorCode::DownloadDamaged));
    assert!(installer(folder.path(), Platform::Phone).is_none());
    assert!(std::fs::read_dir(folder.path()).unwrap().next().is_none(), "nothing is left");
}

/// The list of hashes of a release, signed as `scripts/sign.mjs` does it.
fn signed(key: &Ed25519KeyPair, version: &str, file: &[u8]) -> String {
    let text = format!("# Parcel {version}\n{}  app-universal-release.apk\n", digest(file).trim_start_matches("sha256:"));
    let signature = BASE64_STANDARD.encode(key.sign(text.as_bytes()));
    format!("{text}# Signature: {signature}\n")
}

#[tokio::test]
async fn only_a_signed_version_is_kept() {
    let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let other = Ed25519KeyPair::from_seed_unchecked(&[8; 32]).unwrap();
    for (hashes, good) in [
        (signed(&key, "2.0.0", FILE), true),
        (signed(&other, "2.0.0", FILE), false),
        (signed(&key, "1.5.0", FILE), false),
        // GitHub names the hash of the file that lies there, but the signed one is another.
        (signed(&key, "2.0.0", b"the real Parcel"), false),
        (String::new(), false),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let github = Github::start(Answer { status: 404, headers: vec![], body: String::new() }).await;
        github.set(github.release("2.0.0", &digest(FILE)));
        *github.hashes.lock().unwrap() = hashes.clone();
        let keys = vec![key.public_key().as_ref().to_vec()];
        let updates = updates_with(&github, Platform::Phone, folder.path(), keys).await;
        call(&updates, "check", json!({})).await;
        let state = settled(&updates).await;
        assert_eq!(state.phase == UpdatePhase::Ready, good, "{hashes}");
        assert_eq!(installer(folder.path(), Platform::Phone).is_some(), good, "{hashes}");
    }
}

#[tokio::test]
async fn an_unsigned_release_is_refused_without_fetching_it() {
    let folder = tempfile::tempdir().unwrap();
    let github = Github::start(Answer { status: 404, headers: vec![], body: String::new() }).await;
    let mut answer = github.release("2.0.0", &digest(FILE));
    answer.body = answer.body.replace("SHA256SUMS.txt", "notes.txt");
    github.set(answer);
    let updates = updates_with(&github, Platform::Phone, folder.path(), vec![vec![1; 32]]).await;
    call(&updates, "check", json!({})).await;
    let state = settled(&updates).await;
    assert!(matches!(state.phase, UpdatePhase::Failed { error } if error.code == ErrorCode::DownloadDamaged));
    assert!(!github.asked.lock().unwrap().iter().any(|request| request.starts_with("get /file")));
}

#[tokio::test]
async fn what_an_older_version_kept_is_asked_for_again() {
    let folder = tempfile::tempdir().unwrap();
    let github = Github::start(Answer { status: 404, headers: vec![], body: String::new() }).await;
    github.set(github.release("2.0.0", &digest(FILE)));
    let updates = updates(&github, Platform::Phone, folder.path()).await;
    call(&updates, "auto", json!({ "on": false })).await;
    call(&updates, "check", json!({})).await;
    let mut saved = updates.load().await.unwrap();
    saved.last_try = Some(0);
    saved.release.as_mut().unwrap().file.as_mut().unwrap().name.clear();
    updates.save(saved).await.unwrap();
    call(&updates, "check", json!({})).await;
    assert!(!github.questions()[1].contains("if-none-match"));
    assert!(updates.load().await.unwrap().release.unwrap().file.unwrap().hashes.is_some());
}

#[tokio::test]
async fn without_automatic_downloads_it_only_tells() {
    let folder = tempfile::tempdir().unwrap();
    let github = Github::start(Answer { status: 404, headers: vec![], body: String::new() }).await;
    github.set(github.release("1.1.0", &digest(FILE)));
    let updates = updates(&github, Platform::Phone, folder.path()).await;

    let state = call(&updates, "auto", json!({ "on": false })).await;
    assert!(!state.auto);
    let state = call(&updates, "check", json!({})).await;
    assert_eq!(state.newer.unwrap().version, "1.1.0");
    assert_eq!(settled(&updates).await.phase, UpdatePhase::Idle);

    call(&updates, "download", json!({})).await;
    assert_eq!(settled(&updates).await.phase, UpdatePhase::Ready);
}

#[tokio::test]
async fn an_installed_version_is_thrown_away() {
    let folder = tempfile::tempdir().unwrap();
    let github = Github::start(Answer { status: 404, headers: vec![], body: String::new() }).await;
    let updates = updates(&github, Platform::Phone, folder.path()).await;
    let files = folder.path().join(FOLDER);
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join(Target::Android.file()), FILE).unwrap();
    let mut saved = updates.load().await.unwrap();
    saved.ready = Some("1.0.0".into());
    updates.save(saved).await.unwrap();

    updates.tidy().await.unwrap();
    assert!(!files.exists());
    assert_eq!(updates.load().await.unwrap().ready, None);
}

#[tokio::test]
async fn the_website_cannot_update_itself() {
    let folder = tempfile::tempdir().unwrap();
    let github = Github::start(Answer { status: 404, headers: vec![], body: String::new() }).await;
    let updates = updates(&github, Platform::Server, folder.path()).await;
    let state = call(&updates, "watch", json!({})).await;
    assert_eq!((state.supported, state.version.as_str()), (false, "1.0.0"));
    call(&updates, "check", json!({})).await;
    assert!(github.questions().is_empty());
}

#[test]
fn versions_are_compared_by_their_numbers() {
    assert!(is_newer("1.10.0", "1.9.2"));
    assert!(is_newer("v2.0", "1.9.9"));
    assert!(is_newer("1.0.1", "1.0.0"));
    assert!(is_newer("1.0.0", "1.0.0-beta"));
    assert!(!is_newer("1.0.0", "1.0.0"));
    assert!(!is_newer("1.0.0+build", "1.0.0"));
    assert!(!is_newer("0.9.0", "1.0.0"));
    assert!(!is_newer("2.0.0-beta", "1.0.0"));
    assert!(!is_newer("nightly", "1.0.0"));
}

#[test]
fn every_device_finds_its_file() {
    let asset = |name: &str| Asset { name: name.into(), size: 1, browser_download_url: String::new(), digest: None };
    let assets = [
        asset("Parcel_1.0.0_x64-setup.exe"),
        asset("Parcel_1.0.0_arm64-setup.exe"),
        asset("app-universal-release.apk"),
        asset("Parcel_1.0.0.ipa"),
        asset("Parcel_1.0.0_universal.dmg"),
        asset("Parcel_1.0.0_amd64.deb"),
        asset("Parcel_1.0.0_amd64.AppImage"),
    ];
    assert_eq!(Target::Windows { arm: false }.pick(&assets).unwrap().name, "Parcel_1.0.0_x64-setup.exe");
    assert_eq!(Target::Windows { arm: true }.pick(&assets).unwrap().name, "Parcel_1.0.0_arm64-setup.exe");
    assert_eq!(Target::Android.pick(&assets).unwrap().name, "app-universal-release.apk");
    assert_eq!(Target::Ios.pick(&assets).unwrap().name, "Parcel_1.0.0.ipa");
    assert_eq!(Target::Mac.pick(&assets).unwrap().name, "Parcel_1.0.0_universal.dmg");
    if cfg!(target_arch = "x86_64") {
        assert_eq!(Target::AppImage.pick(&assets).unwrap().name, "Parcel_1.0.0_amd64.AppImage");
        assert!(Target::AppImage.pick(&assets[..6]).is_none());
    }
    assert!(Target::Android.pick(&assets[..2]).is_none());
    assert!(Target::Ios.pick(&assets[..3]).is_none());
}
