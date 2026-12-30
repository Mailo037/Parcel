//! Signing in on the page of the provider: OAuth 2 with PKCE (RFC 7636).
//!
//! In the app the browser comes back to a port on this computer. On the website it comes back to the public
//! address, and the server hands the answer over with `accounts.oauth_answer`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use parcel_model::{Account, AccountId, ApiError, ApiResult, ErrorCode, Event, OauthAnswer, OauthPage, OauthStart};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::AbortHandle;
use url::Url;

use super::address::Address;
use super::connect::{Attempt, New, Secret};
use super::providers::{Company, Kind, Quirk};
use super::store::SignIn;
use super::tokens::{self, Grant, Refusal};
use super::{Accounts, Proof, loopback, new_id, random, store};
use crate::{OauthClient, Platform};

/// How long a sign-in page may stay open.
pub(super) const LIMIT: Duration = Duration::from_secs(10 * 60);

/// The tenant that holds every personal Microsoft account.
pub(super) const MICROSOFT_PEOPLE: &str = "9188040d-6c67-4c5b-b112-36a304b66dad";

/// Where a company answers.
pub(super) struct Authority {
    pub authorize: String,
    pub token: String,
}

impl Authority {
    pub fn google() -> Self {
        Self {
            authorize: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
        }
    }

    /// `common` takes personal accounts and those of companies and schools.
    pub fn microsoft() -> Self {
        Self {
            authorize: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize".into(),
            token: "https://login.microsoftonline.com/common/oauth2/v2.0/token".into(),
        }
    }
}

/// The sign-in pages that are open right now.
#[derive(Default)]
pub(super) struct Flows(Mutex<HashMap<String, Flow>>);

struct Flow {
    state: String,
    /// Only on the website. The app hears the answer by itself.
    answer: Option<oneshot::Sender<OauthAnswer>>,
    task: AbortHandle,
}

impl Flows {
    fn with<T>(&self, work: impl FnOnce(&mut HashMap<String, Flow>) -> T) -> T {
        work(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// False when somebody else ended it already.
    fn end(&self, flow: &str) -> bool {
        self.with(|flows| flows.remove(flow)).is_some()
    }

    pub fn stop(&self) {
        self.with(|flows| flows.drain().for_each(|(_, flow)| flow.task.abort()));
    }
}

/// What has to be remembered until the browser is back.
struct Ticket {
    company: Company,
    verifier: String,
    redirect: String,
    /// Set when this is a new sign-in for a mailbox that is connected already.
    account: Option<Account>,
}

/// A sign-in that works and waits for being saved.
struct Checked {
    whose: Whose,
    sign_in: SignIn,
    secret: Secret,
}

enum Whose {
    New(New),
    Connected(AccountId),
}

/// What the provider says about the person, from the `id_token`.
#[derive(Deserialize)]
struct Claims {
    /// One client ID, or a list of them.
    aud: serde_json::Value,
    email: Option<String>,
    preferred_username: Option<String>,
    tid: Option<String>,
    /// The domain of a customer of Google.
    hd: Option<String>,
}

impl Accounts {
    pub(super) fn client(&self, company: Company) -> Option<&OauthClient> {
        match company {
            Company::Google => self.context.oauth.google.as_ref(),
            Company::Microsoft => self.context.oauth.microsoft.as_ref(),
        }
    }

    /// The public address of the website. Then the client at the provider is one of the kind "web".
    fn website(&self) -> Option<&str> {
        self.context.oauth.redirect.as_deref().filter(|_| self.context.platform == Platform::Server)
    }

    /// Microsoft refuses an app that sends a secret, and a website that does not.
    pub(super) fn client_secret(&self, company: Company) -> Option<&str> {
        let secret = self.client(company)?.secret.as_deref();
        secret.filter(|_| company == Company::Google || self.website().is_some())
    }

    pub(super) async fn oauth_start(&self, params: OauthStart) -> ApiResult<OauthPage> {
        let entry = self.world.table.by_id(&params.provider).ok_or_else(|| ApiError::not_found("no such provider"))?;
        let company = entry.oauth.ok_or_else(|| ApiError::bad_request("this provider has no sign-in page"))?;
        let client = self.client(company).ok_or(ErrorCode::OauthNotConfigured)?;
        let account = match &params.account {
            Some(id) => Some(self.mailbox(id).await?.account),
            None => None,
        };
        if let Some(account) = &account
            && self.world.table.by_id(&account.provider).and_then(|entry| entry.oauth) != Some(company)
        {
            return Err(ApiError::bad_request("the mailbox belongs to another provider"));
        }

        let (state, verifier) = (BASE64.encode(random::<32>()?), BASE64.encode(random::<32>()?));
        let (listener, redirect) = match &self.context.oauth.redirect {
            Some(redirect) => (None, redirect.clone()),
            None => {
                let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(ApiError::internal)?;
                let port = listener.local_addr().map_err(ApiError::internal)?.port();
                // Each of them only takes its own spelling, and only without a path.
                let host = if company == Company::Google { "127.0.0.1" } else { "localhost" };
                (Some(listener), format!("http://{host}:{port}"))
            }
        };

        let mut url = Url::parse(&self.world.authority(company).authorize).map_err(ApiError::internal)?;
        let scope = match company {
            Company::Google => format!("openid email {}", company.mail_scope()),
            // This page can ask for several services at once. Every token afterwards is for one of them.
            Company::Microsoft => {
                let graph = if entry.has(Quirk::GraphSend) { tokens::GRAPH_SCOPE } else { "" };
                format!("openid email profile offline_access {} {graph}", company.mail_scope()).trim_end().to_owned()
            }
        };
        url.query_pairs_mut()
            .append_pair("client_id", &client.id)
            .append_pair("redirect_uri", &redirect)
            .append_pair("response_type", "code")
            .append_pair("scope", &scope)
            .append_pair("state", &state)
            .append_pair("code_challenge", &BASE64.encode(Sha256::digest(&verifier)))
            .append_pair("code_challenge_method", "S256");
        match company {
            // A website only gets a refresh token when it asks for one, and only while the person agrees.
            Company::Google if self.website().is_some() => {
                url.query_pairs_mut().append_pair("access_type", "offline").append_pair("prompt", "consent");
            }
            Company::Google => {}
            Company::Microsoft => {
                url.query_pairs_mut().append_pair("prompt", "select_account");
            }
        }
        if let Some(address) = account.as_ref().map(|account| &account.address).or(params.address.as_ref()) {
            url.query_pairs_mut().append_pair("login_hint", address.trim());
        }

        let flow = new_id()?;
        let ticket = Ticket { company, verifier, redirect, account };
        let (me, id) = (self.shared(), flow.clone());
        self.flows.with(|flows| {
            // The task needs this lock to end, so it never ends before it is in the list.
            let (answer, task) = match listener {
                Some(listener) => {
                    let wait = loopback::listen(listener, state.clone());
                    (None, tokio::spawn(me.follow(id, ticket, async { Some(wait.await) })))
                }
                None => {
                    let (sender, wait) = oneshot::channel();
                    (Some(sender), tokio::spawn(me.follow(id, ticket, async { wait.await.ok() })))
                }
            };
            flows.insert(flow.clone(), Flow { state, answer, task: task.abort_handle() });
        });
        Ok(OauthPage { flow, url: url.into() })
    }

    pub(super) fn oauth_cancel(&self, flow: &str) {
        let Some(open) = self.flows.with(|flows| flows.remove(flow)) else { return };
        open.task.abort();
        self.context.emit(Event::OauthFailed { flow: flow.into(), error: ErrorCode::OauthCancelled.into() });
    }

    /// The website got an answer from the sign-in page. What comes of it arrives as an event.
    pub(super) fn oauth_answer(&self, answer: OauthAnswer) -> ApiResult<()> {
        let sender = self.flows.with(|flows| flows.values_mut().find(|flow| flow.state == answer.state)?.answer.take());
        let unknown = || ApiError::with(ErrorCode::OauthFailed, "nobody waits for this answer");
        sender.ok_or_else(unknown)?.send(answer).map_err(|_| unknown())
    }

    /// Sees a sign-in through to its end and reports it, unless it was cancelled.
    async fn follow(self: Arc<Self>, flow: String, ticket: Ticket, wait: impl Future<Output = Option<OauthAnswer>>) {
        let result = match tokio::time::timeout(self.world.flow_limit, wait).await {
            Ok(Some(answer)) => self.check(ticket, answer).await,
            Ok(None) => return,
            Err(_) => Err(ErrorCode::Timeout.into()),
        };
        // From here on it is too late to cancel. A sign-in that was cancelled is reported already.
        if !self.flows.end(&flow) {
            return;
        }
        let result = match result {
            Ok(Checked { whose: Whose::New(new), sign_in, secret }) => self.save_new(new, sign_in, secret).await,
            Ok(Checked { whose: Whose::Connected(id), sign_in, secret }) => self.save_again(id, sign_in, secret).await,
            Err(error) => Err(error),
        };
        self.context.emit(match result {
            Ok(account) => Event::OauthDone { flow, account: account.id },
            Err(error) => {
                tracing::warn!(%error, "a sign-in page did not lead to a mailbox");
                Event::OauthFailed { flow, error }
            }
        });
    }

    /// Gets the tokens for an answer and tries them out at the mail server.
    async fn check(&self, ticket: Ticket, answer: OauthAnswer) -> ApiResult<Checked> {
        let failed = |detail: &str| ApiError::with(ErrorCode::OauthFailed, detail);
        let company = ticket.company;
        match answer.error.as_deref() {
            Some("access_denied") => return Err(ErrorCode::OauthCancelled.into()),
            Some(word) => return Err(failed(&tokens::plain(word))),
            None => {}
        }
        let code = answer.code.ok_or_else(|| failed("the page sent no code"))?;
        let client = self.client(company).ok_or(ErrorCode::OauthNotConfigured)?;
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("code_verifier", &ticket.verifier),
            ("client_id", &client.id),
            ("redirect_uri", &ticket.redirect),
        ];
        form.extend(self.client_secret(company).map(|secret| ("client_secret", secret)));
        if company == Company::Microsoft {
            // The page also asked for Graph, and this token has to be the one for the mail servers.
            form.push(("scope", company.mail_scope()));
        }
        let grant = tokens::ask(&self.world.authority(company).token, &form).await.map_err(|refusal| match refusal {
            Refusal::No(word) => failed(&word),
            Refusal::Broken(error) => error,
        })?;
        // On Google's page a person can agree to signing in and still take away the mail.
        let scopes = grant.scope.as_deref().filter(|_| company == Company::Google);
        if scopes.is_some_and(|scopes| !scopes.split(' ').any(|scope| scope == company.mail_scope())) {
            return Err(ApiError::with(ErrorCode::OauthCancelled, "no access to the mail"));
        }
        let refresh = grant.refresh_token.clone().ok_or_else(|| failed("no refresh token"))?;
        let claims = claims(&grant, &client.id).ok_or_else(|| failed("the id token does not fit"))?;

        let login = claims.preferred_username.as_deref().and_then(|name| Address::parse(name).ok());
        let address = claims.email.as_deref().and_then(|email| Address::parse(email).ok()).or(login.clone());
        let address = address.ok_or_else(|| failed("the id token has no address"))?;
        let person = match company {
            Company::Google => claims.hd.is_none(),
            Company::Microsoft => claims.tid.as_deref() == Some(MICROSOFT_PEOPLE),
        };
        let kind = if person { Kind::Person } else { Kind::OwnDomain };
        let entry = match &ticket.account {
            Some(account) => self.world.table.by_id(&account.provider),
            None => self.world.table.by_company(company, &address.domain, kind),
        };
        let entry = entry.ok_or_else(|| failed("no such provider"))?;

        let (servers, certificate) = match &ticket.account {
            Some(account) => {
                if Address::parse(&account.address)?.mailbox() != address.mailbox() {
                    return Err(failed("this is another mailbox"));
                }
                let mailbox = self.mailbox(&account.id).await?;
                (mailbox.servers, mailbox.certificate)
            }
            None => {
                let key = address.mailbox();
                if self.context.db.run(move |tx| store::is_connected(tx, &key)).await? {
                    return Err(ErrorCode::AlreadyConnected.into());
                }
                (entry.servers(&address).ok_or(ErrorCode::ServerUnknown)?, None)
            }
        };
        // Microsoft wants the name of the account, which can differ from the address of the mailbox.
        let mut names: Vec<String> = login.iter().chain([&address]).map(Address::full).collect();
        names.dedup();
        let attempt = Attempt { entry: Some(entry), servers, names, smtp_user: None, certificate };
        let proof = Proof::Token(grant.access_token.clone());
        let (servers, certificate) = self.open(attempt, &proof).await.map_err(|error| match error.code {
            // The token is a minute old, so it is not the sign-in that the server refuses.
            ErrorCode::SignInFailed if entry.imap_off_by_default => ErrorCode::ImapDisabled.into(),
            _ => error,
        })?;

        Ok(Checked {
            whose: match ticket.account {
                Some(account) => Whose::Connected(account.id),
                None => Whose::New(New::of(Some(entry), &address)),
            },
            sign_in: SignIn { servers, certificate, oauth: true },
            secret: Secret::Tokens { refresh, scope: company.mail_scope(), access: grant.token() },
        })
    }
}

/// Reads the `id_token`. It came straight from the provider over TLS, so its signature adds nothing
/// (OpenID Connect Core, 3.1.3.7).
fn claims(grant: &Grant, client: &str) -> Option<Claims> {
    let body = grant.id_token.as_deref()?.split('.').nth(1)?;
    let claims: Claims = serde_json::from_slice(&BASE64.decode(body.trim_end_matches('=')).ok()?).ok()?;
    let ours = claims.aud == client || claims.aud.as_array().is_some_and(|list| list.iter().any(|one| one == client));
    ours.then_some(claims)
}
