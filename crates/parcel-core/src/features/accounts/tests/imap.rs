//! An IMAP server on this computer that only knows how to sign in. `tests/accounts.rs` uses it too.

use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use parcel_model::{Endpoint, Security, ServerSettings};
use rustls::pki_types::PrivatePkcs8KeyDer;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

#[derive(Clone)]
pub struct Imap {
    port: u16,
    security: Security,
    /// Of the self-signed certificate, when there is one.
    pub fingerprint: String,
    users: Arc<Mutex<Vec<(String, String)>>>,
    tries: Arc<Mutex<Vec<String>>>,
    /// What everybody else gets to hear.
    pub refusal: Arc<Mutex<&'static str>>,
}

impl Imap {
    pub async fn plain(users: &[(&str, &str)]) -> Self {
        Self::start(Security::None, users).await
    }

    pub async fn self_signed(users: &[(&str, &str)]) -> Self {
        Self::start(Security::Tls, users).await
    }

    async fn start(security: Security, users: &[(&str, &str)]) -> Self {
        let own = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
        let key = PrivatePkcs8KeyDer::from(own.signing_key.serialize_der()).into();
        #[allow(deprecated)]
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![own.cert.der().clone()], key)
            .unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(config));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server = Self {
            port: listener.local_addr().unwrap().port(),
            security,
            fingerprint: Sha256::digest(own.cert.der()).iter().map(|byte| format!("{byte:02x}")).collect(),
            users: Arc::new(Mutex::new(vec![])),
            tries: Arc::default(),
            refusal: Arc::new(Mutex::new("NO [AUTHENTICATIONFAILED] Invalid credentials")),
        };
        users.iter().for_each(|(user, secret)| server.allow(user, secret));
        let me = server.clone();
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                let (me, acceptor) = (me.clone(), acceptor.clone());
                tokio::spawn(async move {
                    if security == Security::Tls {
                        if let Ok(tls) = acceptor.accept(tcp).await {
                            me.serve(tls).await;
                        }
                    } else {
                        me.serve(tcp).await;
                    }
                });
            }
        });
        server
    }

    /// `secret` is a password or an access token.
    pub fn allow(&self, user: &str, secret: &str) {
        self.users.lock().unwrap().push((user.into(), secret.into()));
    }

    /// The user names that somebody tried since the last time.
    pub fn tries(&self) -> Vec<String> {
        std::mem::take(&mut *self.tries.lock().unwrap())
    }

    pub fn endpoint(&self) -> Endpoint {
        Endpoint { host: "127.0.0.1".into(), port: self.port, security: self.security }
    }

    pub fn servers(&self, user_name: &str) -> ServerSettings {
        ServerSettings { imap: self.endpoint(), smtp: self.endpoint(), user_name: user_name.into(), smtp_user_name: None }
    }

    fn check(&self, user: &str, secret: &str) -> bool {
        self.tries.lock().unwrap().push(user.into());
        self.users.lock().unwrap().iter().any(|known| (known.0.as_str(), known.1.as_str()) == (user, secret))
    }

    async fn serve(&self, stream: impl AsyncRead + AsyncWrite) {
        let (read, mut write) = tokio::io::split(stream);
        let mut lines = BufReader::new(Box::pin(read)).lines();
        let decode = |text: &str| String::from_utf8(BASE64.decode(text).unwrap()).unwrap();
        let mut say = async |text: String| write.write_all(format!("{text}\r\n").as_bytes()).await;
        let _ = say("* OK hello".into()).await;
        while let Ok(Some(line)) = lines.next_line().await {
            let words: Vec<&str> = line.split(' ').collect();
            let tag = words[0];
            let good = match words[1..] {
                ["AUTHENTICATE", "PLAIN"] => {
                    let _ = say("+ ".into()).await;
                    let Ok(Some(first)) = lines.next_line().await else { return };
                    let text = decode(&first);
                    let parts: Vec<&str> = text.split('\0').collect();
                    self.check(parts[1], parts[2])
                }
                ["AUTHENTICATE", "XOAUTH2", first] => {
                    let text = decode(first);
                    let user = text.strip_prefix("user=").unwrap().split('\x01').next().unwrap();
                    let token = text.split("\x01auth=Bearer ").nth(1).unwrap().trim_end_matches('\x01');
                    let good = self.check(user, token);
                    if !good {
                        // Like Gmail: the reason comes as a question that wants an empty answer.
                        let _ = say(format!("+ {}", BASE64.encode("{\"status\":\"401\"}"))).await;
                        let _ = lines.next_line().await;
                    }
                    good
                }
                _ => {
                    let _ = say(format!("* BYE\r\n{tag} OK bye")).await;
                    return;
                }
            };
            let answer = if good { "OK welcome" } else { *self.refusal.lock().unwrap() };
            let _ = say(format!("{tag} {answer}")).await;
        }
    }
}
