//! Talks to a real server on a free port, as a browser would.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use parcel_core::FileContent;
use parcel_core::model::{ApiError, ApiResult, Call, Event};
use parcel_server::login::Login;
use parcel_server::{Core, Proxies, Site, Website, serve};
use reqwest::{Client, RequestBuilder, Response};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, oneshot};
use tokio::time::timeout;

const PASSWORD: &str = "correct horse battery";
const ODD_NAME: &str = "Übersicht \"50%\" 請求書.html";

/// Stands in for the mail engine.
struct Engine {
    calls: Mutex<Vec<Call>>,
    events: broadcast::Sender<Event>,
}

#[async_trait]
impl Core for Engine {
    async fn call(&self, call: Call) -> ApiResult<Value> {
        self.calls.lock().unwrap().push(call.clone());
        match call.method.as_str() {
            "accounts.list" => Ok(json!([{
                "id": "a", "name": "A", "address": "a@x.example", "sender_name": "", "provider": "other",
                "stamp": "home", "color": "blue", "state": { "kind": "ready" }, "unread": 0
            }])),
            "accounts.oauth_answer" if call.params["state"] == "ours" => Ok(Value::Null),
            method => Err(ApiError::not_found(method)),
        }
    }
    async fn file(&self, mail: i64, part: u32) -> ApiResult<FileContent> {
        if (mail, part) != (7, 2) {
            return Err(ApiError::not_found("no such file"));
        }
        Ok(FileContent { name: ODD_NAME.into(), mime: "text/html".into(), bytes: b"<script>1</script>".to_vec() })
    }
    fn events(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }
}

struct Server {
    client: Client,
    address: String,
    code: String,
    engine: Arc<Engine>,
    stop: Option<oneshot::Sender<()>>,
    done: tokio::task::JoinHandle<()>,
    _dir: tempfile::TempDir,
}

/// The cookies of one browser.
#[derive(Default, Clone)]
struct Browser(String);

impl Server {
    /// Parcel at `https://mail.example`, behind a proxy on this computer.
    async fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let ui = dir.path().join("ui");
        std::fs::create_dir_all(ui.join("assets")).unwrap();
        std::fs::write(ui.join("index.html"), "<!doctype html><title>Parcel</title>").unwrap();
        std::fs::write(ui.join("assets/index-abc123.js"), "1").unwrap();
        let login = Arc::new(Login::open(dir.path()).unwrap());
        let code = login.new_code().await.unwrap().unwrap();
        let engine = Arc::new(Engine { calls: Mutex::default(), events: broadcast::channel(16).0 });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (stop, stopped) = oneshot::channel::<()>();
        let website = Website {
            core: engine.clone(),
            login,
            site: Site::public("https://mail.example").unwrap(),
            proxies: Proxies::parse("127.0.0.1").unwrap(),
            ui: PathBuf::from(&ui),
        };
        let done = tokio::spawn(serve(listener, website, async {
            let _ = stopped.await;
        }));
        let client = parcel_core::net::tls::http().unwrap();
        Self { client, address, code, engine, stop: Some(stop), done, _dir: dir }
    }

    fn get(&self, path: &str) -> RequestBuilder {
        self.client.get(format!("{}{path}", self.address)).header("host", "mail.example")
    }

    /// As the interface sends it.
    fn post(&self, path: &str, body: Value) -> RequestBuilder {
        self.post_bare(path).header("x-parcel", "1").header("origin", "https://mail.example").json(&body)
    }

    fn post_bare(&self, path: &str) -> RequestBuilder {
        self.client.post(format!("{}{path}", self.address)).header("host", "mail.example")
    }

    async fn setup(&self) -> Browser {
        let answer = self.post("/api/login/setup", json!({ "code": self.code, "password": PASSWORD })).send().await.unwrap();
        let browser = Browser::of(&answer);
        assert_eq!(answer.json::<Value>().await.unwrap(), json!({ "kind": "done" }));
        browser
    }

    async fn status(&self, browser: &Browser) -> Value {
        let answer = self.post("/api/login/status", json!({})).header("cookie", &browser.0).send().await.unwrap();
        answer.json().await.unwrap()
    }

    async fn enter(&self, browser: &Browser, address: &str, password: &str) -> (Browser, Value) {
        let request = self.post("/api/login/enter", json!({ "password": password }));
        let answer = request.header("cookie", &browser.0).header("x-forwarded-for", address).send().await.unwrap();
        (Browser::of(&answer), answer.json().await.unwrap())
    }

    async fn events(&self, browser: &Browser, path: &str) -> Response {
        let answer = self.get(path).header("cookie", &browser.0).send().await.unwrap();
        assert_eq!(answer.status(), 200);
        assert_eq!(answer.headers()["content-type"], "text/event-stream");
        answer
    }
}

impl Browser {
    fn of(answer: &Response) -> Self {
        let cookies = answer.headers().get_all("set-cookie").iter();
        Self(cookies.map(|line| line.to_str().unwrap().split(';').next().unwrap()).collect::<Vec<_>>().join("; "))
    }
}

/// The next event, or nothing when the stream has ended.
async fn next(stream: &mut Response) -> Option<Value> {
    timeout(Duration::from_secs(5), async {
        loop {
            let chunk = String::from_utf8(stream.chunk().await.unwrap()?.to_vec()).unwrap();
            if let Some(data) = chunk.strip_prefix("data: ") {
                return Some(serde_json::from_str(data.split("\n\n").next().unwrap()).unwrap());
            }
        }
    })
    .await
    .expect("neither an event nor an end")
}

#[tokio::test]
async fn the_first_visit_sets_a_password_and_opens_parcel() {
    let server = Server::start().await;
    let nobody = Browser::default();
    assert_eq!(server.status(&nobody).await, "setup");
    let too_short = server.post("/api/login/setup", json!({ "code": server.code, "password": "123456789" }));
    assert_eq!(too_short.send().await.unwrap().status(), 400);
    let wrong = server.post("/api/login/setup", json!({ "code": "AAAA", "password": PASSWORD })).send().await.unwrap();
    assert!(wrong.headers().get("set-cookie").is_none());
    assert_eq!(wrong.json::<Value>().await.unwrap(), json!({ "kind": "wrong", "wait": 0 }));

    let answer = server.post("/api/login/setup", json!({ "code": server.code, "password": PASSWORD })).send().await.unwrap();
    let cookies: Vec<&str> = answer.headers().get_all("set-cookie").iter().map(|line| line.to_str().unwrap()).collect();
    assert_eq!(cookies.len(), 2);
    let (session, rest) = cookies[0].split_once("; ").unwrap();
    assert_eq!(session.strip_prefix("__Host-parcel-session=").unwrap().len(), 64);
    assert_eq!(rest, "Path=/; Max-Age=2592000; HttpOnly; SameSite=Strict; Secure");

    let me = Browser::of(&answer);
    assert_eq!(server.status(&me).await, "open");
    assert_eq!(server.status(&nobody).await, "closed");
    let call = server.post("/api/call", json!({ "method": "accounts.list" })).header("cookie", &me.0).send().await.unwrap();
    assert_eq!(call.status(), 200);
    assert_eq!(call.headers()["cache-control"], "no-store");
    assert_eq!(call.json::<Value>().await.unwrap()[0]["id"], "a");
}

#[tokio::test]
async fn nothing_answers_without_a_session() {
    let server = Server::start().await;
    let me = server.setup().await;
    let made_up = "__Host-parcel-session=0000000000000000000000000000000000000000000000000000000000000000";
    let known_only = me.0.split("; ").nth(1).unwrap();
    for cookie in ["", made_up, known_only] {
        for request in [
            server.post("/api/call", json!({ "method": "accounts.list" })),
            server.get("/api/events"),
            server.get("/api/files/7/2"),
            server.get("/api/nonsense"),
            server.post("/api/login/change", json!({ "old": PASSWORD, "new": "another password" })),
            server.post("/api/login/leave_everywhere", json!({})),
        ] {
            let answer = request.header("cookie", cookie).send().await.unwrap();
            assert_eq!(answer.status(), 401, "{} with {cookie:?}", answer.url());
            assert_eq!(answer.json::<Value>().await.unwrap(), json!({ "code": "login_needed" }));
        }
    }
    assert!(server.engine.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn guessing_gets_slower_but_the_owner_gets_in() {
    let server = Server::start().await;
    let owner = server.setup().await;
    let nobody = Browser::default();
    for wait in [0, 0, 5] {
        let (_, answer) = server.enter(&nobody, "198.51.100.7", "a wrong guess").await;
        assert_eq!(answer, json!({ "kind": "wrong", "wait": wait }));
    }
    let (browser, answer) = server.enter(&nobody, "198.51.100.7", PASSWORD).await;
    assert_eq!((answer["kind"].as_str(), browser.0.as_str()), (Some("too_early"), ""), "even the right password has to wait");
    // What a visitor claims about himself does not help.
    assert_eq!(server.enter(&nobody, "203.0.113.1, 198.51.100.7", PASSWORD).await.1["kind"], "too_early");

    assert_eq!(server.enter(&owner, "198.51.100.7", PASSWORD).await.1["kind"], "done", "a known browser");
    let (elsewhere, answer) = server.enter(&nobody, "198.51.100.8", PASSWORD).await;
    assert_eq!(answer["kind"], "done", "another address");
    assert_eq!(server.status(&elsewhere).await, "open");
}

#[tokio::test]
async fn other_websites_are_refused() {
    let server = Server::start().await;
    let me = server.setup().await;
    let call = || server.post_bare("/api/call").header("cookie", &me.0).body(r#"{"method":"accounts.list"}"#);
    for (what, request) in [
        ("no header", call().header("origin", "https://mail.example")),
        ("no origin", call().header("x-parcel", "1")),
        ("another origin", call().header("x-parcel", "1").header("origin", "https://evil.example")),
        ("a neighbour", call().header("x-parcel", "1").header("sec-fetch-site", "same-site")),
        ("login", server.post_bare("/api/login/enter").body(json!({ "password": PASSWORD }).to_string())),
        ("events", server.get("/api/events").header("cookie", &me.0).header("sec-fetch-site", "cross-site")),
        ("a file", server.get("/api/files/7/2").header("cookie", &me.0).header("sec-fetch-site", "same-site")),
    ] {
        assert_eq!(request.send().await.unwrap().status(), 403, "{what}");
    }
    assert!(server.engine.calls.lock().unwrap().is_empty());
    let own = call().header("x-parcel", "1").header("origin", "https://mail.example").header("sec-fetch-site", "same-origin");
    assert_eq!(own.send().await.unwrap().status(), 200);
}

#[tokio::test]
async fn another_name_for_the_server_is_refused() {
    let server = Server::start().await;
    for path in ["/", "/assets/index-abc123.js", "/api/events", "/oauth/callback?state=ours"] {
        for host in ["evil.example", "127.0.0.1:4600"] {
            let answer = server.client.get(format!("{}{path}", server.address)).header("host", host).send().await.unwrap();
            assert_eq!(answer.status(), 421, "{host}{path}");
        }
    }
    assert!(server.engine.calls.lock().unwrap().is_empty());
    let health = server.client.get(format!("{}/health", server.address)).send().await.unwrap();
    assert_eq!((health.status().as_u16(), health.text().await.unwrap().as_str()), (200, "ok"));
}

#[tokio::test]
async fn logging_out_everywhere_ends_the_events() {
    let server = Server::start().await;
    let here = server.setup().await;
    let (there, _) = server.enter(&Browser::default(), "198.51.100.8", PASSWORD).await;
    let mut stream = server.events(&there, "/api/events").await;
    let mut second = server.events(&here, "/api/events?again").await;
    assert_eq!(next(&mut second).await.unwrap(), json!({ "kind": "accounts_changed" }));
    assert_eq!(next(&mut second).await.unwrap(), json!({ "kind": "mail_changed", "account": "a" }));

    let arrived = Event::MailArrived { account: "a".into(), ids: vec![7] };
    server.engine.events.send(arrived).unwrap();
    assert_eq!(next(&mut stream).await.unwrap()["ids"], json!([7]), "a fresh stream only has news");
    assert_eq!(next(&mut second).await.unwrap()["ids"], json!([7]));

    let bye = server.post("/api/login/leave_everywhere", json!({})).header("cookie", &here.0).send().await.unwrap();
    assert_eq!(bye.headers()["set-cookie"].to_str().unwrap().split("; ").nth(2), Some("Max-Age=0"));
    assert_eq!(next(&mut stream).await, None);
    assert_eq!(next(&mut second).await, None);
    assert_eq!(server.status(&here).await, "closed");
    assert_eq!(server.status(&there).await, "closed");
}

#[tokio::test]
async fn logging_out_and_a_new_password() {
    let server = Server::start().await;
    let here = server.setup().await;
    let (there, _) = server.enter(&Browser::default(), "198.51.100.8", PASSWORD).await;
    let mut stream = server.events(&there, "/api/events").await;
    let change =
        |old: &str| server.post("/api/login/change", json!({ "old": old, "new": "another password" })).header("cookie", &here.0);
    assert_eq!(change("a wrong guess").send().await.unwrap().json::<Value>().await.unwrap()["kind"], "wrong");
    assert_eq!(server.status(&there).await, "open");
    assert_eq!(change(PASSWORD).send().await.unwrap().json::<Value>().await.unwrap()["kind"], "done");
    assert_eq!(next(&mut stream).await, None);
    assert_eq!(server.status(&there).await, "closed");
    assert_eq!(server.status(&here).await, "open", "this browser stays");

    server.post("/api/login/leave", json!({})).header("cookie", &here.0).send().await.unwrap();
    assert_eq!(server.status(&here).await, "closed");
    assert_eq!(server.enter(&here, "198.51.100.9", "another password").await.1["kind"], "done");
}

#[tokio::test]
async fn a_file_is_always_a_download() {
    let server = Server::start().await;
    let me = server.setup().await;
    let file = server.get("/api/files/7/2").header("cookie", &me.0).send().await.unwrap();
    let headers = file.headers();
    assert_eq!(headers["content-type"], "application/octet-stream");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert_eq!(headers["cache-control"], "no-store");
    assert_eq!(
        headers["content-disposition"],
        "attachment; filename=\"_bersicht _50__ ___.html\"; \
         filename*=UTF-8''%C3%9Cbersicht%20%2250%25%22%20%E8%AB%8B%E6%B1%82%E6%9B%B8.html"
    );
    assert_eq!(file.bytes().await.unwrap(), "<script>1</script>");
    let missing = server.get("/api/files/7/3").header("cookie", &me.0).send().await.unwrap();
    assert_eq!((missing.status().as_u16(), missing.json::<Value>().await.unwrap()["code"].clone()), (404, json!("not_found")));
}

#[tokio::test]
async fn the_answer_of_a_provider_reaches_the_engine_without_a_session() {
    let server = Server::start().await;
    let come_back = |query: &str| server.get(&format!("/oauth/callback?{query}")).header("sec-fetch-site", "cross-site").send();
    let page = come_back("state=ours&code=4%2F0Ab%2Bc&scope=mail").await.unwrap();
    assert_eq!(page.status(), 200);
    assert!(page.headers()["content-security-policy"].to_str().unwrap().starts_with("default-src 'none'"));
    assert_eq!(page.headers()["referrer-policy"], "no-referrer");
    let text = page.text().await.unwrap();
    assert!(text.contains("You can go back to Parcel") && !text.contains("<script") && !text.contains("0Ab"));

    assert_eq!(come_back("state=made-up&code=x").await.unwrap().status(), 400);
    assert_eq!(come_back("state=ours&error=access_denied").await.unwrap().status(), 400);
    assert_eq!(come_back("code=x").await.unwrap().status(), 400);
    let calls = server.engine.calls.lock().unwrap();
    assert!(calls.iter().all(|call| call.method == "accounts.oauth_answer"));
    let params: Vec<&Value> = calls.iter().map(|call| &call.params).collect();
    assert_eq!(
        params,
        [
            &json!({ "state": "ours", "code": "4/0Ab+c" }),
            &json!({ "state": "made-up", "code": "x" }),
            &json!({ "state": "ours", "error": "access_denied" }),
        ]
    );
}

#[tokio::test]
async fn the_interface_has_strict_headers_and_the_right_cache() {
    let server = Server::start().await;
    let page = server.get("/").send().await.unwrap();
    assert_eq!(page.status(), 200);
    let headers = page.headers();
    let policy = headers["content-security-policy"].to_str().unwrap();
    for part in ["script-src 'self';", "frame-src 'none';", "base-uri 'none';", "form-action 'none';", "frame-ancestors 'none'"] {
        assert!(policy.contains(part), "{part} is missing in {policy}");
    }
    assert_eq!(headers["strict-transport-security"], "max-age=31536000");
    assert_eq!(headers["cache-control"], "no-store");
    let script = server.get("/assets/index-abc123.js").send().await.unwrap();
    assert_eq!(script.headers()["cache-control"], "public, max-age=31536000, immutable");
    let missing = server.get("/assets/index-old.js").send().await.unwrap();
    assert_eq!((missing.status().as_u16(), missing.headers()["cache-control"].to_str().unwrap()), (404, "no-store"));
    assert_eq!(server.get("/../login.db").send().await.unwrap().status(), 404);
    assert_eq!(server.get("/%2e%2e/login.db").send().await.unwrap().status(), 404);
}

#[tokio::test]
async fn a_large_or_broken_request_is_refused_and_not_repeated() {
    let server = Server::start().await;
    let large = server.post("/api/login/enter", json!({ "password": "x".repeat(5000) })).send().await.unwrap();
    assert_eq!(large.status(), 400);
    let secret = r#"{"password": 12345678901234}"#;
    let broken =
        server.post_bare("/api/login/enter").header("x-parcel", "1").header("origin", "https://mail.example").body(secret);
    let broken = broken.send().await.unwrap().text().await.unwrap();
    assert!(broken.contains("bad_request") && !broken.contains("1234"), "{broken}");
}

#[tokio::test]
async fn stopping_does_not_wait_for_open_event_streams() {
    let mut server = Server::start().await;
    let me = server.setup().await;
    let mut stream = server.events(&me, "/api/events").await;
    server.stop.take().unwrap().send(()).unwrap();
    assert_eq!(next(&mut stream).await, None);
    timeout(Duration::from_secs(5), server.done).await.expect("the server hangs").unwrap();
}
