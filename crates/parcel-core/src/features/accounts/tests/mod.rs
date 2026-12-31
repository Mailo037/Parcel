//! The sign-in page of a provider from start to end, against a provider and a mail server on this computer.
//! Everything that needs no page is tested from outside in `tests/accounts.rs`.

#[allow(dead_code)] // `tests/accounts.rs` needs the rest.
pub mod imap;

use std::collections::{HashMap, VecDeque};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use parcel_model::{AddAccount, OauthAnswer, OauthPage, OauthStart};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast::Receiver;
use url::Url;

use self::imap::Imap;
use super::*;
use crate::{OauthClient, OauthClients};

const MAIL: &str = "https://mail.google.com/";

type Form = HashMap<String, String>;

/// The token address of a provider. It gives the answers it was told, one after the other.
#[derive(Clone, Default)]
struct Company {
    url: String,
    answers: Arc<Mutex<VecDeque<(u16, Value)>>>,
    forms: Arc<Mutex<Vec<Form>>>,
}

impl Company {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let company = Self { url: format!("http://{}", listener.local_addr().unwrap()), ..Self::default() };
        let me = company.clone();
        tokio::spawn(async move {
            while let Ok((mut tcp, _)) = listener.accept().await {
                let mut request = String::new();
                let body = loop {
                    let mut part = [0; 4096];
                    let size = tcp.read(&mut part).await.unwrap();
                    request.push_str(std::str::from_utf8(&part[..size]).unwrap());
                    let Some((head, body)) = request.split_once("\r\n\r\n") else { continue };
                    let length =
                        head.to_lowercase().split("content-length: ").nth(1).map(|rest| rest.lines().next().unwrap().parse());
                    if body.len() >= length.unwrap().unwrap() {
                        break body;
                    }
                };
                me.forms.lock().unwrap().push(url::form_urlencoded::parse(body.as_bytes()).into_owned().collect());
                let (status, answer) = me.answers.lock().unwrap().pop_front().unwrap_or((500, json!({})));
                // Text stands for a page, which is no JSON.
                let answer = answer.as_str().map_or_else(|| answer.to_string(), str::to_owned);
                // Slow enough for others to come in between.
                tokio::time::sleep(Duration::from_millis(30)).await;
                let head = format!("HTTP/1.1 {status} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", answer.len());
                tcp.write_all((head + &answer).as_bytes()).await.unwrap();
            }
        });
        company
    }

    fn answer(&self, status: u16, answer: Value) {
        self.answers.lock().unwrap().push_back((status, answer));
    }

    /// Tokens for somebody who said yes.
    fn agree(&self, access: &str, claims: Value) {
        let id_token = format!("e30.{}.x", BASE64.encode(claims.to_string()));
        self.answer(
            200,
            json!({
                "access_token": access, "refresh_token": "refresh 1", "expires_in": 3600, "token_type": "Bearer",
                "scope": format!("openid {MAIL}"), "id_token": id_token,
            }),
        );
    }

    fn forms(&self) -> Vec<Form> {
        std::mem::take(&mut *self.forms.lock().unwrap())
    }
}

struct Place {
    accounts: Arc<Accounts>,
    company: Company,
    imap: Imap,
    events: Receiver<Event>,
}

/// Nobody knows anything.
struct Nothing;

#[async_trait]
impl Lookup for Nothing {
    async fn file(&self, _url: &str) -> Option<String> {
        None
    }
    async fn mx(&self, _domain: &str) -> Option<String> {
        None
    }
    async fn srv(&self, _service: &str, _domain: &str) -> Option<(String, u16)> {
        None
    }
}

async fn place(platform: Platform, redirect: Option<&str>) -> Place {
    let (company, imap) = (Company::start().await, Imap::plain(&[]).await);
    let entry = |id: &str, whose: &str, domains: &[&str], off: bool| {
        json!({
            "id": id, "name": "Example Mail", "domains": domains, "imap": imap.endpoint(), "smtp": imap.endpoint(),
            "sign_in": ["oauth", "app_password"], "oauth": whose, "imap_off_by_default": off,
            "quirks": if id == "outlook" { json!(["graph_send"]) } else { json!([]) },
        })
    };
    let table = json!([
        entry("gmail", "google", &["g.example"], false),
        entry("google_workspace", "google", &[], false),
        entry("outlook", "microsoft", &["m.example"], true),
        entry("microsoft365", "microsoft", &[], false),
    ]);
    let authority = || Authority { authorize: "https://login.example/auth?x=1".into(), token: company.url.clone() };
    let world = World {
        table: Table::parse(&table.to_string()).unwrap(),
        lookup: Arc::new(Nothing),
        google: authority(),
        microsoft: authority(),
        ..World::real(platform)
    };
    let client = |id: &str| Some(OauthClient { id: id.into(), secret: Some(format!("{id} secret")) });
    let oauth =
        OauthClients { google: client("google id"), microsoft: client("microsoft id"), redirect: redirect.map(str::to_owned) };
    let context = Context::for_tests(platform, oauth);
    context.db.migrate("accounts", store::MIGRATIONS).unwrap();
    let events = context.events();
    Place { accounts: Accounts::with(context, world), company, imap, events }
}

impl Place {
    async fn open(&self, provider: &str, account: Option<&str>) -> (OauthPage, Form) {
        let account = account.map(str::to_owned);
        let start = OauthStart { provider: provider.into(), address: Some("ana@g.example".into()), account };
        let page = self.accounts.oauth_start(start).await.unwrap();
        let asked = Url::parse(&page.url).unwrap().query_pairs().into_owned().collect();
        (page, asked)
    }

    /// The end of a sign-in page. Everything else that happens meanwhile is skipped.
    async fn end(&mut self, page: &OauthPage) -> Result<AccountId, ErrorCode> {
        loop {
            let event = tokio::time::timeout(Duration::from_secs(10), self.events.recv()).await.unwrap().unwrap();
            match event {
                Event::OauthDone { flow, account } if flow == page.flow => return Ok(account),
                Event::OauthFailed { flow, error } if flow == page.flow => return Err(error.code),
                _ => {}
            }
        }
    }

    /// Signs in as `address` and answers with the id of the new mailbox.
    async fn connect(&mut self, address: &str) -> AccountId {
        self.imap.allow(address, "access 1");
        self.company.agree("access 1", json!({ "aud": "google id", "email": address }));
        let (page, asked) = self.open("gmail", None).await;
        come_back(&asked, "code=good").await;
        let id = self.end(&page).await.unwrap();
        self.company.forms();
        id
    }

    async fn secret(&self, key: String) -> Option<String> {
        self.accounts.context.secrets.get(&key).await.unwrap()
    }

    async fn state(&self) -> AccountState {
        self.accounts.list().await.unwrap().remove(0).state
    }
}

/// What the browser does at the end.
async fn come_back(asked: &Form, answer: &str) -> String {
    let url = Url::parse(&asked["redirect_uri"]).unwrap();
    let mut tcp = TcpStream::connect(("127.0.0.1", url.port().unwrap())).await.unwrap();
    let state = &asked["state"];
    tcp.write_all(format!("GET /?{answer}&state={state} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).await.unwrap();
    let mut page = String::new();
    tcp.read_to_string(&mut page).await.unwrap();
    page
}

fn token(access: ApiResult<Access>) -> String {
    match access.unwrap().proof {
        Proof::Token(token) => token,
        Proof::Password(_) => panic!("expected a token"),
    }
}

#[tokio::test]
async fn google_in_the_app() {
    let mut place = place(Platform::Desktop, None).await;
    let mut changes = place.accounts.watch();
    place.imap.allow("ana@g.example", "access 1");
    place.company.agree("access 1", json!({ "aud": "google id", "email": "ana@g.example" }));
    let (page, asked) = place.open("gmail", None).await;
    assert!(page.url.starts_with("https://login.example/auth?x=1&"));
    assert!(asked["redirect_uri"].starts_with("http://127.0.0.1:"));
    assert_eq!(asked["scope"], format!("openid email {MAIL}"));
    assert_eq!((asked["login_hint"].as_str(), asked["code_challenge_method"].as_str()), ("ana@g.example", "S256"));
    assert!(!asked.contains_key("prompt") && !page.url.contains("secret"));

    assert!(come_back(&asked, "code=good%2F1").await.contains("go back to Parcel"));
    let id = place.end(&page).await.unwrap();
    let form = place.company.forms().remove(0);
    assert_eq!((form["code"].as_str(), form["grant_type"].as_str()), ("good/1", "authorization_code"));
    assert_eq!((&form["redirect_uri"], form["client_secret"].as_str()), (&asked["redirect_uri"], "google id secret"));
    assert_eq!(BASE64.encode(Sha256::digest(&form["code_verifier"])), asked["code_challenge"]);

    let account = place.accounts.list().await.unwrap().remove(0);
    assert_eq!((&account.id, account.address.as_str(), account.provider.as_str()), (&id, "ana@g.example", "gmail"));
    assert_eq!((account.name.as_str(), account.state), ("Example Mail", AccountState::Syncing));
    assert_eq!(place.secret(oauth_key(&id)).await.as_deref(), Some("refresh 1"));
    assert!(changes.has_changed().unwrap());
    changes.mark_unchanged();
    // The first token is still good.
    assert_eq!(token(place.accounts.access(&id).await), "access 1");
    assert!(place.company.forms().is_empty() && !changes.has_changed().unwrap());

    place.accounts.remove(id.clone()).await.unwrap();
    assert_eq!(place.secret(oauth_key(&id)).await, None);
    assert_eq!(place.accounts.access(&id).await.err().unwrap().code, ErrorCode::NotFound);
}

#[tokio::test]
async fn microsoft_in_the_app_sends_no_secret() {
    let mut place = place(Platform::Desktop, None).await;
    // A company: the name of the account is not the address of the mailbox.
    place.imap.allow("a.bell@firm.example", "access 1");
    let claims = json!({
        "aud": ["microsoft id"], "email": "ana@firm.example", "preferred_username": "a.bell@firm.example", "tid": "their own",
    });
    place.company.agree("access 1", claims);
    let (page, asked) = place.open("outlook", None).await;
    assert!(asked["redirect_uri"].starts_with("http://localhost:"));
    assert!(asked["scope"].contains("offline_access") && asked["scope"].contains("/IMAP.AccessAsUser.All"));
    assert!(asked["scope"].ends_with(" https://graph.microsoft.com/Mail.Send"));
    assert_eq!(asked["prompt"], "select_account");
    come_back(&asked, "code=good").await;
    let id = place.end(&page).await.unwrap();
    let form = place.company.forms().remove(0);
    assert!(!form.contains_key("client_secret"));
    assert!(form["scope"].contains("/SMTP.Send") && !form["scope"].contains("graph"), "a token is for one service");
    let access = place.accounts.access(&id).await.unwrap();
    assert_eq!((access.account.address.as_str(), access.account.name.as_str()), ("ana@firm.example", "Firm"));
    assert_eq!((access.account.provider.as_str(), access.servers.smtp_user()), ("microsoft365", "a.bell@firm.example"));

    place.accounts.forget_token(&id).await;
    place.company.answer(200, json!({ "access_token": "access 2", "refresh_token": "refresh 2", "expires_in": 3600 }));
    assert_eq!(token(place.accounts.access(&id).await), "access 2");
    let form = place.company.forms().remove(0);
    assert!(!form.contains_key("client_secret") && form["scope"].starts_with("offline_access https://outlook.office.com/"));
}

#[tokio::test]
async fn the_website_gets_its_answer_from_outside() {
    let mut place = place(Platform::Server, Some("https://mail.x.example/oauth/callback")).await;
    place.imap.allow("ana@m.example", "access 1");
    place.company.agree("access 1", json!({ "aud": "microsoft id", "preferred_username": "ana@m.example" }));
    let (page, asked) = place.open("outlook", None).await;
    assert_eq!(asked["redirect_uri"], "https://mail.x.example/oauth/callback");
    let answer = |state: &str| OauthAnswer { state: state.into(), code: Some("good".into()), error: None };
    assert_eq!(place.accounts.oauth_answer(answer("other")).unwrap_err().code, ErrorCode::OauthFailed);
    place.accounts.oauth_answer(answer(&asked["state"])).unwrap();
    assert!(place.accounts.oauth_answer(answer(&asked["state"])).is_err(), "an answer counts once");
    place.end(&page).await.unwrap();
    assert_eq!(place.company.forms().remove(0)["client_secret"], "microsoft id secret");

    let (_, asked) = place.open("gmail", None).await;
    assert_eq!((asked["access_type"].as_str(), asked["prompt"].as_str()), ("offline", "consent"));
}

#[tokio::test]
async fn everything_that_can_go_wrong_on_the_page() {
    let mut place = place(Platform::Desktop, None).await;
    let good = json!({ "aud": "google id", "email": "ana@g.example" });
    for (answer, code) in [("error=access_denied", ErrorCode::OauthCancelled), ("error=x", ErrorCode::OauthFailed)] {
        let (page, asked) = place.open("gmail", None).await;
        come_back(&asked, answer).await;
        assert_eq!(place.end(&page).await, Err(code), "{answer}");
    }
    assert!(place.company.forms().is_empty());

    let tokens = |scope: &str, claims: &Value| {
        let id_token = format!("e30.{}.x", BASE64.encode(claims.to_string()));
        json!({ "access_token": "access 1", "refresh_token": "r", "expires_in": 9, "scope": scope, "id_token": id_token })
    };
    let mut no_refresh = tokens(MAIL, &good);
    no_refresh.as_object_mut().unwrap().remove("refresh_token");
    for (status, answer, code) in [
        (400, json!({ "error": "invalid_grant" }), ErrorCode::OauthFailed),
        (503, json!({}), ErrorCode::Offline),
        (200, json!({ "nonsense": 1 }), ErrorCode::OauthFailed),
        (200, no_refresh, ErrorCode::OauthFailed),
        // The person took the tick for the mail away.
        (200, tokens("openid email", &good), ErrorCode::OauthCancelled),
        (200, tokens(MAIL, &json!({ "aud": "another app", "email": "ana@g.example" })), ErrorCode::OauthFailed),
        (200, tokens(MAIL, &json!({ "aud": "google id" })), ErrorCode::OauthFailed),
        // The mail server does not know the token.
        (200, tokens(MAIL, &good), ErrorCode::SignInFailed),
    ] {
        place.company.answer(status, answer.clone());
        let (page, asked) = place.open("gmail", None).await;
        come_back(&asked, "code=good").await;
        assert_eq!(place.end(&page).await, Err(code), "{status} {answer}");
    }

    // Outlook has IMAP switched off at first and does not say so.
    place.company.agree("access 1", json!({ "aud": "microsoft id", "email": "ana@m.example" }));
    let (page, asked) = place.open("outlook", None).await;
    come_back(&asked, "code=good").await;
    assert_eq!(place.end(&page).await, Err(ErrorCode::ImapDisabled));
    assert!(place.accounts.list().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_page_can_be_cancelled_and_does_not_stay_open_forever() {
    let mut place = place(Platform::Desktop, None).await;
    let (page, asked) = place.open("gmail", None).await;
    place.accounts.oauth_cancel(&page.flow);
    assert_eq!(place.end(&page).await, Err(ErrorCode::OauthCancelled));
    tokio::time::sleep(Duration::from_millis(50)).await;
    let port = Url::parse(&asked["redirect_uri"]).unwrap().port().unwrap();
    assert!(TcpStream::connect(("127.0.0.1", port)).await.is_err(), "nobody listens any more");
    place.accounts.oauth_cancel(&page.flow);

    let world = World { flow_limit: Duration::from_millis(50), ..World::real(Platform::Desktop) };
    place.accounts = Accounts::with(place.accounts.context.clone(), world);
    let (page, _) = place.open("gmail", None).await;
    assert_eq!(place.end(&page).await, Err(ErrorCode::Timeout));
}

#[tokio::test]
async fn signing_in_again_only_works_for_the_same_mailbox() {
    let mut place = place(Platform::Desktop, None).await;
    place.imap.allow("ana@g.example", "password");
    let add = AddAccount {
        provider: "gmail".into(),
        address: "Ana@G.example".into(),
        password: "password".into(),
        servers: None,
        trust_certificate: None,
    };
    let id = place.accounts.add(AddAccount { servers: Some(place.imap.servers("ana@g.example")), ..add }).await.unwrap().id;
    place.accounts.set_state(&id, AccountState::SignInNeeded).await.unwrap();
    let before = place.accounts.connected().await.unwrap();

    place.imap.allow("ben@g.example", "access 1");
    place.company.agree("access 1", json!({ "aud": "google id", "email": "ben@g.example" }));
    let (page, asked) = place.open("gmail", Some(&id)).await;
    assert_eq!(asked["login_hint"], "Ana@g.example");
    come_back(&asked, "code=good").await;
    assert_eq!(place.end(&page).await, Err(ErrorCode::OauthFailed));
    assert_eq!(place.accounts.connected().await.unwrap(), before);

    place.imap.allow("ana@g.example", "access 1");
    let ana = json!({ "aud": "google id", "email": "ana@g.example" });
    place.company.agree("access 1", ana.clone());
    let (page, asked) = place.open("gmail", Some(&id)).await;
    come_back(&asked, "code=good").await;
    assert_eq!(place.end(&page).await.as_ref(), Ok(&id));
    assert_eq!(place.state().await, AccountState::Syncing);
    assert!(place.accounts.connected().await.unwrap()[0].1 > before[0].1);
    assert_eq!(place.secret(password_key(&id)).await, None);
    assert_eq!(token(place.accounts.access(&id).await), "access 1");

    // Without naming the mailbox it is a second one with the same address.
    place.company.agree("access 1", ana);
    let (page, asked) = place.open("gmail", None).await;
    come_back(&asked, "code=good").await;
    assert_eq!(place.end(&page).await, Err(ErrorCode::AlreadyConnected));

    // Back to a password. The token goes away.
    let again = parcel_model::SignInAgain { id: id.clone(), password: "password".into(), trust_certificate: None };
    place.accounts.sign_in(again).await.unwrap();
    assert_eq!(place.secret(oauth_key(&id)).await, None);
    assert!(matches!(place.accounts.access(&id).await.unwrap().proof, Proof::Password(password) if password == "password"));

    let other = OauthStart { provider: "outlook".into(), address: None, account: Some(id) };
    assert_eq!(place.accounts.oauth_start(other).await.unwrap_err().code, ErrorCode::BadRequest);
}

#[tokio::test]
async fn one_renewal_serves_everybody_and_keeps_the_new_refresh_token() {
    let mut place = place(Platform::Desktop, None).await;
    let id = place.connect("ana@g.example").await;
    place.accounts.forget_token(&id).await;
    place.company.answer(200, json!({ "access_token": "access 2", "refresh_token": "refresh 2", "expires_in": 3600 }));
    let all = futures_util::future::join_all((0..8).map(|_| place.accounts.access(&id))).await;
    assert!(all.into_iter().all(|access| token(access) == "access 2"));
    let forms = place.company.forms();
    assert_eq!((forms.len(), forms[0]["refresh_token"].as_str()), (1, "refresh 1"));
    assert_eq!((forms[0]["grant_type"].as_str(), forms[0]["client_id"].as_str()), ("refresh_token", "google id"));
    assert_eq!(place.secret(oauth_key(&id)).await.as_deref(), Some("refresh 2"));

    place.accounts.forget_token(&id).await;
    // Google sends no new refresh token. The old one stays.
    place.company.answer(200, json!({ "access_token": "access 3", "expires_in": 240 }));
    place.company.answer(200, json!({ "access_token": "access 4", "expires_in": 3600 }));
    assert_eq!(token(place.accounts.access(&id).await), "access 3");
    assert_eq!(token(place.accounts.access(&id).await), "access 4", "less than five minutes were left");
    assert_eq!(token(place.accounts.access(&id).await), "access 4");
    assert_eq!(place.company.forms()[1]["refresh_token"], "refresh 2");
}

#[tokio::test]
async fn a_token_for_microsoft_graph_is_a_token_of_its_own() {
    let mut place = place(Platform::Desktop, None).await;
    let google = place.connect("ana@g.example").await;
    assert_eq!(place.accounts.graph_token(&google).await.unwrap(), None);
    assert!(place.company.forms().is_empty(), "Google is not asked");

    place.imap.allow("ana@m.example", "access 1");
    let claims = json!({ "aud": "microsoft id", "email": "ana@m.example", "tid": oauth::MICROSOFT_PEOPLE });
    place.company.agree("access 1", claims);
    let (page, asked) = place.open("outlook", None).await;
    come_back(&asked, "code=good").await;
    let id = place.end(&page).await.unwrap();
    place.accounts.set_state(&id, AccountState::Ready).await.unwrap();
    place.company.forms();

    // Nobody agreed to it. That says nothing about reading mail.
    place.company.answer(400, json!({ "error": "invalid_grant", "suberror": "consent_required" }));
    assert_eq!(place.accounts.graph_token(&id).await.unwrap(), None);
    let state = |list: Vec<Account>| list.into_iter().find(|account| account.id == id).unwrap().state;
    assert_eq!(state(place.accounts.list().await.unwrap()), AccountState::Ready);
    place.company.answer(503, json!({}));
    assert_eq!(place.accounts.graph_token(&id).await.unwrap_err().code, ErrorCode::Offline);
    place.company.forms();

    place.company.answer(200, json!({ "access_token": "graph", "refresh_token": "refresh 2", "expires_in": 3600 }));
    assert_eq!(place.accounts.graph_token(&id).await.unwrap().as_deref(), Some("graph"));
    assert_eq!(place.accounts.graph_token(&id).await.unwrap().as_deref(), Some("graph"));
    let forms = place.company.forms();
    assert_eq!((forms.len(), forms[0]["scope"].as_str()), (1, "offline_access https://graph.microsoft.com/Mail.Send"));
    assert_eq!(token(place.accounts.access(&id).await), "access 1", "the one for the mail servers is still good");
    assert_eq!(place.secret(oauth_key(&id)).await.as_deref(), Some("refresh 2"));
}

#[tokio::test]
async fn a_renewal_survives_the_one_who_asked() {
    let mut place = place(Platform::Desktop, None).await;
    let id = place.connect("ana@g.example").await;
    place.accounts.forget_token(&id).await;
    place.company.answer(200, json!({ "access_token": "access 2", "refresh_token": "refresh 2", "expires_in": 3600 }));
    let gave_up = tokio::time::timeout(Duration::from_millis(10), place.accounts.access(&id)).await;
    assert!(gave_up.is_err());
    assert_eq!(token(place.accounts.access(&id).await), "access 2");
    assert_eq!(place.secret(oauth_key(&id)).await.as_deref(), Some("refresh 2"));
    assert_eq!(place.company.forms().len(), 1);
}

#[tokio::test]
async fn only_a_refused_refresh_token_needs_the_person() {
    let mut place = place(Platform::Desktop, None).await;
    let id = place.connect("ana@g.example").await;
    place.accounts.forget_token(&id).await;
    place.accounts.set_state(&id, AccountState::Ready).await.unwrap();

    for (status, answer) in [
        (503, json!({ "error": "invalid_grant" })),
        (400, json!({ "error": "temporarily_unavailable" })),
        (403, json!("<html>The proxy says no</html>")),
        (200, json!("<html>Welcome to this hotel</html>")),
    ] {
        place.company.answer(status, answer);
        assert_eq!(place.accounts.access(&id).await.err().unwrap().code, ErrorCode::Offline, "{status}");
    }
    place.company.answer(401, json!({ "error": "invalid_client" }));
    assert_eq!(place.accounts.access(&id).await.err().unwrap().code, ErrorCode::OauthFailed);
    assert_eq!(place.state().await, AccountState::Ready);
    assert_eq!(place.secret(oauth_key(&id)).await.as_deref(), Some("refresh 1"));

    place.company.answer(400, json!({ "error": "invalid_grant", "error_description": "Token has been revoked." }));
    assert_eq!(place.accounts.access(&id).await.err().unwrap().code, ErrorCode::SignInFailed);
    assert_eq!(place.state().await, AccountState::SignInNeeded);
    // It stays that way after a start. Everything else starts again.
    place.accounts.start().await.unwrap();
    assert_eq!(place.state().await, AccountState::SignInNeeded);
    place.accounts.set_state(&id, AccountState::Offline).await.unwrap();
    place.accounts.start().await.unwrap();
    assert_eq!(place.state().await, AccountState::Syncing);
}

#[tokio::test]
async fn only_ways_that_work_here_are_offered() {
    let none = || OauthClients::default();
    let both = || {
        let client = || Some(OauthClient { id: "x".into(), secret: None });
        OauthClients { google: client(), microsoft: client(), redirect: None }
    };
    use SignInKind::{AppPassword, Bridge, Oauth};
    for (platform, oauth, gmail, outlook, proton) in [
        (Platform::Desktop, none(), vec![AppPassword], vec![], vec![Bridge]),
        (Platform::Phone, both(), vec![Oauth, AppPassword], vec![Oauth], vec![]),
        (Platform::Server, both(), vec![Oauth, AppPassword], vec![Oauth], vec![Bridge]),
    ] {
        let accounts = Accounts::new(Context::for_tests(platform, oauth));
        let providers = accounts.providers();
        for (id, ways) in [("gmail", &gmail), ("outlook", &outlook), ("proton", &proton), ("tuta", &vec![])] {
            let provider = providers.iter().find(|provider| provider.id == id).unwrap();
            assert_eq!(&provider.sign_in, ways, "{id} on {platform:?}");
            let address = format!("ana@{}", provider.domains[0]);
            let found = accounts.discover(DiscoverAccount { address }).await.unwrap();
            assert_eq!((found.provider.as_str(), &found.sign_in), (id, ways), "{platform:?}");
            assert_eq!(found.servers.is_none(), id == "tuta");
        }
    }
}

#[tokio::test]
async fn an_unknown_domain_asks_for_the_servers() {
    let place = place(Platform::Desktop, None).await;
    let discover = |address: &str| place.accounts.discover(DiscoverAccount { address: address.into() });
    let found = discover("ana@x.example").await.unwrap();
    assert_eq!((found.provider.as_str(), found.servers, found.sign_in), (OTHER, None, vec![SignInKind::Password]));
    assert_eq!(discover("ana@localhost").await.unwrap_err().code, ErrorCode::BadRequest);
}

#[tokio::test]
async fn nobody_can_agree_to_a_strange_certificate_of_a_known_provider() {
    let imap = Imap::self_signed(&[("ana@g.example", "x")]).await;
    let entry = json!([{
        "id": "gmx", "name": "Example Mail", "domains": ["g.example"], "imap": imap.endpoint(), "smtp": imap.endpoint(),
        "sign_in": ["password"],
    }]);
    let context = Context::for_tests(Platform::Desktop, OauthClients::default());
    context.db.migrate("accounts", store::MIGRATIONS).unwrap();
    let world = World { table: Table::parse(&entry.to_string()).unwrap(), ..World::real(Platform::Desktop) };
    let accounts = Accounts::with(context, world);
    let add = async |provider: &str, servers| {
        let params = AddAccount {
            provider: provider.into(),
            address: "ana@g.example".into(),
            password: "x".into(),
            servers,
            trust_certificate: Some(imap.fingerprint.clone()),
        };
        accounts.add(params).await.map_err(|error| error.code)
    };
    assert_eq!(add("gmx", None).await.unwrap_err(), ErrorCode::CertificateUntrusted);
    assert_eq!(add("other", Some(imap.servers(""))).await.unwrap_err(), ErrorCode::CertificateUntrusted);
    assert!(imap.tries().is_empty(), "the password was not sent");
}

#[tokio::test]
async fn access_holds_what_other_features_need() {
    let context = Context::for_tests(Platform::Desktop, OauthClients::default());
    context.db.migrate("accounts", store::MIGRATIONS).unwrap();
    let accounts = Accounts::new(context);
    let imap = Imap::plain(&[("ana", "x"), ("ben@163.com", "x"), ("eva", "x")]).await;
    let add = async |provider: &str, address: &str| {
        let params = AddAccount {
            provider: provider.into(),
            address: address.into(),
            password: "x".into(),
            servers: Some(imap.servers("")),
            trust_certificate: Some("ab".into()),
        };
        accounts.add(params).await.unwrap().id
    };
    let (ana, ben) = (add("icloud", "ana@icloud.com").await, add("163", "ben@163.com").await);
    let access = accounts.access(&ana).await.unwrap();
    assert_eq!((access.servers.user_name.as_str(), access.servers.smtp_user()), ("ana", "ana@icloud.com"));
    assert_eq!((access.trusted_certificate.as_deref(), access.needs_id), (Some("ab"), false));
    assert!(accounts.access(&ben).await.unwrap().needs_id);
    // Its address did not work for reading, so it is not used for sending either.
    let eva = accounts.access(&add("webde", "eva@web.de").await).await.unwrap();
    assert_eq!((eva.servers.user_name.as_str(), eva.servers.smtp_user()), ("eva", "eva"));

    let mut events = accounts.context.events();
    let changes = accounts.watch();
    accounts.set_unread(&ana, 3).await.unwrap();
    accounts.set_unread(&ana, 3).await.unwrap();
    accounts.set_state(&ana, AccountState::Ready).await.unwrap();
    accounts.set_state(&ana, AccountState::Ready).await.unwrap();
    accounts.set_state(&"gone".into(), AccountState::Ready).await.unwrap();
    assert_eq!((events.try_recv(), events.try_recv()), (Ok(Event::AccountsChanged), Ok(Event::AccountsChanged)));
    assert!(events.try_recv().is_err(), "nothing changed, so nobody has to look");
    assert!(!changes.has_changed().unwrap(), "the connections stay open");
    assert_eq!(accounts.list().await.unwrap()[0].unread, 3);

    // A backup brought the database back and not the passwords.
    accounts.context.secrets.delete(&password_key(&ana)).await.unwrap();
    assert_eq!(accounts.access(&ana).await.err().unwrap().code, ErrorCode::SignInFailed);
    assert_eq!(accounts.list().await.unwrap()[0].state, AccountState::SignInNeeded);
}
