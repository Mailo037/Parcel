//! Waits on this computer for the browser to come back from a sign-in page.

use std::time::Duration;

use parcel_model::OauthAnswer;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};
use url::Url;

/// Browsers open connections ahead of time and leave them silent.
const PATIENCE: Duration = Duration::from_secs(10);
const REQUEST_SIZE: usize = 16 * 1024;
const VISITORS: usize = 32;

/// The only text of the engine that a person reads. It is the same whatever the request was.
const PAGE: &str = "<!doctype html>
<html lang=\"en\">
<meta charset=\"utf-8\">
<meta name=\"viewport\" content=\"width=device-width\">
<title>Parcel</title>
<style>:root { color-scheme: light dark } body { font: 1.1rem system-ui, sans-serif; margin: 20vh auto; width: max-content }</style>
<p>You can close this page and go back to Parcel.</p>
</html>
";

/// Comes back with the first request that knows `state`. All others get an empty answer.
pub(super) async fn listen(listener: TcpListener, state: String) -> OauthAnswer {
    let mut visits = JoinSet::new();
    loop {
        tokio::select! {
            visitor = listener.accept() => match visitor {
                Ok((tcp, _)) if visits.len() < VISITORS => { visits.spawn(visit(tcp, state.clone())); }
                Ok(_) => {}
                Err(_) => sleep(Duration::from_millis(100)).await,
            },
            Some(visit) = visits.join_next() => if let Ok(Some(answer)) = visit {
                return answer;
            }
        }
    }
}

async fn visit(mut tcp: TcpStream, state: String) -> Option<OauthAnswer> {
    let request = timeout(PATIENCE, request(&mut tcp)).await.ok()??;
    let answer = read(&request, &state);
    let (status, page) = if answer.is_some() { ("200 OK", PAGE) } else { ("404 Not Found", "") };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\nReferrer-Policy: no-referrer\r\n\
         X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        page.len()
    );
    // The answer counts, whether the browser still wants the page or not.
    let _ = timeout(PATIENCE, async {
        tcp.write_all(head.as_bytes()).await?;
        tcp.write_all(page.as_bytes()).await?;
        tcp.shutdown().await
    })
    .await;
    answer
}

/// Everything up to the empty line.
async fn request(tcp: &mut TcpStream) -> Option<String> {
    let mut bytes = vec![];
    while !bytes.windows(4).any(|end| end == b"\r\n\r\n") {
        if bytes.len() > REQUEST_SIZE || tcp.read_buf(&mut bytes).await.ok()? == 0 {
            return None;
        }
    }
    String::from_utf8(bytes).ok()
}

fn read(request: &str, state: &str) -> Option<OauthAnswer> {
    let target = request.strip_prefix("GET ")?.split(' ').next()?;
    let url = Url::parse(&format!("http://localhost{target}")).ok().filter(|url| url.path() == "/")?;
    let value = |name: &str| url.query_pairs().find(|(key, _)| key == name).map(|(_, value)| value.into_owned());
    value("state").filter(|theirs| theirs == state).map(|state| OauthAnswer { state, code: value("code"), error: value("error") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_state_opens_the_door() {
        let answer = read("GET /?code=a%2Fb&state=s1&scope=x HTTP/1.1\r\nHost: localhost\r\n\r\n", "s1").unwrap();
        assert_eq!((answer.code.as_deref(), answer.error), (Some("a/b"), None));
        let answer = read("GET /?error=access_denied&state=s1 HTTP/1.1\r\n\r\n", "s1").unwrap();
        assert_eq!((answer.code, answer.error.as_deref()), (None, Some("access_denied")));
        for request in [
            "GET /?code=x&state=s2 HTTP/1.1",
            "GET /?code=x HTTP/1.1",
            "GET /favicon.ico?state=s1 HTTP/1.1",
            "POST /?code=x&state=s1 HTTP/1.1",
            "GET  HTTP/1.1",
            "nonsense",
        ] {
            assert!(read(&format!("{request}\r\n\r\n"), "s1").is_none(), "{request}");
        }
    }

    #[tokio::test]
    async fn a_silent_visitor_does_not_block_the_browser() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let waiting = tokio::spawn(listen(listener, "s1".into()));
        let _silent = TcpStream::connect(address).await.unwrap();

        let ask = async |target: &str| {
            let mut tcp = TcpStream::connect(address).await.unwrap();
            tcp.write_all(format!("GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes()).await.unwrap();
            let mut answer = String::new();
            tcp.read_to_string(&mut answer).await.unwrap();
            answer
        };
        assert!(ask("/?state=wrong&code=1").await.starts_with("HTTP/1.1 404"));
        let page = ask("/?state=s1&code=%3Cscript%3E").await;
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("go back to Parcel"));
        assert!(!page.contains("script"), "nothing from the request may show up");
        assert_eq!(waiting.await.unwrap().code.as_deref(), Some("<script>"));
        assert!(TcpStream::connect(address).await.is_err(), "nobody listens any more");
    }
}
