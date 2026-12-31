//! The HTTP side: calls, events and files of the mail engine, the login in front of them, and the
//! interface as plain files.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::{Extension, Path as Params, RawQuery, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::sse::{Event as Message, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use parcel_core::model::{Account, ApiError, ApiResult, Call, ErrorCode, Event};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, MissedTickBehavior, interval_at, timeout};
use tokio_stream::wrappers::ReceiverStream;
use tower_http::services::ServeDir;

use crate::address::sent_by_stranger;
use crate::login::Session;
use crate::page::Page;
use crate::{Core, Website, cookies, routes};

/// A mail with its files travels in one call. Most providers stop at 25 MB, which is a third more as text.
const CALL_SIZE: usize = 48 * 1024 * 1024;
/// For a slow line at home. The login has shorter limits of its own.
const CALL_SENDING: Duration = Duration::from_secs(5 * 60);
/// Longer than the engine waits for a provider.
const CALL_TIME: Duration = Duration::from_secs(2 * 60);
/// How often an open event stream looks whether its session was ended by another program.
const SESSION_CHECK: Duration = Duration::from_secs(60);

/// `style-src` allows inline styles, because a mail is shown in a frame without an address of its own, and
/// such a frame also obeys this policy. For the same reason pictures may come from anywhere: they load only
/// after the person asked for them, and until then the frame's own stricter policy keeps them out.
/// `frame-src 'none'` still allows that frame, but keeps links in a mail from opening inside of it.
const POLICY: HeaderValue = HeaderValue::from_static(
    "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; \
     font-src 'self'; connect-src 'self'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; \
     frame-ancestors 'none'",
);

#[derive(Clone)]
pub struct App {
    pub website: Arc<Website>,
    /// Turns true when the server stops. Open event streams end then.
    pub stopping: watch::Receiver<bool>,
}

impl std::ops::Deref for App {
    type Target = Website;
    fn deref(&self) -> &Website {
        &self.website
    }
}

pub fn router(app: App) -> Router {
    let inside = Router::new()
        .route("/call", post(call))
        .route("/events", get(events))
        .route("/files/{mail}/{part}", get(file))
        .fallback(|| async { Failure(ApiError::not_found("no such address")) })
        .layer(from_fn_with_state(app.clone(), only_with_session));
    let api = inside.route("/login/{method}", post(routes::login)).layer(from_fn_with_state(app.clone(), only_from_own_page));
    Router::new()
        .nest("/api", api)
        .route("/oauth/callback", get(oauth_callback))
        .fallback_service(ServeDir::new(&app.ui))
        .layer(from_fn_with_state(app.clone(), only_own_address))
        // Asked by Docker under whatever name, so it stays outside of the checks and says nothing.
        .route("/health", get(|| async { "ok" }))
        .layer(from_fn_with_state(app.clone(), with_headers))
        .with_state(app)
}

pub struct Failure(pub ApiError);

impl From<ApiError> for Failure {
    fn from(error: ApiError) -> Self {
        Self(error)
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let status = match self.0.code {
            ErrorCode::BadRequest => StatusCode::BAD_REQUEST,
            ErrorCode::NotFound => StatusCode::NOT_FOUND,
            ErrorCode::LoginNeeded => StatusCode::UNAUTHORIZED,
            ErrorCode::Storage | ErrorCode::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            _ => StatusCode::UNPROCESSABLE_ENTITY,
        };
        (status, Json(self.0)).into_response()
    }
}

/// Reads the parameters of a request within limits. The error never repeats what was sent.
pub async fn read<T: DeserializeOwned>(body: Body, size: usize, time: Duration) -> ApiResult<T> {
    let bytes = timeout(time, to_bytes(body, size))
        .await
        .map_err(|_| ApiError::new(ErrorCode::Timeout))?
        .map_err(|_| ApiError::bad_request("the request broke off or is too large"))?;
    serde_json::from_slice(&bytes)
        .map_err(|error| ApiError::bad_request(format!("not readable at line {}, column {}", error.line(), error.column())))
}

async fn only_own_address(State(app): State<App>, request: Request, next: Next) -> Response {
    if app.site.origin_of(request.headers()).is_some() {
        return next.run(request).await;
    }
    let host = request.headers().get(header::HOST);
    tracing::warn!(?host, "refused a visit under another name than {}", app.site.origin());
    Page::WrongAddress.answer(request.headers())
}

async fn only_from_own_page(State(app): State<App>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let fine = match *request.method() {
        Method::GET | Method::HEAD => !sent_by_stranger(headers),
        // Another website cannot add this header without being asked first, and gets no answer to that.
        _ => headers.contains_key("x-parcel") && app.site.sent_by_own_page(headers),
    };
    if !fine {
        let refused = ApiError::bad_request("this did not come from Parcel's own page");
        return (StatusCode::FORBIDDEN, Json(refused)).into_response();
    }
    next.run(request).await
}

async fn only_with_session(State(app): State<App>, mut request: Request, next: Next) -> Result<Response, Failure> {
    let cookie = cookies::session(&app.site, request.headers()).map(str::to_owned);
    let session = app.login.session(cookie.as_deref()).await?;
    let (Some(cookie), Some(session)) = (cookie, session) else { return Err(ApiError::new(ErrorCode::LoginNeeded).into()) };
    let renewed = session.renewed;
    request.extensions_mut().insert(session);
    let mut response = next.run(request).await;
    if renewed {
        response.headers_mut().append(header::SET_COOKIE, cookies::keep_session(&app.site, &cookie));
    }
    Ok(response)
}

async fn with_headers(State(app): State<App>, request: Request, next: Next) -> Response {
    // Vite puts a hash of the content into these names, so what is in them never changes.
    let hashed = request.uri().path().starts_with("/assets/");
    let mut response = next.run(request).await;
    let found = response.status().is_success() || response.status() == StatusCode::NOT_MODIFIED;
    let cache = if hashed && found { "public, max-age=31536000, immutable" } else { "no-store" };
    let headers = response.headers_mut();
    headers.entry(header::CONTENT_SECURITY_POLICY).or_insert(POLICY);
    let mut set = |name: HeaderName, value: &'static str| headers.insert(name, HeaderValue::from_static(value));
    set(header::CACHE_CONTROL, cache);
    set(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    set(header::REFERRER_POLICY, "no-referrer");
    set(HeaderName::from_static("cross-origin-opener-policy"), "same-origin");
    set(HeaderName::from_static("cross-origin-resource-policy"), "same-origin");
    if app.site.secure() {
        set(header::STRICT_TRANSPORT_SECURITY, "max-age=31536000");
    }
    response
}

/// Calls the engine. The work goes on when the browser leaves or the time is over, as it does in the app:
/// half a change would be worse than a late one.
async fn ask(core: &Arc<dyn Core>, call: Call) -> ApiResult<Value> {
    let core = core.clone();
    let work = tokio::spawn(async move { core.call(call).await });
    match timeout(CALL_TIME, work).await {
        Ok(Ok(answer)) => answer,
        Ok(Err(_)) => Err(ApiError::internal("the call broke down")),
        Err(_) => Err(ApiError::new(ErrorCode::Timeout)),
    }
}

async fn call(State(app): State<App>, body: Body) -> Result<Json<Value>, Failure> {
    let call = read(body, CALL_SIZE, CALL_SENDING).await?;
    Ok(Json(ask(&app.core, call).await?))
}

/// The events of the engine for as long as the session lasts. `?again` is set by a browser that lost its
/// connection: it is told to ask for everything, because it may have missed something.
async fn events(State(app): State<App>, Extension(session): Extension<Session>, RawQuery(query): RawQuery) -> Response {
    let (sender, receiver) = mpsc::channel::<Result<Message, Infallible>>(32);
    let mut news = app.core.events();
    let mut ended = app.login.watch();
    let mut stopping = app.stopping.clone();
    tokio::spawn(async move {
        let mut missed = query.as_deref() == Some("again");
        let mut check = interval_at(Instant::now() + SESSION_CHECK, SESSION_CHECK);
        check.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            if std::mem::take(&mut missed) {
                for event in everything_changed(&app.core).await {
                    if sender.send(message(&event)).await.is_err() {
                        return;
                    }
                }
            }
            tokio::select! {
                event = news.recv() => match event {
                    Ok(event) => if sender.send(message(&event)).await.is_err() { return },
                    Err(RecvError::Lagged(_)) => missed = true,
                    Err(RecvError::Closed) => return,
                },
                _ = ended.changed() => if !app.login.lasts(&session).await { return },
                _ = check.tick() => if !app.login.lasts(&session).await { return },
                () = async { drop(stopping.wait_for(|stopping| *stopping).await) } => return,
                () = sender.closed() => return,
            }
        }
    });
    let mut response = Sse::new(ReceiverStream::new(receiver)).keep_alive(KeepAlive::default()).into_response();
    // nginx would collect the events otherwise.
    response.headers_mut().insert("x-accel-buffering", HeaderValue::from_static("no"));
    response
}

fn message(event: &Event) -> Result<Message, Infallible> {
    Ok(Message::default().json_data(event).unwrap_or_default())
}

async fn everything_changed(core: &Arc<dyn Core>) -> Vec<Event> {
    let list = Call { method: "accounts.list".into(), params: Value::Object(Default::default()) };
    let accounts: Vec<Account> = match core.call(list).await {
        Ok(accounts) => serde_json::from_value(accounts).unwrap_or_default(),
        Err(_) => vec![],
    };
    let mail = accounts.into_iter().map(|account| Event::MailChanged { account: account.id });
    std::iter::once(Event::AccountsChanged).chain(mail).collect()
}

async fn file(State(app): State<App>, Params((mail, part)): Params<(i64, u32)>) -> Result<Response, Failure> {
    let file = timeout(CALL_TIME, app.core.file(mail, part)).await.map_err(|_| ApiError::new(ErrorCode::Timeout))??;
    // Always a download. A mail must never bring a page or a script into this address.
    let headers = [
        (header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream")),
        (header::CONTENT_DISPOSITION, download_as(&file.name)),
    ];
    Ok((headers, file.bytes).into_response())
}

/// `Content-Disposition` after RFC 6266: the name in ASCII for old programs, and the full one in UTF-8.
/// The name comes from a stranger, so it loses its folders and every character that hides or turns text.
fn download_as(name: &str) -> HeaderValue {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let hidden = |c: char| {
        c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    let clean: String = last.chars().filter(|c| !hidden(*c)).collect();
    let clean = clean.trim_matches([' ', '.']);
    let name = if clean.is_empty() { "file" } else { clean };
    let plain: String = name.chars().map(|c| if c.is_ascii() && !matches!(c, '"' | '\\' | '%') { c } else { '_' }).collect();
    let full: String = name
        .bytes()
        .map(|byte| match byte {
            b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'-' | b'.' | b'_' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect();
    HeaderValue::from_str(&format!("attachment; filename=\"{plain}\"; filename*=UTF-8''{full}"))
        .unwrap_or(HeaderValue::from_static("attachment"))
}

/// The provider's sign-in page sends the browser here. Coming from another website it brings no session
/// cookie. The random `state` protects this address instead, the engine only takes one that it made.
async fn oauth_callback(State(app): State<App>, headers: HeaderMap, RawQuery(query): RawQuery) -> Response {
    let query = query.unwrap_or_default();
    let mut params = serde_json::Map::new();
    for (name, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if matches!(&*name, "state" | "code" | "error") {
            params.insert(name.into_owned(), value.into_owned().into());
        }
    }
    let refused = params.contains_key("error");
    if !params.contains_key("state") {
        return Page::Refused.answer(&headers);
    }
    let answer = ask(&app.core, Call { method: "accounts.oauth_answer".into(), params: params.into() }).await;
    if refused || answer.is_err() { Page::Refused.answer(&headers) } else { Page::Returned.answer(&headers) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_from_a_stranger_becomes_a_safe_download() {
        for (name, plain, full) in [
            ("Bill.pdf", "Bill.pdf", "Bill.pdf"),
            ("Übersicht 50%.pdf", "_bersicht 50_.pdf", "%C3%9Cbersicht%2050%25.pdf"),
            ("a\"; x=\".html", "a_; x=_.html", "a%22%3B%20x%3D%22.html"),
            ("../../etc/passwd", "passwd", "passwd"),
            ("C:\\Users\\x\\a.dll", "a.dll", "a.dll"),
            ("line\r\nbreak.txt", "linebreak.txt", "linebreak.txt"),
            ("bill\u{202e}fdp.exe", "billfdp.exe", "billfdp.exe"),
            ("請求書.pdf", "___.pdf", "%E8%AB%8B%E6%B1%82%E6%9B%B8.pdf"),
            ("...", "file", "file"),
            ("", "file", "file"),
        ] {
            assert_eq!(download_as(name).to_str().unwrap(), format!("attachment; filename=\"{plain}\"; filename*=UTF-8''{full}"));
        }
    }
}
