//! A signed-in IMAP connection.
//!
//! The crate below ignores a refused FETCH, LIST, STORE and SEARCH and a lost connection, so that a
//! failure looks like an empty folder. Send these commands through [`exec`], which reports both.
//! After an error or a timeout drop the session and connect again, its answers may still be on the way.

use std::time::Duration;

use async_imap::imap_proto::{Response, ResponseCode, Status};
use async_imap::{Authenticator, Client};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use parcel_model::{ApiError, ApiResult, Endpoint, ErrorCode, Security, ServerSettings};
use tokio::time::timeout;

use super::tls::{self, Stream};
use crate::features::accounts::Proof;

pub type Session = async_imap::Session<Stream>;

const LOGIN_LIMIT: Duration = Duration::from_secs(40);
/// How long the server may stay silent in the middle of a command.
const ANSWER_LIMIT: Duration = Duration::from_secs(60);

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
pub async fn connect(endpoint: &Endpoint, trusted: Option<&str>) -> ApiResult<Client<Stream>> {
    let tcp = tls::open(endpoint).await?;
    let host = endpoint.host.as_str();
    let attempt = async {
        match endpoint.security {
            Security::Tls => {
                let mut client = Client::new(tls::encrypt(Box::new(tcp), host, trusted).await?);
                greeting(&mut client).await?;
                Ok(client)
            }
            Security::Starttls => {
                let mut plain = Client::new(Box::new(tcp) as Stream);
                greeting(&mut plain).await?;
                plain
                    .run_command_and_check_ok("STARTTLS", None)
                    .await
                    .map_err(|error| ApiError::with(ErrorCode::TlsFailed, error))?;
                // The buffer of the plain connection is thrown away here. Whatever somebody slipped in is gone.
                Ok(Client::new(tls::encrypt(plain.into_inner(), host, trusted).await?))
            }
            Security::None if tls::is_this_computer(host) => {
                let mut client = Client::new(Box::new(tcp) as Stream);
                greeting(&mut client).await?;
                Ok(client)
            }
            Security::None => Err(ApiError::with(ErrorCode::TlsFailed, "refused to sign in without encryption")),
        }
    };
    timeout(LOGIN_LIMIT, attempt).await.unwrap_or_else(|_| Err(ErrorCode::Timeout.into()))
}

async fn greeting(client: &mut Client<Stream>) -> ApiResult<()> {
    match client.read_response().await {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(ApiError::with(ErrorCode::ServerUnreachable, "the server closed the connection")),
        Err(error) => Err(ApiError::with(ErrorCode::ServerUnreachable, error)),
    }
}

/// Sends a command and hands every answer to `on`. Fails when the server refuses it or goes away.
pub async fn exec(session: &mut Session, command: &str, mut on: impl FnMut(&Response<'_>)) -> ApiResult<()> {
    if command.contains(['\r', '\n', '\0']) {
        return Err(ApiError::internal("a line break inside a command"));
    }
    let id = session.run_command(command).await.map_err(broken)?;
    loop {
        let next = timeout(ANSWER_LIMIT, session.read_response()).await.map_err(|_| ApiError::new(ErrorCode::Timeout))?;
        let Some(answer) = next.map_err(|error| ApiError::with(ErrorCode::Offline, error))? else {
            return Err(ApiError::with(ErrorCode::Offline, "the server closed the connection"));
        };
        match answer.parsed() {
            Response::Done { tag, status, outcome } if *tag == id => {
                return match status {
                    Status::Ok => Ok(()),
                    _ => Err(refusal(outcome.code.as_ref(), outcome.information.as_deref().unwrap_or_default())),
                };
            }
            other => on(other),
        }
    }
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
    ApiError::with(ErrorCode::Offline, error)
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
    let code = if has(&["application-specific password", "app password", "app-specific", "185833"]) {
        ErrorCode::AppPasswordNeeded
    } else if has(&["not enabled for imap", "imap access is disabled", "imap is disabled", "imap disabled", "enable imap"]) {
        ErrorCode::ImapDisabled
    } else if has(&["[unavailable]", "[inuse]", "[limit]", "too many", "temporar"]) {
        ErrorCode::Timeout
    } else {
        ErrorCode::SignInFailed
    };
    // The answer may repeat the address, so only its meaning goes into the log.
    ApiError::new(code)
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

    #[test]
    fn providers_say_it_in_words() {
        for (text, code) in [
            (
                "[ALERT] Application-specific password required: https://support.google.com/accounts/answer/185833",
                ErrorCode::AppPasswordNeeded,
            ),
            ("[ALERT] Your account is not enabled for IMAP use.", ErrorCode::ImapDisabled),
            ("[AUTHENTICATIONFAILED] Invalid credentials (Failure)", ErrorCode::SignInFailed),
            ("[UNAVAILABLE] Temporary authentication failure", ErrorCode::Timeout),
        ] {
            assert_eq!(sign_in_refusal(text).code, code, "{text}");
        }
    }

    #[test]
    fn names_are_quoted() {
        assert_eq!(quoted(r#"a"b\c"#), r#""a\"b\\c""#);
    }
}
