//! The calls of the login: `login.enter` of the interface is `POST /api/login/enter`.

use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};
use parcel_core::model::{ApiError, ChangeLogin, EnterLogin, ErrorCode, LoginAnswer, SetUpLogin};

use crate::cookies;
use crate::login::Sender;
use crate::serve::Peer;
use crate::web::{App, Failure, read};

/// These calls are open to everyone, so they take little and wait briefly.
const SIZE: usize = 4 * 1024;
const TIME: Duration = Duration::from_secs(10);

pub async fn login(
    State(app): State<App>,
    Extension(Peer(peer)): Extension<Peer>,
    Path(method): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, Failure> {
    let session = cookies::session(&app.site, &headers);
    let visitor = app.proxies.visitor(peer, &headers);
    let sender = app.login.known(cookies::known(&app.site, &headers)).await?.unwrap_or_else(|| Sender::stranger(visitor));
    let forget = [(header::SET_COOKIE, cookies::drop_session(&app.site))];

    let (answer, pass) = match method.as_str() {
        "status" => {
            let (status, renewed) = app.login.status(session).await?;
            let mut response = Json(status).into_response();
            if let Some(session) = session.filter(|_| renewed) {
                response.headers_mut().append(header::SET_COOKIE, cookies::keep_session(&app.site, session));
            }
            return Ok(response);
        }
        "setup" => {
            let SetUpLogin { code, password } = read(body, SIZE, TIME).await?;
            app.login.setup(&sender, &code, password).await?
        }
        "enter" => {
            let EnterLogin { password } = read(body, SIZE, TIME).await?;
            app.login.enter(&sender, password).await?
        }
        "leave" => {
            if let Some(session) = session {
                app.login.leave(session).await?;
            }
            return Ok((forget, Json(())).into_response());
        }
        "leave_everywhere" | "change" => {
            let Some(session) = app.login.session(session).await? else {
                return Err(ApiError::new(ErrorCode::LoginNeeded).into());
            };
            if method == "leave_everywhere" {
                app.login.leave_everywhere().await?;
                return Ok((forget, Json(())).into_response());
            }
            let ChangeLogin { old, new } = read(body, SIZE, TIME).await?;
            (app.login.change(&session, old, new).await?, None)
        }
        _ => return Err(ApiError::not_found("no such method").into()),
    };

    if let LoginAnswer::Wrong { wait } = answer {
        tracing::warn!(%visitor, wait, "wrong password or code");
    }
    let mut response = Json(answer).into_response();
    if let Some(pass) = pass {
        tracing::info!(%visitor, "logged in");
        for cookie in cookies::keep(&app.site, &pass) {
            response.headers_mut().append(header::SET_COOKIE, cookie);
        }
    }
    Ok(response)
}
