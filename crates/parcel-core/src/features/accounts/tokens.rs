//! Access tokens for mailboxes that signed in on the page of their provider.
//!
//! An access token lives about an hour and only in memory. The refresh token that gets the next one is a secret
//! like a password. Every use has its own scope, so that a token for something else than IMAP and SMTP can be
//! asked for in the same way.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use parcel_model::{AccountState, ApiError, ApiResult, ErrorCode};
use serde::Deserialize;

use super::providers::Company;
use super::store::Mailbox;
use super::{Accounts, lookup, oauth_key};
use crate::net::tls;

/// A token is renewed when it has less than this left, in seconds. A connection made with it needs some time.
const SPARE: u64 = 5 * 60;
const ANSWER_SIZE: usize = 128 * 1024;

/// The access tokens of one mailbox, by scope.
pub(super) type Tokens = HashMap<String, Token>;

pub(super) struct Token {
    secret: String,
    /// Seconds since 1970. The clock of the device counts on while it sleeps, unlike `Instant`.
    until: u64,
}

/// What a token address gives out.
#[derive(Deserialize)]
pub(super) struct Grant {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: Option<u64>,
    pub id_token: Option<String>,
    pub scope: Option<String>,
}

impl Grant {
    pub fn token(&self) -> Token {
        Token { secret: self.access_token.clone(), until: now().saturating_add(self.expires_in.unwrap_or(3600)) }
    }
}

pub(super) enum Refusal {
    /// The provider said no, with one of the words of RFC 6749.
    No(String),
    /// There was no real answer.
    Broken(ApiError),
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_secs()).unwrap_or_default()
}

/// Asks a token address. Nothing of what was sent or received ends up in an error.
pub(super) async fn ask(url: &str, form: &[(&str, &str)]) -> Result<Grant, Refusal> {
    #[derive(Deserialize)]
    struct No {
        error: String,
    }
    let broken = |error: reqwest::Error| {
        let code = if error.is_timeout() { ErrorCode::Timeout } else { ErrorCode::Offline };
        Refusal::Broken(ApiError::with(code, error.without_url()))
    };
    let answer = tls::http().map_err(Refusal::Broken)?.post(url).form(form).send().await.map_err(broken)?;
    let status = answer.status();
    if status.is_server_error() || status.as_u16() == 429 {
        return Err(Refusal::Broken(ApiError::with(ErrorCode::Offline, format!("the token address answered {status}"))));
    }
    let body = lookup::text(answer, ANSWER_SIZE).await.unwrap_or_default();
    // Whatever stands between here and the provider, a proxy for example, mostly answers with a page.
    let page = |error: serde_json::Error| {
        let code = if error.is_data() { ErrorCode::OauthFailed } else { ErrorCode::Offline };
        Refusal::Broken(ApiError::with(code, format!("the token address answered {status} without a token")))
    };
    if status.is_success() {
        return serde_json::from_str(&body).map_err(page);
    }
    let No { error } = serde_json::from_str(&body).map_err(page)?;
    if BUSY.contains(&error.as_str()) {
        return Err(Refusal::Broken(ApiError::with(ErrorCode::Offline, error)));
    }
    Err(Refusal::No(plain(&error)))
}

/// An error word from outside, as far as it can go into a log.
pub(super) fn plain(word: &str) -> String {
    word.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(60).collect()
}

impl Company {
    /// Reading and sending mail.
    pub fn mail_scope(self) -> &'static str {
        match self {
            Company::Google => "https://mail.google.com/",
            Company::Microsoft => "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send",
        }
    }
}

/// Sending through Microsoft Graph instead of SMTP.
pub(super) const GRAPH_SCOPE: &str = "https://graph.microsoft.com/Mail.Send";

/// The provider is in trouble, and another try can work.
const BUSY: [&str; 3] = ["temporarily_unavailable", "server_error", "internal_failure"];

/// The refresh token is worth nothing any more. The last one is for one that came from another client ID.
const OVER: [&str; 5] = ["invalid_grant", "interaction_required", "login_required", "consent_required", "unauthorized_client"];

impl Accounts {
    /// A token that is good for the next minutes. The caller holds the lock around `tokens`, so that two
    /// connections of a mailbox never renew at the same time.
    pub(super) async fn token(&self, mailbox: &Mailbox, tokens: &mut Tokens, scope: &str) -> ApiResult<String> {
        match self.renew(mailbox, tokens, scope).await {
            Ok(token) => Ok(token),
            Err(Refusal::Broken(error)) => Err(error),
            Err(Refusal::No(word)) if OVER.contains(&word.as_str()) => Err(self.lost(&mailbox.account.id).await),
            Err(Refusal::No(word)) => Err(ApiError::with(ErrorCode::OauthFailed, word)),
        }
    }

    /// Like [`Accounts::token`], but a refusal says nothing about the mailbox.
    pub(super) async fn renew(&self, mailbox: &Mailbox, tokens: &mut Tokens, scope: &str) -> Result<String, Refusal> {
        if let Some(token) = tokens.get(scope).filter(|token| token.until > now() + SPARE) {
            return Ok(token.secret.clone());
        }
        let company = self.world.table.by_id(&mailbox.account.provider).and_then(|entry| entry.oauth);
        let company = company.ok_or_else(|| Refusal::Broken(ApiError::internal("this provider has no sign-in page")))?;
        let client = self.client(company).ok_or(Refusal::Broken(ErrorCode::OauthNotConfigured.into()))?;
        let key = oauth_key(&mailbox.account.id);
        let refresh = self.context.secrets.get(&key).await.map_err(Refusal::Broken)?;
        let refresh = refresh.ok_or_else(|| Refusal::No(OVER[0].into()))?;
        let mut form = vec![("grant_type", "refresh_token"), ("refresh_token", &refresh), ("client_id", &client.id)];
        form.extend(self.client_secret(company).map(|secret| ("client_secret", secret)));
        let wanted = format!("offline_access {scope}");
        if company == Company::Microsoft {
            // One token is good for one service there. Google gives out the same one for everything.
            form.push(("scope", &wanted));
        }
        let grant = ask(&self.world.authority(company).token, &form).await?;
        // Saved before the access token is used: the old refresh token may be worth nothing from now on.
        if let Some(next) = grant.refresh_token.as_ref().filter(|next| **next != refresh) {
            self.context.secrets.set(&key, next).await.map_err(Refusal::Broken)?;
        }
        tokens.insert(scope.to_owned(), grant.token());
        Ok(grant.access_token)
    }

    /// The saved sign-in is gone or worth nothing. Only the person can help.
    pub(super) async fn lost(&self, id: &str) -> ApiError {
        match self.set_state(&id.to_owned(), AccountState::SignInNeeded).await {
            Ok(()) => ApiError::with(ErrorCode::SignInFailed, "the saved sign-in is no longer good"),
            Err(error) => error,
        }
    }
}
