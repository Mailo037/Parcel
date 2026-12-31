//! Handing a finished mail to the provider over SMTP.
//!
//! Sending has two steps: [`hand_over`] brings the whole mail across, and only [`Parting::finish`] writes
//! the last line, which makes the provider send it. No crate offers that, so the protocol is written here.
//! Answers of a server may repeat addresses. Only their numbers go into an error.

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use parcel_model::{ApiError, ApiResult, Endpoint, ErrorCode, Security, ServerSettings};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::time::timeout;
use url::Host;

use super::graph;
use super::tls::{self, Stream};
use crate::features::accounts::Proof;

/// For the answer to one command, and for writing one piece of the mail.
const ANSWER_LIMIT: Duration = Duration::from_secs(60);
/// Many servers look for viruses and spam before they answer to the end of a mail.
const LAST_ANSWER_LIMIT: Duration = Duration::from_secs(5 * 60);
const PIECE: usize = 16 * 1024;
/// The most that one answer may hold in all its lines.
const ANSWER_SIZE: u64 = 64 * 1024;

/// What goes on the envelope, and the mail itself.
#[derive(Clone, Copy)]
pub struct Letter<'a> {
    pub from: &'a str,
    /// Every recipient, also the hidden ones.
    pub to: &'a [String],
    /// The whole message with CRLF line ends.
    pub raw: &'a [u8],
}

/// Why a provider did not take a mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub error: ApiError,
    /// The recipients it refused, or whose address cannot be read.
    pub recipients: Vec<String>,
}

impl From<ApiError> for Refusal {
    fn from(error: ApiError) -> Self {
        Self { error, recipients: vec![] }
    }
}

/// Everything is over there except the last word. Until [`Parting::finish`] the mail has not been sent.
/// Dropping it closes the connection, and the mail is never sent.
pub struct Parting(Way);

enum Way {
    Smtp(Connection),
    Graph(Box<graph::Mail>),
}

impl Parting {
    pub(super) fn by_graph(mail: graph::Mail) -> Self {
        Self(Way::Graph(Box::new(mail)))
    }

    /// Says the last word. An error with `send_unclear` means that the answer got lost and the mail may have left.
    ///
    /// Gives back the Message-ID with which the mail goes on, if the provider replaced the one inside it.
    pub async fn finish(self) -> Result<Option<String>, Refusal> {
        match self.0 {
            Way::Smtp(connection) => Ok(connection.finish(LAST_ANSWER_LIMIT).await?.new_id()),
            Way::Graph(mail) => {
                mail.finish().await?;
                Ok(None)
            }
        }
    }
}

/// Connects, signs in and hands over the whole mail except for the very end.
pub async fn hand_over(
    servers: &ServerSettings,
    proof: &Proof,
    trusted: Option<&str>,
    letter: Letter<'_>,
) -> Result<Parting, Refusal> {
    let envelope = Envelope::new(&letter)?;
    let mut connection = Connection::open(&servers.smtp, trusted).await?;
    if let Err(refusal) = connection.announce(servers, proof, &envelope, letter.raw).await {
        connection.quit();
        return Err(refusal);
    }
    connection.write_mail(letter.raw).await?;
    Ok(Parting(Way::Smtp(connection)))
}

/// The addresses as they are written into the commands.
struct Envelope<'a> {
    from: String,
    /// Each recipient as the person knows it and as it is written.
    to: Vec<(&'a str, String)>,
}

impl<'a> Envelope<'a> {
    fn new(letter: &Letter<'a>) -> Result<Self, Refusal> {
        if letter.to.is_empty() {
            return Err(ApiError::new(ErrorCode::RecipientMissing).into());
        }
        let from = written(letter.from).ok_or(ApiError::new(ErrorCode::RecipientInvalid))?;
        let to: Vec<_> = letter.to.iter().filter_map(|address| Some((address.as_str(), written(address)?))).collect();
        if to.len() < letter.to.len() {
            return Err(unreadable(letter.to.iter().filter(|address| written(address).is_none())));
        }
        Ok(Self { from, to })
    }
}

fn unreadable(recipients: impl Iterator<Item = impl ToString>) -> Refusal {
    Refusal { error: ErrorCode::RecipientInvalid.into(), recipients: recipients.map(|address| address.to_string()).collect() }
}

/// Checks an address and writes its domain in ASCII. Nothing that passes can end a command early.
fn written(address: &str) -> Option<String> {
    let (name, domain) = address.rsplit_once('@')?;
    let plain = |c: char| !c.is_control() && !c.is_whitespace() && !"\"(),:;<>@[\\]".contains(c);
    let readable = match name.strip_prefix('"') {
        Some(quoted) => {
            // Take the escaped ones away, then no quote may be left.
            let bare = quoted.strip_suffix('"')?.replace("\\\\", "").replace("\\\"", "");
            !bare.contains(['"', '\\', '<', '>']) && !bare.contains(char::is_control)
        }
        None => !name.is_empty() && name.chars().all(plain),
    };
    if !readable || domain.contains('%') {
        return None;
    }
    let Host::Domain(domain) = Host::parse(domain).ok()? else { return None };
    Some(format!("{name}@{domain}"))
}

struct Connection {
    stream: BufReader<Stream>,
    /// What the server can do, one line for each in capitals.
    offers: Vec<String>,
}

impl Connection {
    /// Connects, encrypts and greets.
    async fn open(endpoint: &Endpoint, trusted: Option<&str>) -> ApiResult<Self> {
        let host = endpoint.host.as_str();
        if endpoint.security == Security::None && !tls::is_this_computer(host) {
            return Err(ApiError::with(ErrorCode::TlsFailed, "refused to sign in without encryption"));
        }
        let new = |stream| Self { stream: BufReader::new(stream), offers: vec![] };
        let tcp: Stream = Box::new(tls::open(endpoint).await?);
        let mut connection = match endpoint.security {
            Security::Tls => new(tls::encrypt(tcp, host, trusted).await?),
            Security::Starttls | Security::None => new(tcp),
        };
        connection.answer(ANSWER_LIMIT).await?.expect(Stage::Greeting)?;
        connection.greet().await?;
        if endpoint.security == Security::Starttls {
            if connection.offer("STARTTLS").is_none() || !connection.command("STARTTLS").await?.is_good() {
                return Err(ApiError::with(ErrorCode::TlsFailed, "the server does not encrypt"));
            }
            if !connection.stream.buffer().is_empty() {
                return Err(ApiError::with(ErrorCode::TlsFailed, "somebody slipped data into the connection"));
            }
            connection = new(tls::encrypt(connection.stream.into_inner(), host, trusted).await?);
            connection.greet().await?;
        }
        Ok(connection)
    }

    /// Says hello with an address that every computer has, so that it tells nothing about this one.
    async fn greet(&mut self) -> ApiResult<()> {
        let answer = self.command("EHLO [127.0.0.1]").await?.expect(Stage::Greeting)?;
        self.offers = answer.lines.iter().skip(1).map(|line| line.to_ascii_uppercase()).collect();
        Ok(())
    }

    /// The rest of the line in which the server offers something.
    fn offer(&self, name: &str) -> Option<&str> {
        self.offers.iter().find_map(|line| match line.strip_prefix(name)? {
            "" => Some(""),
            rest => rest.strip_prefix(' '),
        })
    }

    /// Everything up to the point where the server waits for the mail.
    async fn announce(
        &mut self,
        servers: &ServerSettings,
        proof: &Proof,
        envelope: &Envelope<'_>,
        raw: &[u8],
    ) -> Result<(), Refusal> {
        self.sign_in(servers, proof).await?;
        self.name_sender(envelope, raw).await?;
        self.name_recipients(envelope).await?;
        let answer = self.command("DATA").await?;
        if answer.code != 354 {
            return Err(answer.refusal(Stage::Mail).into());
        }
        Ok(())
    }

    async fn sign_in(&mut self, servers: &ServerSettings, proof: &Proof) -> ApiResult<()> {
        let Some(ways) = self.offer("AUTH") else {
            return match tls::is_this_computer(&servers.smtp.host) {
                true => Ok(()),
                false => Err(ApiError::with(ErrorCode::SendingDisabled, "the server offers no way to sign in")),
            };
        };
        let knows_plain = ways.split(' ').any(|way| way == "PLAIN");
        let user = servers.smtp_user();
        let mut answer = match proof {
            Proof::Token(token) => {
                let first = BASE64.encode(format!("user={user}\x01auth=Bearer {token}\x01\x01"));
                self.command(&format!("AUTH XOAUTH2 {first}")).await?
            }
            Proof::Password(password) if knows_plain => {
                let first = BASE64.encode(format!("\0{user}\0{password}"));
                self.command(&format!("AUTH PLAIN {first}")).await?
            }
            Proof::Password(password) => {
                let mut answer = self.command("AUTH LOGIN").await?;
                for part in [user, password] {
                    if answer.code == 334 {
                        answer = self.command(&BASE64.encode(part)).await?;
                    }
                }
                answer
            }
        };
        // Gmail explains a refused token in a question. The refusal comes after an empty line.
        if answer.code == 334 {
            answer = self.command("").await?;
        }
        answer.expect(Stage::SignIn)?;
        Ok(())
    }

    async fn name_sender(&mut self, envelope: &Envelope<'_>, raw: &[u8]) -> Result<(), Refusal> {
        let mut command = format!("MAIL FROM:<{}>", envelope.from);
        if let Some(limit) = self.offer("SIZE") {
            let size: usize = lines(raw).map(|line| line.len() + 2).sum();
            // Zero means that there is no limit.
            if limit.parse().is_ok_and(|limit| (1..size).contains(&limit)) {
                return Err(ApiError::new(ErrorCode::TooLarge).into());
            }
            command += &format!(" SIZE={size}");
        }
        if !raw.is_ascii() && self.offer("8BITMIME").is_some() {
            command += " BODY=8BITMIME";
        }
        let foreign: Vec<_> = envelope.to.iter().filter(|(_, path)| !path.is_ascii()).map(|(address, _)| address).collect();
        if !foreign.is_empty() || !envelope.from.is_ascii() {
            if self.offer("SMTPUTF8").is_none() {
                return Err(match foreign.is_empty() {
                    true => ApiError::with(ErrorCode::SenderRefused, "the server takes only plain letters").into(),
                    false => unreadable(foreign.into_iter()),
                });
            }
            command += " SMTPUTF8";
        }
        self.command(&command).await?.expect(Stage::Sender)?;
        Ok(())
    }

    /// Asks about every recipient, so that the person hears about all refused ones at once.
    async fn name_recipients(&mut self, envelope: &Envelope<'_>) -> Result<(), Refusal> {
        let mut recipients = vec![];
        let mut refused = None;
        let mut other = None;
        for (address, path) in &envelope.to {
            let answer = self.command(&format!("RCPT TO:<{path}>")).await?;
            if answer.is_good() {
                continue;
            }
            let error = answer.refusal(Stage::Recipient);
            if error.code == ErrorCode::RecipientRefused {
                recipients.push(address.to_string());
                refused.get_or_insert(error);
            } else {
                other.get_or_insert(error);
            }
            // The server hangs up now.
            if answer.code == 421 {
                break;
            }
        }
        refused.or(other).map_or(Ok(()), |error| Err(Refusal { error, recipients }))
    }

    async fn write_mail(&mut self, raw: &[u8]) -> ApiResult<()> {
        let mut ready = Vec::with_capacity(2 * PIECE);
        for line in lines(raw) {
            // A line with a single dot would end the mail. The server takes the added dot off again.
            if line.starts_with(b".") {
                ready.push(b'.');
            }
            ready.extend_from_slice(line);
            ready.extend_from_slice(b"\r\n");
            if ready.len() >= PIECE {
                self.write(&ready).await?;
                ready.clear();
            }
        }
        self.write(&ready).await
    }

    async fn finish(mut self, limit: Duration) -> ApiResult<Answer> {
        // The server may have lost its patience in the meantime. Then nothing has been sent.
        let waiting = timeout(Duration::ZERO, self.stream.fill_buf()).await;
        match waiting.map(|read| read.map(<[u8]>::is_empty)) {
            Err(_) => {}
            Ok(Ok(false)) => return Err(self.answer(ANSWER_LIMIT).await?.refusal(Stage::Mail)),
            Ok(Ok(true)) => return Err(closed()),
            Ok(Err(error)) => return Err(lost(error)),
        }
        let unclear = |error| ApiError::with(ErrorCode::SendUnclear, error);
        self.write(b".\r\n").await.map_err(unclear)?;
        let answer = self.answer(limit).await.map_err(unclear)?;
        self.quit();
        match answer.code / 100 {
            2 => Ok(answer),
            4 | 5 => Err(answer.refusal(Stage::Mail)),
            _ => Err(ApiError::with(ErrorCode::SendUnclear, "the last answer makes no sense")),
        }
    }

    /// Says goodbye in the background, because nobody needs the answer.
    fn quit(mut self) {
        tokio::spawn(async move { self.command("QUIT").await });
    }

    async fn command(&mut self, line: &str) -> ApiResult<Answer> {
        if line.contains(['\r', '\n', '\0']) {
            return Err(ApiError::internal("a line break inside a command"));
        }
        self.write(format!("{line}\r\n").as_bytes()).await?;
        self.answer(ANSWER_LIMIT).await
    }

    /// Writes in pieces, so that a slow line gets the time it needs and a dead one is noticed.
    async fn write(&mut self, bytes: &[u8]) -> ApiResult<()> {
        for piece in bytes.chunks(PIECE) {
            let write = async {
                self.stream.write_all(piece).await?;
                self.stream.flush().await
            };
            timeout(ANSWER_LIMIT, write).await.map_err(|_| ApiError::new(ErrorCode::Timeout))?.map_err(lost)?;
        }
        Ok(())
    }

    async fn answer(&mut self, limit: Duration) -> ApiResult<Answer> {
        timeout(limit, self.read_answer()).await.map_err(|_| ApiError::new(ErrorCode::Timeout))?
    }

    async fn read_answer(&mut self) -> ApiResult<Answer> {
        let mut input = (&mut self.stream).take(ANSWER_SIZE);
        let mut lines = vec![];
        loop {
            let mut line = vec![];
            input.read_until(b'\n', &mut line).await.map_err(lost)?;
            if !line.ends_with(b"\n") {
                return Err(match input.limit() {
                    0 => ApiError::with(ErrorCode::ServerUnreachable, "the answer never ends"),
                    _ => closed(),
                });
            }
            let line = String::from_utf8_lossy(&line);
            let code = line.get(..3).filter(|code| code.bytes().all(|byte| byte.is_ascii_digit()));
            let Some(code) = code.and_then(|code| code.parse().ok()) else {
                return Err(ApiError::with(ErrorCode::ServerUnreachable, "this is not a mail server"));
            };
            lines.push(line[3..].trim_start_matches(['-', ' ']).trim_end().to_owned());
            if line.as_bytes()[3] != b'-' {
                return Ok(Answer { code, lines });
            }
        }
    }
}

fn lost(error: std::io::Error) -> ApiError {
    ApiError::with(ErrorCode::Offline, error)
}

fn closed() -> ApiError {
    ApiError::with(ErrorCode::Offline, "the server closed the connection")
}

/// The lines of a mail without their ends. A single CR or LF ends a line too. Servers disagree about
/// those, and somebody could use that to hide a second mail behind the first.
fn lines(mut rest: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest.iter().position(|byte| matches!(byte, b'\r' | b'\n')).unwrap_or(rest.len());
        let (line, after) = rest.split_at(end);
        rest = after.strip_prefix(b"\r\n").or(after.get(1..)).unwrap_or_default();
        Some(line)
    })
}

/// How far the conversation was when the server refused something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Greeting,
    SignIn,
    Sender,
    Recipient,
    Mail,
}

#[derive(Debug)]
struct Answer {
    code: u16,
    /// What stands behind the code, at least one line.
    lines: Vec<String>,
}

impl Answer {
    fn is_good(&self) -> bool {
        self.code / 100 == 2
    }

    fn expect(self, stage: Stage) -> ApiResult<Self> {
        if self.is_good() { Ok(self) } else { Err(self.refusal(stage)) }
    }

    /// The more precise code that many servers put in front of the text, for example 5.7.1.
    fn status(&self) -> &str {
        let word = self.lines[0].split(' ').next().unwrap_or_default().trim_matches(|c: char| !c.is_ascii_digit());
        let is_number = |part: &str| (1..=3).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit());
        if word.split('.').count() == 3 && word.split('.').all(is_number) { word } else { "" }
    }

    /// Outlook gives every mail a new Message-ID and says it in its last answer:
    /// `250 2.0.0 OK <new@prod.outlook.com> [Hostname=…]`. Answers to the mail name only that one.
    fn new_id(&self) -> Option<String> {
        let (_, rest) = self.lines.iter().find(|line| line.contains("[Hostname="))?.split_once('<')?;
        let (id, _) = rest.split_once('>')?;
        (id.contains('@') && id.bytes().all(|byte| byte.is_ascii_graphic())).then(|| id.to_owned())
    }

    fn refusal(&self, stage: Stage) -> ApiError {
        ApiError::with(meaning(stage, self), format!("{stage:?}: {} {}", self.code, self.status()).trim_end())
    }
}

/// What a refusal means. The numbers are often too general, then only the words tell.
fn meaning(stage: Stage, answer: &Answer) -> ErrorCode {
    let code = answer.code;
    let status = answer.status();
    let words = answer.lines.join(" ").to_lowercase();
    let has = |parts: &[&str]| parts.iter().any(|part| words.contains(part));

    // Comes as "try again later" too, but the next time there are just as many.
    if matches!(status, "4.5.3" | "5.5.3") {
        return ErrorCode::TooManyRecipients;
    }
    if code / 100 == 4 {
        return ErrorCode::ProviderBusy;
    }
    // Microsoft uses 5.7.139 for a wrong password too.
    if status == "5.7.139" && !has(&["credentials were incorrect"])
        || has(&["smtpclientauthentication is disabled", "basic authentication is", "access rights to this service"])
    {
        return ErrorCode::SendingDisabled;
    }
    let needs_password = matches!(code, 530 | 534 | 535 | 538);
    if stage == Stage::SignIn || needs_password {
        if has(&["too many"]) {
            return ErrorCode::ProviderBusy;
        }
        if has(&[
            "application-specific password",
            "application password",
            "app password",
            "app-specific",
            "authorization code",
            "185833",
        ]) {
            return ErrorCode::AppPasswordNeeded;
        }
    }
    if needs_password {
        return ErrorCode::SignInFailed;
    }
    if matches!(status, "5.3.4" | "5.2.3") {
        return ErrorCode::TooLarge;
    }
    if code == 552 || status == "5.2.2" {
        match stage {
            // The mailbox of the recipient is full.
            Stage::Recipient => return ErrorCode::RecipientRefused,
            // 5.7 is about forbidden files.
            _ if status != "5.2.2" && !status.starts_with("5.7") => return ErrorCode::TooLarge,
            _ => {}
        }
    }
    if matches!(status, "5.4.5" | "5.1.90")
        || has(&[
            "limit exceeded",
            "sending limit",
            "daily limit",
            "rate limit",
            "quota exceeded",
            "quotaexceeded",
            "outboundspam",
            "throttled",
            "too many messages",
            "unusual sending activity",
        ])
    {
        return ErrorCode::ProviderBusy;
    }
    // Some servers judge the sender only when they hear the recipients or have the mail.
    if matches!(status, "5.7.60" | "5.1.7" | "5.1.8")
        || has(&["sender address", "sendasdenied", "send as this sender", "relaying disallowed"])
    {
        return ErrorCode::SenderRefused;
    }
    match stage {
        Stage::Greeting => ErrorCode::ServerUnreachable,
        Stage::SignIn => ErrorCode::SignInFailed,
        Stage::Sender => ErrorCode::SenderRefused,
        Stage::Recipient => ErrorCode::RecipientRefused,
        Stage::Mail => ErrorCode::SendRefused,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tokio::net::TcpListener;
    use tokio::sync::mpsc;
    use tokio_rustls::TlsAcceptor;

    use super::*;

    const OFFERS: &str = "250-fake\r\n250-SIZE 1000000\r\n250-8BITMIME\r\n250-STARTTLS\r\n250 AUTH LOGIN PLAIN XOAUTH2\r\n";
    /// An answer that never comes.
    const SILENCE: &str = "silence";
    const HANG_UP: &str = "";

    /// Answers of a server to the lines that begin with a word. It has a good answer for everything else.
    type Script = &'static [(&'static str, &'static str)];

    /// What a server heard on one connection.
    #[derive(Debug, Default)]
    struct Talk {
        lines: Vec<String>,
        /// The mail exactly as it came, without the last dot.
        mail: Vec<u8>,
        /// The last dot came.
        sent: bool,
    }

    /// A mail server with a self-signed certificate that records everything.
    struct Fake {
        servers: ServerSettings,
        trusted: String,
        talks: mpsc::UnboundedReceiver<Talk>,
    }

    impl Fake {
        async fn new(security: Security, script: Script) -> Self {
            let own = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
            let trusted = tls::fingerprint(own.cert.der());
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
            let (report, talks) = mpsc::unbounded_channel();
            tokio::spawn(async move {
                loop {
                    let (tcp, _) = listener.accept().await.unwrap();
                    let mut talk = Talk::default();
                    if security == Security::Tls {
                        let tls = acceptor.accept(tcp).await.unwrap();
                        converse(BufReader::new(Box::new(tls)), true, script, &mut talk).await;
                    } else if let Some(plain) = converse(BufReader::new(Box::new(tcp)), true, script, &mut talk).await
                        && let Ok(tls) = acceptor.accept(plain).await
                    {
                        converse(BufReader::new(Box::new(tls)), false, script, &mut talk).await;
                    }
                    let _ = report.send(talk);
                }
            });
            let endpoint = Endpoint { host: "127.0.0.1".into(), port, security };
            let servers = ServerSettings {
                imap: endpoint.clone(),
                smtp: endpoint,
                user_name: "ana@x.example".into(),
                smtp_user_name: None,
            };
            Self { servers, trusted, talks }
        }

        async fn hand_over(&self, proof: Proof, from: &str, to: &[&str], raw: &[u8]) -> Result<Parting, Refusal> {
            let to: Vec<_> = to.iter().map(|address| address.to_string()).collect();
            hand_over(&self.servers, &proof, Some(&self.trusted), Letter { from, to: &to, raw }).await
        }

        /// Sends a small mail to one recipient.
        async fn send(&self) -> Result<(), Refusal> {
            self.hand_over(password(), "ana@x.example", &["bo@y.example"], b"Subject: Hi\r\n\r\nHello\r\n")
                .await?
                .finish()
                .await
                .map(|_| ())
        }

        async fn talk(&mut self) -> Talk {
            timeout(Duration::from_secs(5), self.talks.recv()).await.expect("the connection ends").unwrap()
        }
    }

    /// Plays the server until the connection ends. Hands the bare connection back after STARTTLS.
    async fn converse(mut stream: BufReader<Stream>, greets: bool, script: Script, talk: &mut Talk) -> Option<Stream> {
        let scripted = |line: &str| script.iter().find(|(word, _)| line.starts_with(word)).map(|(_, answer)| *answer);
        if greets {
            stream.write_all(scripted("greeting").unwrap_or("220 fake\r\n").as_bytes()).await.ok()?;
        }
        let mut writes_mail = false;
        loop {
            let mut line = vec![];
            if stream.read_until(b'\n', &mut line).await.unwrap_or(0) == 0 {
                return None;
            }
            let ends_mail = line == b".\r\n" && (talk.mail.is_empty() || talk.mail.ends_with(b"\r\n"));
            let answer = if writes_mail && !ends_mail {
                talk.mail.extend_from_slice(&line);
                match std::str::from_utf8(&line).ok().and_then(scripted) {
                    Some(answer) => answer,
                    None => continue,
                }
            } else if writes_mail {
                writes_mail = false;
                talk.sent = true;
                scripted("the end").unwrap_or("250 2.0.0 sent\r\n")
            } else {
                let line = String::from_utf8(line).unwrap().trim_end_matches("\r\n").to_owned();
                let answer = scripted(&line).unwrap_or(match line.split(' ').next().unwrap() {
                    "EHLO" => OFFERS,
                    "STARTTLS" => "220 go ahead\r\n",
                    "AUTH" => "235 2.7.0 welcome\r\n",
                    "MAIL" | "RCPT" => "250 2.1.0 fine\r\n",
                    "DATA" => "354 go ahead\r\n",
                    "QUIT" => "221 bye\r\n",
                    _ => "500 what\r\n",
                });
                writes_mail = line == "DATA" && answer.starts_with('3');
                let starts_tls = line == "STARTTLS" && answer.starts_with('2');
                talk.lines.push(line);
                if starts_tls {
                    stream.write_all(answer.as_bytes()).await.ok()?;
                    return Some(stream.into_inner());
                }
                answer
            };
            match answer {
                HANG_UP => return None,
                SILENCE => {}
                answer => stream.write_all(answer.as_bytes()).await.ok()?,
            }
            if answer.starts_with("221") || answer.starts_with("421") {
                return None;
            }
        }
    }

    fn password() -> Proof {
        Proof::Password("pass word ü".into())
    }

    fn code(result: Result<impl Sized, Refusal>) -> ErrorCode {
        result.err().expect("a refusal").error.code
    }

    /// Takes off the dots that the sender had to add.
    fn unstuffed(mail: &[u8]) -> Vec<u8> {
        lines(mail).flat_map(|line| [line.strip_prefix(b".").unwrap_or(line), b"\r\n"].concat()).collect()
    }

    #[tokio::test]
    async fn a_mail_goes_through_an_encrypted_connection() {
        let mut fake = Fake::new(Security::Tls, &[]).await;
        let raw = "Subject: Hi\r\n\r\nGrüße\r\n".as_bytes();
        let parting = fake.hand_over(password(), "ana@x.example", &["bo@y.example", "cleo@MÜNCHEN.example"], raw).await.unwrap();
        assert!(fake.talks.try_recv().is_err());
        parting.finish().await.unwrap();
        let talk = fake.talk().await;
        let auth = format!("AUTH PLAIN {}", BASE64.encode("\0ana@x.example\0pass word ü"));
        assert_eq!(
            talk.lines,
            [
                "EHLO [127.0.0.1]",
                &auth,
                &format!("MAIL FROM:<ana@x.example> SIZE={} BODY=8BITMIME", raw.len()),
                "RCPT TO:<bo@y.example>",
                "RCPT TO:<cleo@xn--mnchen-3ya.example>",
                "DATA",
                "QUIT"
            ]
        );
        assert!(talk.sent);
        assert_eq!(talk.mail, raw);
    }

    #[test]
    fn outlook_gives_a_mail_a_new_name() {
        let new_id = |line: &str| Answer { code: 250, lines: vec![line.into()] }.new_id();
        let outlook = "2.0.0 OK <AS8P0123@AS8P0123.eurprd08.prod.outlook.com> [Hostname=AS8P0123.eurprd08.prod.outlook.com]";
        assert_eq!(new_id(outlook).as_deref(), Some("AS8P0123@AS8P0123.eurprd08.prod.outlook.com"));
        assert_eq!(new_id("2.0.0 Ok: queued for <bo@y.example>"), None);
        assert_eq!(new_id("2.0.0 OK <> [Hostname=a]"), None);
    }

    #[tokio::test]
    async fn starttls_comes_before_anything_secret() {
        let mut fake = Fake::new(Security::Starttls, &[]).await;
        fake.send().await.unwrap();
        let talk = fake.talk().await;
        assert_eq!(talk.lines[..3], ["EHLO [127.0.0.1]", "STARTTLS", "EHLO [127.0.0.1]"]);
        assert!(talk.lines[3].starts_with("AUTH PLAIN ") && talk.sent);

        let scripts: [Script; 3] = [
            &[("EHLO", "250-fake\r\n250 AUTH PLAIN\r\n")],
            &[("STARTTLS", "454 4.7.0 TLS not available\r\n")],
            &[("STARTTLS", "220 go ahead\r\n250-fake\r\n250 AUTH PLAIN\r\n")],
        ];
        for script in scripts {
            let mut fake = Fake::new(Security::Starttls, script).await;
            assert_eq!(code(fake.send().await), ErrorCode::TlsFailed);
            assert!(!fake.talk().await.lines.iter().any(|line| line.starts_with("AUTH")));
        }
    }

    #[tokio::test]
    async fn only_this_computer_may_stay_without_encryption() {
        let mut fake = Fake::new(Security::None, &[("EHLO", "250 fake\r\n")]).await;
        fake.send().await.unwrap();
        let talk = fake.talk().await;
        assert_eq!(talk.lines[1], "MAIL FROM:<ana@x.example>");
        assert!(talk.sent);

        fake.servers.smtp.host = "192.0.2.1".into();
        assert_eq!(code(fake.send().await), ErrorCode::TlsFailed);
    }

    #[tokio::test]
    async fn tokens_and_old_servers_sign_in_their_own_way() {
        let mut fake = Fake::new(Security::Tls, &[]).await;
        let raw = b"\r\nHello\r\n";
        fake.hand_over(Proof::Token("t".into()), "a@x.example", &["b@y.example"], raw).await.unwrap().finish().await.unwrap();
        let auth = format!("AUTH XOAUTH2 {}", BASE64.encode("user=ana@x.example\x01auth=Bearer t\x01\x01"));
        assert_eq!(fake.talk().await.lines[1], auth);

        let mut fake = Fake::new(
            Security::Tls,
            &[
                ("greeting", "220 fake\r\n"),
                ("EHLO", OFFERS),
                ("AUTH", "334 eyJzdGF0dXMiOiI0MDEifQ==\r\n"),
                ("", "535-5.7.8 Username and Password not accepted.\r\n535 5.7.8 x\r\n"),
            ],
        )
        .await;
        let refusal = fake.hand_over(Proof::Token("t".into()), "a@x.example", &["b@y.example"], raw).await.err().unwrap();
        assert_eq!(refusal.error, ApiError::with(ErrorCode::SignInFailed, "SignIn: 535 5.7.8"));
        assert_eq!(fake.talk().await.lines[2..], ["", "QUIT"]);

        let mut fake = Fake::new(
            Security::Tls,
            &[
                ("EHLO", "250-fake\r\n250 AUTH LOGIN\r\n"),
                ("AUTH LOGIN", "334 VXNlcm5hbWU6\r\n"),
                ("YW5hQHguZXhhbXBsZQ==", "334 UGFzc3dvcmQ6\r\n"),
                ("cGFzcyB3b3JkIMO8", "235 welcome\r\n"),
            ],
        )
        .await;
        fake.send().await.unwrap();
        assert!(fake.talk().await.sent);
    }

    #[tokio::test]
    async fn one_refused_recipient_stops_the_mail_for_all() {
        let mut fake = Fake::new(
            Security::Tls,
            &[("RCPT TO:<no", "550 5.1.1 User unknown\r\n"), ("RCPT TO:<later", "450 4.2.1 Try again\r\n")],
        )
        .await;
        let to = ["bo@y.example", "no.1@y.example", "later@y.example", "no.2@ü.example"];
        let refusal = fake.hand_over(password(), "ana@x.example", &to, b"\r\n").await.err().unwrap();
        assert_eq!(refusal.error, ApiError::with(ErrorCode::RecipientRefused, "Recipient: 550 5.1.1"));
        assert_eq!(refusal.recipients, ["no.1@y.example", "no.2@ü.example"]);
        let talk = fake.talk().await;
        assert!(!talk.lines.contains(&"DATA".into()) && !talk.sent);

        assert!(fake.hand_over(password(), "ana@x.example", &to[..1], b"\r\n").await.is_ok());
        let refusal = fake.hand_over(password(), "ana@x.example", &[to[0], to[2]], b"\r\n").await.err().unwrap();
        assert_eq!((refusal.error.code, refusal.recipients.len()), (ErrorCode::ProviderBusy, 0));
    }

    #[tokio::test]
    async fn nothing_in_a_mail_can_end_it_early() {
        let mut fake = Fake::new(Security::Tls, &[]).await;
        for raw in [
            ".\r\n..\r\n.hidden\r\n\r\n.\r\nMAIL FROM:<x@y.example>\r\n",
            "one\n.\ntwo\r.\rthree\r\n.\nfour\n.\r\nfive\r\r\n.\r\n\r",
            "\r\n.\r\n.\r\n",
            "no end",
            ".",
            "",
        ] {
            let parting = fake.hand_over(password(), "a@x.example", &["b@y.example"], raw.as_bytes()).await.unwrap();
            parting.finish().await.unwrap();
            let talk = fake.talk().await;
            let lines = raw.replace("\r\n", "\n").replace('\r', "\n");
            let mut expected = lines.replace('\n', "\r\n");
            if !lines.is_empty() && !lines.ends_with('\n') {
                expected += "\r\n";
            }
            assert!(talk.sent);
            assert_eq!(talk.lines.last().unwrap(), "QUIT");
            assert_eq!(String::from_utf8(unstuffed(&talk.mail)).unwrap(), expected);
            let wire = String::from_utf8(talk.mail).unwrap();
            assert!(!wire.starts_with(".\r\n") && !wire.contains("\r\n.\r\n"), "{wire:?}");
            assert!(!wire.replace("\r\n", "").contains(['\r', '\n']), "{wire:?}");
            assert!(talk.lines[2].ends_with(&format!(" SIZE={}", expected.len())));
        }
    }

    #[tokio::test]
    async fn a_large_mail_arrives_whole() {
        let mut fake =
            Fake::new(Security::Starttls, &[("EHLO", "250-fake\r\n250-SIZE 0\r\n250-STARTTLS\r\n250 AUTH PLAIN\r\n")]).await;
        let raw = [&b"x".repeat(3 * PIECE)[..], b"\r\n", &b".a line of a mail\r\n".repeat(50_000)].concat();
        let parting = fake.hand_over(password(), "a@x.example", &["b@y.example"], &raw).await.unwrap();
        parting.finish().await.unwrap();
        assert!(unstuffed(&fake.talk().await.mail) == raw);
    }

    #[tokio::test]
    async fn a_mail_above_the_limit_is_not_sent() {
        let mut fake = Fake::new(Security::Tls, &[("EHLO", "250-fake\r\n250-SIZE 9\r\n250 AUTH PLAIN\r\n")]).await;
        let to = ["b@y.example"];
        assert!(fake.hand_over(password(), "a@x.example", &to, b"\n123456\n").await.is_err());
        assert_eq!(fake.talk().await.lines.last().unwrap(), "QUIT");
        assert!(fake.hand_over(password(), "a@x.example", &to, b"1234567").await.is_ok());
        assert_eq!(code(fake.hand_over(password(), "a@x.example", &to, b"12345678").await), ErrorCode::TooLarge);
    }

    #[tokio::test]
    async fn a_lost_connection_is_only_unclear_after_the_last_dot() {
        let scripts: [(Script, ErrorCode); 7] = [
            (&[("greeting", "554 5.7.1 go away\r\n")], ErrorCode::ServerUnreachable),
            (&[("DATA", HANG_UP)], ErrorCode::Offline),
            (&[("Hello", HANG_UP)], ErrorCode::Offline),
            (&[("Hello", "421 4.4.2 timeout\r\n")], ErrorCode::ProviderBusy),
            (&[("the end", HANG_UP)], ErrorCode::SendUnclear),
            (&[("the end", "what\r\n")], ErrorCode::SendUnclear),
            (&[("the end", "554 5.7.1 [HM08] Message rejected due to local policy.\r\n")], ErrorCode::SendRefused),
        ];
        for (script, expected) in scripts {
            let fake = Fake::new(Security::Tls, script).await;
            let result = match fake.hand_over(password(), "a@x.example", &["b@y.example"], b"\r\nHello\r\n").await {
                Ok(parting) => {
                    // The server needs a moment to hang up.
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    parting.finish().await
                }
                Err(refusal) => Err(refusal),
            };
            assert_eq!(code(result), expected, "{script:?}");
        }
    }

    #[tokio::test]
    async fn waiting_for_the_last_answer_has_an_end() {
        let fake = Fake::new(Security::Tls, &[("the end", SILENCE)]).await;
        let parting = fake.hand_over(password(), "a@x.example", &["b@y.example"], b"\r\n").await.unwrap();
        let Way::Smtp(connection) = parting.0 else { panic!("not over SMTP") };
        assert_eq!(connection.finish(Duration::from_millis(50)).await.unwrap_err().code, ErrorCode::SendUnclear);
    }

    #[tokio::test]
    async fn a_mail_can_leave_in_the_background() {
        let fake = Fake::new(Security::Tls, &[]).await;
        tokio::spawn(async move { fake.send().await }).await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn a_dropped_parting_sends_nothing() {
        let mut fake = Fake::new(Security::Tls, &[]).await;
        drop(fake.hand_over(password(), "a@x.example", &["b@y.example"], b"\r\nHello\r\n").await.unwrap());
        let talk = fake.talk().await;
        assert_eq!(talk.mail, b"\r\nHello\r\n");
        assert_eq!(talk.lines.last().unwrap(), "DATA");
        assert!(!talk.sent);
    }

    #[tokio::test]
    async fn an_endless_answer_does_not_fill_the_memory() {
        for endless in ["250-more\r\n", "250 x"] {
            let answer: &str = endless.repeat(ANSWER_SIZE as usize / 4).leak();
            let fake = Fake::new(Security::Tls, vec![("EHLO", answer)].leak()).await;
            assert_eq!(code(fake.send().await), ErrorCode::ServerUnreachable);
        }
    }

    #[tokio::test]
    async fn foreign_letters_need_a_server_that_knows_them() {
        let mut fake = Fake::new(Security::Tls, &[]).await;
        let refusal = fake.hand_over(password(), "a@x.example", &["b@y.example", "jörg@y.example"], b"").await.err().unwrap();
        assert_eq!((refusal.error.code, refusal.recipients), (ErrorCode::RecipientInvalid, vec!["jörg@y.example".into()]));
        assert_eq!(code(fake.hand_over(password(), "jörg@y.example", &["b@y.example"], b"").await), ErrorCode::SenderRefused);
        assert_eq!(fake.talk().await.lines.len(), 3);

        let mut fake = Fake::new(Security::Tls, &[("EHLO", "250-fake\r\n250-SMTPUTF8\r\n250 AUTH PLAIN\r\n")]).await;
        assert!(fake.hand_over(password(), "a@x.example", &["jörg@y.example"], b"").await.is_ok());
        assert_eq!(fake.talk().await.lines[2..4], ["MAIL FROM:<a@x.example> SMTPUTF8", "RCPT TO:<jörg@y.example>"]);
    }

    #[tokio::test]
    async fn unreadable_addresses_never_reach_the_server() {
        for good in ["a.b+c@x.example", "a..b.@x.example", "\"a b\\\"@c\"@x.example", "o'neil@x_y.example", "jörg@x.example"] {
            assert_eq!(written(good).as_deref(), Some(good));
        }
        let bad = [
            "",
            "a",
            "@x.example",
            "a@",
            "a b@x.example",
            "a@x.example> SIZE=1",
            "a@x.example\r\nDATA",
            "a\r\nDATA\r\n@x.example",
            "a>\0@x.example",
            "<a@x.example>",
            "a,b@x.example",
            "\"a@x.example",
            "\"a\"b\"@x.example",
            "\"a\\\"@x.example",
            "\"a\nb\"@x.example",
            "\"a>b\"@x.example",
            "a@x%0d%0a.example",
            "a@x\u{2028}y.example",
            "a@127.0.0.1",
        ];
        let mut fake = Fake::new(Security::Tls, &[]).await;
        for address in bad {
            assert_eq!(written(address), None, "{address:?}");
        }
        let refusal = fake.hand_over(password(), "a@x.example", &["b@y.example", bad[6]], b"").await.err().unwrap();
        assert_eq!((refusal.error.code, refusal.recipients), (ErrorCode::RecipientInvalid, vec![bad[6].to_owned()]));
        assert_eq!(code(fake.hand_over(password(), bad[6], &["b@y.example"], b"").await), ErrorCode::RecipientInvalid);
        assert_eq!(code(fake.hand_over(password(), "a@x.example", &[], b"").await), ErrorCode::RecipientMissing);
        assert!(fake.talks.try_recv().is_err());
    }

    #[test]
    fn providers_say_it_in_words() {
        use ErrorCode::*;
        use Stage::*;
        for (stage, text, code) in [
            (Greeting, "421 4.7.0 Try again later, closing connection.", ProviderBusy),
            (Greeting, "554 5.7.1 Service unavailable; Client host [192.0.2.1] blocked", ServerUnreachable),
            (
                SignIn,
                "535 5.7.139 Authentication unsuccessful, SmtpClientAuthentication is disabled for the Mailbox.",
                SendingDisabled,
            ),
            (
                SignIn,
                "535 5.7.139 Authentication unsuccessful, SmtpClientAuthentication is disabled for the Tenant.",
                SendingDisabled,
            ),
            (SignIn, "535 5.7.139 Authentication unsuccessful, basic authentication is disabled.", SendingDisabled),
            (SignIn, "535 5.7.139 Authentication unsuccessful, the request did not meet the criteria", SendingDisabled),
            (SignIn, "535 5.7.139 Authentication unsuccessful, the user credentials were incorrect.", SignInFailed),
            (SignIn, "550 5.7.30 Basic authentication is not supported for Client Submission.", SendingDisabled),
            (SignIn, "535 5.7.8 authentication failed: This user does not have access rights to this service", SendingDisabled),
            (SignIn, "535 5.7.3 Authentication unsuccessful", SignInFailed),
            (SignIn, "535 5.7.8 Username and Password not accepted. For more information, go to", SignInFailed),
            (SignIn, "535 Authentication credentials invalid", SignInFailed),
            (SignIn, "504 5.7.4 Unrecognized authentication type", SignInFailed),
            (SignIn, "534 5.7.9 Application-specific password required. Learn more at", AppPasswordNeeded),
            (SignIn, "534 5.7.14 Please log in through your web browser and then try again.", SignInFailed),
            (SignIn, "535 Login Fail. Please enter your authorization code to login.", AppPasswordNeeded),
            (SignIn, "535 5.7.0 NEOBHODIM parol prilozheniya / Application password is REQUIRED", AppPasswordNeeded),
            (SignIn, "454 4.7.0 Too many login attempts, please try again later.", ProviderBusy),
            (SignIn, "535 5.7.0 (#AUTH005) Too many bad auth attempts.", ProviderBusy),
            (SignIn, "432 4.3.2 Concurrent connections limit exceeded.", ProviderBusy),
            (Sender, "530 5.7.0 Authentication Required.", SignInFailed),
            (Sender, "530 5.7.57 Client not authenticated to send mail.", SignInFailed),
            (Sender, "552 5.3.4 Message size exceeds fixed maximum message size", TooLarge),
            (Sender, "552 Message size exceeds fixed maximum message size", TooLarge),
            (Sender, "550 Requested action not taken: mailbox unavailable Sender address is not allowed.", SenderRefused),
            (Sender, "501 5.1.7 Invalid address", SenderRefused),
            (Sender, "550 5.4.5 Daily user sending limit exceeded. For more information", ProviderBusy),
            (Recipient, "553 5.7.1 <a@x.example>: Sender address rejected: not owned by user b@x.example", SenderRefused),
            (Recipient, "553 Relaying disallowed as a@x.example", SenderRefused),
            (Recipient, "550 5.1.1 The email account that you tried to reach does not exist.", RecipientRefused),
            (Recipient, "550 #5.1.0 Address rejected.", RecipientRefused),
            (Recipient, "452 4.5.3 Your message has too many recipients.", TooManyRecipients),
            (Recipient, "452 Too many recipients received this hour", ProviderBusy),
            (Recipient, "550 5.5.3 Too many recipients", TooManyRecipients),
            (Recipient, "552 5.2.2 <b@y.example> Quota exceeded (mailbox for user is full)", RecipientRefused),
            (Recipient, "452 4.2.2 The recipient's inbox is out of storage space.", ProviderBusy),
            (Recipient, "450 4.2.0 Greylisted, please try again later", ProviderBusy),
            (Mail, "550 5.4.5 Daily user sending limit exceeded. For more information", ProviderBusy),
            (Mail, "550 5.7.1 Daily SMTP relay sending limit exceeded for this customer.", ProviderBusy),
            (Mail, "550 5.1.90 Your message can't be sent because you've reached your daily limit", ProviderBusy),
            (Mail, "554 5.2.0 STOREDRV.Submission.Exception:SubmissionQuotaExceededException", ProviderBusy),
            (Mail, "554 5.2.2 mailbox full; STOREDRV.Submission.Exception:QuotaExceededException", ProviderBusy),
            (Mail, "554 5.2.0 STOREDRV.Submission.Exception:OutboundSpamException; Failed to process", ProviderBusy),
            (Mail, "550 5.2.252 Sender throttled due to continuous send as denied errors.", ProviderBusy),
            (Mail, "550 5.4.6 Unusual sending activity detected. Please try after sometime", ProviderBusy),
            (Mail, "554 5.2.0 STOREDRV.Submission.Exception:SendAsDeniedException.MapiExceptionSendAsDenied", SenderRefused),
            (Mail, "550 5.7.60 SMTP; Client does not have permissions to send as this sender", SenderRefused),
            (Mail, "550 5.7.1 Client does not have permissions to send as this sender", SenderRefused),
            (Mail, "550 5.1.8 Access denied, bad outbound sender", SenderRefused),
            (Mail, "552 5.3.4 Your message exceeded Google's message size limits.", TooLarge),
            (Mail, "554 5.2.3 Message too large", TooLarge),
            (Mail, "552 5.7.0 This message was blocked because its content presents a potential", SendRefused),
            (Mail, "554 5.7.1 [HM08] Message rejected due to local policy.", SendRefused),
            (Mail, "554 5.6.0 Email message is malformed. Not accepted.", SendRefused),
            (Mail, "550 5.7.1 185.7.60.1 is on a list", SendRefused),
            (Mail, "451 4.3.0 Mail server temporarily rejected message.", ProviderBusy),
        ] {
            let answer = Answer { code: text[..3].parse().unwrap(), lines: vec![text[4..].into()] };
            assert_eq!(meaning(stage, &answer), code, "{text}");
        }
    }
}
