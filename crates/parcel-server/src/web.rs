//! The HTTP side. Three routes carry everything: calls, events and files. The rest is the interface.

use std::convert::Infallible;
use std::path::Path;

use axum::extract::{Path as Params, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::sse::{Event as Message, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use parcel_core::Engine;
use parcel_core::model::{ApiError, Call, ErrorCode};
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};
use tower_http::services::ServeDir;

pub fn router(engine: Engine, ui: &Path) -> Router {
    Router::new()
        .route("/api/call", post(call))
        .route("/api/events", get(events))
        .route("/api/files/{mail}/{part}", get(file))
        .fallback_service(ServeDir::new(ui))
        .with_state(engine)
}

struct Failure(ApiError);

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

async fn call(State(engine): State<Engine>, Json(call): Json<Call>) -> Result<Response, Failure> {
    engine.call(call).await.map(|answer| Json(answer).into_response()).map_err(Failure)
}

async fn events(State(engine): State<Engine>) -> Sse<impl Stream<Item = Result<Message, Infallible>>> {
    // A listener that was too slow misses events. The interface asks again on the next one.
    let stream = BroadcastStream::new(engine.events())
        .filter_map(|event| event.ok())
        .filter_map(|event| Message::default().json_data(event).ok())
        .map(Ok);
    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn file(State(engine): State<Engine>, Params((mail, part)): Params<(i64, u32)>) -> Result<Response, Failure> {
    let file = engine.file(mail, part).await.map_err(Failure)?;
    let mut response = file.bytes.into_response();
    let headers = response.headers_mut();
    // Always a download. A mail must never bring a page or a script into this address.
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
    headers.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment"));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    Ok(response)
}
