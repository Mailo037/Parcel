//! A signed-in IMAP connection.
//!
//! The crate below ignores a refused FETCH, LIST, STORE and SEARCH and a lost connection, so that a
//! failure looks like an empty folder. Send these commands through [`exec`] or [`ask`], which report both.
//! After an error or a timeout drop the session and connect again, its answers may still be on the way.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use async_imap::imap_proto::{MailboxDatum, Outcome, RequestId, Response, ResponseCode, Status};
use async_imap::{Authenticator, Client};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use parcel_model::{ApiError, ApiResult, Endpoint, ErrorCode, Security, ServerSettings};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::time::{Instant, timeout, timeout_at};

use super::tls::{self, Stream};
use crate::features::accounts::Proof;

pub type Session = async_imap::Session<Line>;

const LOGIN_LIMIT: Duration = Duration::from_secs(40);
/// The detail of a refused sign-in when the server leaves open which of the two it is. Yandex does that.
pub const OR_IMAP_IS_OFF: &str = "the password is wrong or IMAP is switched off";
/// How long the server may stay silent in the middle of a command.
const ANSWER_LIMIT: Duration = Duration::from_secs(60);

/// A connection that notes when it brought something last.
#[derive(Debug)]
pub struct Line {
    stream: Stream,
    heard: Instant,
}

impl Line {
    fn new(stream: Stream) -> Self {
        Self { stream, heard: Instant::now() }
    }
}

impl AsyncRead for Line {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buffer: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let read = Pin::new(&mut self.stream).poll_read(cx, buffer);
        if read.is_ready() {
            self.heard = Instant::now();
        }
        read
    }
}

impl AsyncWrite for Line {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bytes: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(cx, bytes)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

/// Connects, encrypts and signs in.
pub async fn sign_in(servers: &ServerSettings, proof: &Proof, trusted: Option<&str>) -> ApiResult<Session> {
    let client = connect(&servers.imap, trusted).await?;
    let user = &servers.user_name;
    let attempt = async {
        match proof {
            // PLAIN carries every character. Some old servers only know LOGIN.
            Proof::Password(password) => match client.authenticate("PLAIN", Once::new(format!("\0{user}\0{password}"))).await {
                Err((async_imap::error::Error::Bad(_), client)) => client.login(user, password).await,
                other => other,
            },
            Proof::Token(token) => {
                let first = BASE64.encode(format!("user={user}\x01auth=Bearer {token}\x01\x01"));
                client.authenticate(format!("XOAUTH2 {first}"), Once(None)).await
            }
        }
    };
    match timeout(LOGIN_LIMIT, attempt).await {
        Ok(Ok(session)) => Ok(session),
        Ok(Err((error, _))) => Err(refused(error)),
        Err(_) => Err(ErrorCode::Timeout.into()),
    }
}

/// Connects without signing in. The greeting has been read.
pub async fn connect(endpoint: &Endpoint, trusted: Option<&str>) -> ApiResult<Client<Line>> {
    let tcp = tls::open(endpoint).await?;
    let host = endpoint.host.as_str();
    let attempt = async {
        match endpoint.security {
            Security::Tls => {
                let mut client = Client::new(Line::new(tls::encrypt(Box::new(tcp), host, trusted).await?));
                greeting(&mut client).await?;
                Ok(client)
            }
            Security::Starttls => {
                let mut plain = Client::new(Line::new(Box::new(tcp)));
                greeting(&mut plain).await?;
                plain
                    .run_command_and_check_ok("STARTTLS", None)
                    .await
                    .map_err(|error| ApiError::with(ErrorCode::TlsFailed, error))?;
                // The buffer of the plain connection is thrown away here. Whatever somebody slipped in is gone.
                Ok(Client::new(Line::new(tls::encrypt(plain.into_inner().stream, host, trusted).await?)))
            }
            Security::None if tls::is_this_computer(host) => {
                let mut client = Client::new(Line::new(Box::new(tcp)));
                greeting(&mut client).await?;
                Ok(client)
            }
            Security::None => Err(ApiError::with(ErrorCode::TlsFailed, "refused to sign in without encryption")),
        }
    };
    timeout(LOGIN_LIMIT, attempt).await.unwrap_or_else(|_| Err(ErrorCode::Timeout.into()))
}

async fn greeting(client: &mut Client<Line>) -> ApiResult<()> {
    match client.read_response().await {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(ApiError::with(ErrorCode::ServerUnreachable, "the server closed the connection")),
        Err(error) => Err(ApiError::with(ErrorCode::ServerUnreachable, error)),
    }
}

/// Sends a command and hands every answer to `on`. Fails when the server refuses it or goes away.
pub async fn exec(session: &mut Session, command: &str, on: impl FnMut(&Response<'_>)) -> ApiResult<()> {
    ask(session, command, on).await?.map(|_| ()).map_err(|refusal| refusal.error)
}

/// How a command ended: the code the server added to its OK, or its refusal.
pub type Verdict = Result<Option<ResponseCode<'static>>, Refusal>;

/// The server understood a command and did not do it. The connection is still good.
#[derive(Debug)]
pub struct Refusal {
    /// The folder does not exist and could be created.
    pub no_folder: bool,
    /// The server is in trouble right now. The same command may work later.
    pub for_now: bool,
    pub error: ApiError,
}

/// Like [`exec`], for when a refusal is not the end or the code of the OK matters.
pub async fn ask(session: &mut Session, command: &str, on: impl FnMut(&Response<'_>)) -> ApiResult<Verdict> {
    if command.contains(['\r', '\n', '\0']) {
        return Err(ApiError::internal("a line break inside a command"));
    }
    let id = session.run_command(command).await.map_err(broken)?;
    finish(session, &id, on).await
}

/// Reads up to the end of a command.
async fn finish(session: &mut Session, id: &RequestId, mut on: impl FnMut(&Response<'_>)) -> ApiResult<Verdict> {
    loop {
        let end = read(session, |answer| match answer {
            Response::Done { tag, status, outcome } if tag == id => Some(verdict(status, outcome)),
            other => {
                on(other);
                None
            }
        });
        if let Some(verdict) = end.await? {
            return Ok(verdict);
        }
    }
}

fn verdict(status: &Status, outcome: &Outcome<'_>) -> Verdict {
    let code = outcome.code.as_ref();
    match status {
        // Only these two codes are ever needed, and they own everything they hold.
        Status::Ok => Ok(match code {
            Some(ResponseCode::AppendUid(validity, uids)) => Some(ResponseCode::AppendUid(*validity, uids.clone())),
            Some(ResponseCode::CopyUid(validity, from, to)) => Some(ResponseCode::CopyUid(*validity, from.clone(), to.clone())),
            _ => None,
        }),
        _ => {
            let text = outcome.information.as_deref().unwrap_or_default();
            Err(Refusal {
                no_folder: matches!(code, Some(ResponseCode::TryCreate)),
                for_now: only_for_now(text),
                error: refusal(code, text),
            })
        }
    }
}

async fn read<T>(session: &mut Session, on: impl FnOnce(&Response<'_>) -> T) -> ApiResult<T> {
    let mut silent_since = Instant::now();
    let answer = loop {
        // Nothing is lost when the time runs out while reading, the session keeps what it has so far.
        if let Ok(answer) = timeout_at(silent_since + ANSWER_LIMIT, session.read_response()).await {
            break answer;
        }
        // On a slow line a long answer takes longer than the limit.
        let heard = session.get_ref().heard;
        if heard <= silent_since {
            return Err(ErrorCode::Timeout.into());
        }
        silent_since = heard;
    };
    match answer {
        Ok(Some(answer)) => Ok(on(answer.parsed())),
        Ok(None) => Err(ApiError::with(ErrorCode::Offline, "the server closed the connection")),
        Err(error) => Err(lost(error)),
    }
}

/// Waits until the server wants the rest of a command.
async fn go_ahead(session: &mut Session, id: &RequestId, mut on: impl FnMut(&Response<'_>)) -> ApiResult<Result<(), Refusal>> {
    loop {
        let go = read(session, |answer| match answer {
            Response::Continue(_) => Some(Ok(())),
            Response::Done { tag, status, outcome } if tag == id => Some(verdict(status, outcome).map(|_| ())),
            other => {
                on(other);
                None
            }
        });
        if let Some(go) = go.await? {
            return Ok(go);
        }
    }
}

/// Uploads a message. `date` is when it was written, in the form that [`exec`] gets as INTERNALDATE.
pub async fn append(session: &mut Session, folder: &str, flags: &str, date: &str, raw: &[u8]) -> ApiResult<Verdict> {
    let command = format!("APPEND {} ({flags}) \"{date}\" {{{}}}", quoted(folder), raw.len());
    if command.contains(['\r', '\n', '\0']) {
        return Err(ApiError::internal("a line break inside a command"));
    }
    let id = session.run_command(command).await.map_err(broken)?;
    if let Err(refusal) = go_ahead(session, &id, |_| {}).await? {
        return Ok(Err(refusal));
    }
    let stream = session.get_mut();
    for piece in raw.chunks(64 * 1024).chain([&b"\r\n"[..]]) {
        timeout(ANSWER_LIMIT, stream.write_all(piece)).await.map_err(|_| ApiError::new(ErrorCode::Timeout))?.map_err(lost)?;
    }
    timeout(ANSWER_LIMIT, stream.flush()).await.map_err(|_| ApiError::new(ErrorCode::Timeout))?.map_err(lost)?;
    finish(session, &id, |_| {}).await
}

/// Waits in the open folder and calls `on_change` whenever something happens there. Returns after `limit`.
pub async fn idle(session: &mut Session, limit: Duration, mut on_change: impl FnMut()) -> ApiResult<()> {
    let changes = |answer: &Response<'_>| {
        matches!(
            answer,
            Response::MailboxData(MailboxDatum::Exists(_))
                | Response::Expunge(_)
                | Response::Vanished { .. }
                | Response::Fetch(..)
        )
    };
    let mut watch = |answer: &Response<'_>| {
        if changes(answer) {
            on_change();
        }
    };
    let id = session.run_command("IDLE").await.map_err(broken)?;
    go_ahead(session, &id, &mut watch).await?.map_err(|refusal| refusal.error)?;
    let end = Instant::now() + limit;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        // Nothing is lost when the time runs out while reading, the session keeps what it has so far.
        let Ok(next) = timeout(left, session.read_response()).await else { break };
        let Some(answer) = next.map_err(lost)? else {
            return Err(ApiError::with(ErrorCode::Offline, "the server closed the connection"));
        };
        match answer.parsed() {
            Response::Done { tag, .. } if *tag == id => return Ok(()),
            other => watch(other),
        }
    }
    session.run_command_untagged("DONE").await.map_err(broken)?;
    finish(session, &id, &mut watch).await?.map(|_| ()).map_err(|refusal| refusal.error)
}

/// Puts text into quotes for a command, for example a folder name.
pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Answers the first question of the server with the sign-in and every other one with nothing.
/// Gmail explains a refused token in a second question and waits for that empty line.
struct Once(Option<String>);

impl Once {
    fn new(text: String) -> Self {
        Self(Some(text))
    }
}

impl Authenticator for Once {
    type Response = String;
    fn process(&mut self, _challenge: &[u8]) -> String {
        self.0.take().unwrap_or_default()
    }
}

fn broken(error: async_imap::error::Error) -> ApiError {
    match error {
        async_imap::error::Error::Io(error) => lost(error),
        other => ApiError::with(ErrorCode::Offline, other),
    }
}

/// The parser puts the whole answer into its error, and that can be mail. Only the kind goes into the log.
fn lost(error: io::Error) -> ApiError {
    match error.kind() {
        io::ErrorKind::Other => ApiError::internal("an answer of the server was not understood"),
        kind => ApiError::with(ErrorCode::Offline, kind),
    }
}

/// Finds out why a sign-in did not work.
fn refused(error: async_imap::error::Error) -> ApiError {
    use async_imap::error::Error;
    match &error {
        Error::No(answer) => sign_in_refusal(&answer.to_string()),
        Error::Bad(answer) => sign_in_refusal(&answer.to_string()),
        Error::Io(_) | Error::ConnectionLost => ApiError::with(ErrorCode::ServerUnreachable, error),
        _ => ApiError::with(ErrorCode::SignInFailed, "the server refused the sign-in"),
    }
}

/// Providers only say it in words.
fn sign_in_refusal(text: &str) -> ApiError {
    let words = text.to_lowercase();
    let has = |parts: &[&str]| parts.iter().any(|part| words.contains(part));
    let wrong = has(&["[authenticationfailed]"]);
    let code = if has(&["application-specific password", "app password", "app-specific", "185833"]) {
        ErrorCode::AppPasswordNeeded
    } else if has(&["not enabled for imap", "imap access is disabled", "imap is disabled", "imap disabled", "enable imap"]) {
        if wrong {
            return ApiError::with(ErrorCode::SignInFailed, OR_IMAP_IS_OFF);
        }
        ErrorCode::ImapDisabled
    } else if only_for_now(text) && !wrong {
        ErrorCode::Timeout
    } else {
        ErrorCode::SignInFailed
    };
    // The answer may repeat the address, so only its meaning goes into the log.
    ApiError::new(code)
}

/// Whether the server only cannot do it right now. The codes are from RFC 5530, but many servers only use words.
/// "Please try again" is not among them, because that is also what a wrong password gets.
fn only_for_now(text: &str) -> bool {
    let words = text.to_lowercase();
    [
        "[unavailable]",
        "[inuse]",
        "[limit]",
        "[serverbug]",
        "temporar",
        "too many",
        "try again later",
        "throttled",
        "server error",
        "system error",
        "internal error",
        "server unavailable",
        "not connected",
        // Gmail, for some hours after a lot was loaded. Its code is OVERQUOTA, but a full mailbox has that too.
        "bandwidth limit",
    ]
    .iter()
    .any(|part| words.contains(part))
}

fn refusal(code: Option<&ResponseCode<'_>>, text: &str) -> ApiError {
    ApiError::internal(format!("the server refused a command: {code:?} {text}"))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;
    use tokio_rustls::TlsAcceptor;

    use super::*;

    /// A server with a self-signed certificate. It answers each line that starts with a known word.
    async fn server(answers: &'static [(&'static str, &'static str)]) -> Endpoint {
        let own = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
        let key = rustls::pki_types::PrivatePkcs8KeyDer::from(own.signing_key.serialize_der()).into();
        #[allow(deprecated)]
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![own.cert.der().clone()], key)
            .unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(config));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let (tcp, _) = listener.accept().await.unwrap();
                let Ok(tls) = acceptor.accept(tcp).await else { continue };
                let (read, mut write) = tokio::io::split(tls);
                let mut read = BufReader::new(read);
                write.write_all(b"* OK hello\r\n").await.unwrap();
                let mut line = String::new();
                while read.read_line(&mut line).await.unwrap_or(0) > 0 {
                    let tag = line.split(' ').next().unwrap_or_default().to_owned();
                    let answer =
                        answers.iter().find(|(word, _)| line.contains(word)).map_or("{tag} BAD what\r\n", |(_, answer)| answer);
                    if answer.is_empty() {
                        break;
                    }
                    write.write_all(answer.replace("{tag}", &tag).as_bytes()).await.unwrap();
                    if answer == "+ \r\n" {
                        line.clear();
                        read.read_line(&mut line).await.unwrap();
                        write.write_all(format!("{tag} OK welcome\r\n").as_bytes()).await.unwrap();
                    }
                    line.clear();
                }
                let _ = write.shutdown().await;
                let _ = read.read_u8().await;
            }
        });
        Endpoint { host: "127.0.0.1".into(), port, security: Security::Tls }
    }

    fn servers(imap: Endpoint) -> ServerSettings {
        ServerSettings { smtp: imap.clone(), imap, user_name: "ana@x.example".into(), smtp_user_name: None }
    }

    #[tokio::test]
    async fn a_self_signed_certificate_needs_an_agreement() {
        let servers =
            servers(server(&[("AUTHENTICATE", "+ \r\n"), ("LIST", "* LIST () \"/\" INBOX\r\n{tag} OK done\r\n")]).await);
        let proof = Proof::Password("pass word ü".into());

        let error = sign_in(&servers, &proof, None).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::CertificateUntrusted);
        let print = error.detail.unwrap();
        assert_eq!(sign_in(&servers, &proof, Some(&"0".repeat(64))).await.unwrap_err().code, ErrorCode::CertificateUntrusted);

        let mut session = sign_in(&servers, &proof, Some(&print)).await.unwrap();
        let mut folders = 0;
        exec(&mut session, "LIST \"\" \"*\"", |_| folders += 1).await.unwrap();
        assert_eq!(folders, 1);
    }

    #[tokio::test]
    async fn refused_commands_and_lost_connections_are_errors() {
        let servers = servers(server(&[("AUTHENTICATE", "+ \r\n"), ("FETCH", "{tag} NO not today\r\n"), ("NOOP", "")]).await);
        let proof = Proof::Token("t".into());
        let print = sign_in(&servers, &proof, None).await.unwrap_err().detail.unwrap();
        let mut session = sign_in(&servers, &proof, Some(&print)).await.unwrap();
        assert_eq!(exec(&mut session, "UID FETCH 1 (UID)", |_| {}).await.unwrap_err().code, ErrorCode::Internal);
        assert_eq!(exec(&mut session, "NOOP", |_| {}).await.unwrap_err().code, ErrorCode::Offline);
        assert_eq!(exec(&mut session, "NOOP\r\nA1 DELETE x", |_| {}).await.unwrap_err().code, ErrorCode::Internal);
    }

    #[tokio::test]
    async fn no_secret_leaves_without_encryption() {
        let endpoint = Endpoint { host: "192.0.2.1".into(), port: 1, security: Security::None };
        assert!(!tls::is_this_computer(&endpoint.host));
        assert!(tls::is_this_computer("127.0.0.1") && tls::is_this_computer("::1") && tls::is_this_computer("LocalHost"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_line_is_not_a_silent_one() {
        let (near, far) = tokio::io::duplex(1024);
        let server = tokio::spawn(async move {
            let mut line = BufReader::new(far);
            for pieces in [&["OK welcome\r\n"][..], &["OK [", "PARSE", "] not ", "that ", "fast\r\n"]] {
                let mut command = String::new();
                line.read_line(&mut command).await.unwrap();
                line.write_all(format!("{} ", command.split(' ').next().unwrap()).as_bytes()).await.unwrap();
                for piece in pieces {
                    tokio::time::sleep(ANSWER_LIMIT - Duration::from_secs(1)).await;
                    line.write_all(piece.as_bytes()).await.unwrap();
                }
            }
            // Still connected, but there is no answer to anything anymore.
            line.read_line(&mut String::new()).await.unwrap();
            std::future::pending::<()>().await;
        });
        let client = Client::new(Line::new(Box::new(near)));
        let mut session = client.login("ana", "x").await.map_err(|(error, _)| error).unwrap();
        exec(&mut session, "NOOP", |_| {}).await.unwrap();
        let start = Instant::now();
        assert_eq!(exec(&mut session, "NOOP", |_| {}).await.unwrap_err().code, ErrorCode::Timeout);
        assert_eq!(start.elapsed().as_secs(), ANSWER_LIMIT.as_secs());
        server.abort();
    }

    #[test]
    fn providers_say_it_in_words() {
        for (text, code) in [
            (
                "[ALERT] Application-specific password required: https://support.google.com/accounts/answer/185833",
                ErrorCode::AppPasswordNeeded,
            ),
            ("[ALERT] Your account is not enabled for IMAP use.", ErrorCode::ImapDisabled),
            ("[AUTHENTICATIONFAILED] Invalid credentials (Failure)", ErrorCode::SignInFailed),
            ("[AUTHENTICATIONFAILED] AUTHENTICATE invalid credentials or IMAP is disabled, sc=x1", ErrorCode::SignInFailed),
            ("[UNAVAILABLE] Temporary authentication failure", ErrorCode::Timeout),
            ("[SERVERBUG] AUTHENTICATE Server error - Please try again later", ErrorCode::Timeout),
            ("[AUTHENTICATIONFAILED] Wrong password, try again later", ErrorCode::SignInFailed),
            ("Wrong password, please try again", ErrorCode::SignInFailed),
            ("AUTHENTICATE failed.", ErrorCode::SignInFailed),
            ("Server Unavailable. 15", ErrorCode::Timeout),
            ("Internal error occurred. Refer to server log for more information.", ErrorCode::Timeout),
            ("[OVERQUOTA] Account exceeded command or bandwidth limits. (Failure)", ErrorCode::Timeout),
            ("[ALERT] Account exceeded command or bandwidth limits. (Failure)", ErrorCode::Timeout),
        ] {
            assert_eq!(sign_in_refusal(text).code, code, "{text}");
        }
    }

    #[test]
    fn names_are_quoted() {
        assert_eq!(quoted(r#"a"b\c"#), r#""a\"b\\c""#);
    }
}
