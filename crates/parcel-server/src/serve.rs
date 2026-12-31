//! Takes connections. `axum::serve` has no time limits, so a stranger could keep connections open for
//! nothing, and it would wait forever for event streams when the server stops.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::Request;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::server::graceful::GracefulShutdown;
use tokio::net::TcpListener;
use tokio::sync::{Semaphore, watch};
use tokio::time::{sleep, timeout};
use tower_service::Service;

use crate::Website;
use crate::web::{App, router};

/// The head of a request has to arrive within this time. A quiet connection is closed after it too. Caddy
/// keeps those for two minutes, and must not send a call into one that is just closing.
const HEAD_TIME: Duration = Duration::from_secs(150);
const HEAD_SIZE: usize = 64 * 1024;
const MOST_CONNECTIONS: usize = 1000;
/// Requests that still run when the server stops get this long.
const GOODBYE: Duration = Duration::from_secs(8);

/// The other end of the connection: a visitor or a proxy.
#[derive(Clone, Copy)]
pub struct Peer(pub IpAddr);

/// Answers requests until `stop` is over.
pub async fn serve(listener: TcpListener, website: Website, stop: impl Future<Output = ()>) {
    let (stopping, stopped) = watch::channel(false);
    let app = router(App { website: Arc::new(website), stopping: stopped });

    let mut http = http1::Builder::new();
    http.timer(TokioTimer::new()).header_read_timeout(HEAD_TIME).max_buf_size(HEAD_SIZE);
    let open = GracefulShutdown::new();
    let free = Arc::new(Semaphore::new(MOST_CONNECTIONS));
    let mut stop = std::pin::pin!(stop);
    loop {
        let accept = async {
            let place = free.clone().acquire_owned().await;
            (place, listener.accept().await)
        };
        let (place, (stream, peer)) = tokio::select! {
            (place, accepted) = accept => match accepted {
                Ok(connection) => (place, connection),
                Err(error) => {
                    // Too many open files, for example. That passes.
                    tracing::warn!(%error, "a connection could not be taken");
                    sleep(Duration::from_secs(1)).await;
                    continue;
                }
            },
            () = &mut stop => break,
        };
        // Events are small and should leave at once.
        let _ = stream.set_nodelay(true);
        let app = app.clone();
        let answer = service_fn(move |request: hyper::Request<hyper::body::Incoming>| {
            let mut request: Request = request.map(axum::body::Body::new);
            request.extensions_mut().insert(Peer(peer.ip()));
            app.clone().call(request)
        });
        let connection = open.watch(http.serve_connection(TokioIo::new(stream), answer));
        tokio::spawn(async move {
            // An error means that the browser is gone or was too slow. Nobody has to know.
            let _ = connection.await;
            drop(place);
        });
    }
    drop(listener);
    stopping.send_replace(true);
    if timeout(GOODBYE, open.shutdown()).await.is_err() {
        tracing::warn!("some requests did not finish in time");
    }
}
