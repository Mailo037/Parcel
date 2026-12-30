//! Connected mailboxes: finding the servers, signing in, keeping the sign-in.
//!
//! Other features ask [`Accounts`] for a mailbox and its [`Access`] and never see where they are stored.
//!
//! - `providers.json` and `providers`: the providers that Parcel knows
//! - `discover`: the servers of all others, with `lookup` and `autoconfig`
//! - `connect`: trying a sign-in and saving it in `store`
//! - `oauth`: the sign-in page of a provider, with `loopback` and `tokens`

mod address;
mod autoconfig;
mod connect;
mod discover;
mod lookup;
mod loopback;
mod oauth;
mod providers;
mod store;
#[cfg(test)]
mod tests;
mod tokens;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use async_trait::async_trait;
use parcel_model::{
    Account, AccountId, AccountState, ApiError, ApiResult, DiscoverAccount, Discovery, ErrorCode, Event, OauthCancel, Provider,
    RemoveAccount, ServerSettings, SignInKind, UpdateAccount,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::watch;

use self::address::Address;
use self::discover::{Found, Lookup};
use self::oauth::{Authority, Flows};
use self::providers::{Company, Entry, OTHER, Quirk, Table};
use self::store::Mailbox;
use self::tokens::{Refusal, Tokens};
use super::{Feature, answer, read, unknown_method};
use crate::{Context, Platform};

pub struct Accounts {
    context: Context,
    world: World,
    /// For work that goes on after a call is answered.
    me: Weak<Accounts>,
    changes: watch::Sender<u64>,
    flows: Flows,
    /// One lock per mailbox around everything that touches its secrets, with its access tokens inside.
    gates: Mutex<HashMap<AccountId, Gate>>,
}

type Gate = Arc<tokio::sync::Mutex<Tokens>>;

/// What lies outside. Tests bring a small one of their own.
struct World {
    table: Table,
    lookup: Arc<dyn Lookup>,
    google: Authority,
    microsoft: Authority,
    flow_limit: Duration,
}

impl World {
    fn real(platform: Platform) -> Self {
        Self {
            table: Table::load(),
            lookup: Arc::new(lookup::Network::new(platform)),
            google: Authority::google(),
            microsoft: Authority::microsoft(),
            flow_limit: oauth::LIMIT,
        }
    }

    fn authority(&self, company: Company) -> &Authority {
        match company {
            Company::Google => &self.google,
            Company::Microsoft => &self.microsoft,
        }
    }
}

/// Everything that is needed to sign in to the servers of a mailbox right now.
#[derive(Clone)]
pub struct Access {
    pub account: Account,
    pub servers: ServerSettings,
    pub proof: Proof,
    /// SHA-256 fingerprint of a self-signed certificate that the person agreed to.
    pub trusted_certificate: Option<String>,
    /// The IMAP server refuses to open folders until it has got the command ID.
    pub needs_id: bool,
}

#[derive(Clone)]
pub enum Proof {
    Password(String),
    /// A fresh access token for XOAUTH2.
    Token(String),
}

impl Accounts {
    pub fn new(context: Context) -> Arc<Self> {
        let world = World::real(context.platform);
        Self::with(context, world)
    }

    fn with(context: Context, world: World) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            context,
            world,
            me: me.clone(),
            changes: watch::Sender::new(0),
            flows: Flows::default(),
            gates: Mutex::default(),
        })
    }

    pub async fn list(&self) -> ApiResult<Vec<Account>> {
        self.context.db.run(store::list).await
    }

    /// Servers and a working sign-in. Renews an expired token on the way.
    /// Used for IMAP by `mail` and for SMTP by the feature that sends mail.
    pub async fn access(&self, id: &AccountId) -> ApiResult<Access> {
        let (me, id) = (self.shared(), id.clone());
        // A renewal that is cut off could lose the only good refresh token.
        whole(async move {
            me.mailbox(&id).await?;
            let gate = me.gate(&id);
            let mut tokens = gate.lock().await;
            // Again, because the sign-in may have changed while waiting.
            let mailbox = me.mailbox(&id).await?;
            let entry = me.world.table.by_id(&mailbox.account.provider);
            let proof = if mailbox.oauth {
                let company = entry.and_then(|entry| entry.oauth).ok_or(ErrorCode::OauthNotConfigured)?;
                Proof::Token(me.token(&mailbox, &mut tokens, company.mail_scope()).await?)
            } else {
                match me.context.secrets.get(&password_key(&id)).await? {
                    Some(password) => Proof::Password(password),
                    None => return Err(me.lost(&id).await),
                }
            };
            Ok(Access {
                needs_id: entry.is_some_and(|entry| entry.has(Quirk::ImapId)),
                account: mailbox.account,
                servers: mailbox.servers,
                proof,
                trusted_certificate: mailbox.certificate,
            })
        })
        .await
    }

    /// A token for sending through Microsoft Graph, for Outlook mailboxes that the SMTP server refuses.
    /// Nothing when the mailbox has no sign-in at Microsoft, or when nobody agreed to this.
    pub async fn graph_token(&self, id: &AccountId) -> ApiResult<Option<String>> {
        let (me, id) = (self.shared(), id.clone());
        whole(async move {
            me.mailbox(&id).await?;
            let gate = me.gate(&id);
            let mut tokens = gate.lock().await;
            let mailbox = me.mailbox(&id).await?;
            let company = me.world.table.by_id(&mailbox.account.provider).and_then(|entry| entry.oauth);
            if !mailbox.oauth || company != Some(Company::Microsoft) {
                return Ok(None);
            }
            match me.renew(&mailbox, &mut tokens, tokens::GRAPH_SCOPE).await {
                Ok(token) => Ok(Some(token)),
                Err(Refusal::No(word)) => {
                    tracing::info!(%word, "no token for Microsoft Graph");
                    Ok(None)
                }
                Err(Refusal::Broken(error)) => Err(error),
            }
        })
        .await
    }

    /// Call this when a server refused a token from [`Accounts::access`]. The next one will be a new one.
    pub async fn forget_token(&self, id: &AccountId) {
        self.gate(id).lock().await.clear();
    }

    /// The mailboxes to keep in sync. The number grows whenever the servers or the sign-in of a mailbox
    /// change, so that a connection with the old ones can be closed and opened again.
    pub async fn connected(&self) -> ApiResult<Vec<(AccountId, u64)>> {
        self.context.db.run(store::versions).await
    }

    /// Wakes up when [`Accounts::connected`] has a new answer. Renaming a mailbox or a new state does not count.
    pub fn watch(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    /// How many unread mails are in the inbox. Kept here, because the interface shows it with the mailbox.
    pub async fn set_unread(&self, id: &AccountId, unread: u32) -> ApiResult<()> {
        let id = id.clone();
        if self.context.db.run(move |tx| store::set_unread(tx, &id, unread)).await? {
            self.context.emit(Event::AccountsChanged);
        }
        Ok(())
    }

    /// Reports how a mailbox is doing. The interface hears about it when something changed.
    pub async fn set_state(&self, id: &AccountId, state: AccountState) -> ApiResult<()> {
        let id = id.clone();
        if self.context.db.run(move |tx| store::set_state(tx, &id, &state)).await? {
            self.context.emit(Event::AccountsChanged);
        }
        Ok(())
    }

    fn providers(&self) -> Vec<Provider> {
        self.world.table.all().iter().map(|entry| entry.show(self.ways(entry))).collect()
    }

    /// The ways to sign in that work in this build and on this platform.
    fn ways(&self, entry: &Entry) -> Vec<SignInKind> {
        let works = |way: &SignInKind| match way {
            // Bridge runs beside Parcel or not at all.
            SignInKind::Bridge => self.context.platform != Platform::Phone,
            SignInKind::Oauth => entry.oauth.is_some_and(|company| self.client(company).is_some()),
            SignInKind::Password | SignInKind::AppPassword => true,
        };
        entry.sign_in.iter().copied().filter(works).collect()
    }

    async fn discover(&self, params: DiscoverAccount) -> ApiResult<Discovery> {
        let address = Address::parse(&params.address)?;
        let found = discover::discover(&self.world.table, &self.world.lookup, &address, discover::LIMIT).await;
        let password = vec![SignInKind::Password];
        Ok(match found {
            Some(Found::Known(entry)) => Discovery {
                provider: entry.id.clone(),
                servers: entry.servers(&address),
                unsure: false,
                sign_in: self.ways(&entry),
            },
            Some(Found::Servers { servers, unsure }) => {
                Discovery { provider: OTHER.into(), servers: Some(servers), unsure, sign_in: password }
            }
            None => Discovery { provider: OTHER.into(), servers: None, unsure: false, sign_in: password },
        })
    }

    async fn update(&self, mut change: UpdateAccount) -> ApiResult<Account> {
        // These end up in the header of a mail and in one line of the list.
        let tidy = |text: String| text.replace(char::is_control, " ").trim().chars().take(100).collect::<String>();
        change.name = change.name.map(tidy);
        change.sender_name = change.sender_name.map(tidy);
        if change.name.as_deref() == Some("") {
            return Err(ApiError::bad_request("a mailbox needs a name"));
        }
        let account = self.context.db.run(move |tx| store::update(tx, &change)).await?;
        let account = account.ok_or_else(|| ApiError::not_found("no such mailbox"))?;
        self.context.emit(Event::AccountsChanged);
        Ok(account)
    }

    async fn mailbox(&self, id: &str) -> ApiResult<Mailbox> {
        let id = id.to_owned();
        let found = self.context.db.run(move |tx| store::get(tx, &id)).await?;
        found.ok_or_else(|| ApiError::not_found("no such mailbox"))
    }

    fn gate(&self, id: &str) -> Gate {
        self.gates.lock().unwrap_or_else(PoisonError::into_inner).entry(id.into()).or_default().clone()
    }

    fn drop_gate(&self, id: &str) {
        self.gates.lock().unwrap_or_else(PoisonError::into_inner).remove(id);
    }

    fn shared(&self) -> Arc<Self> {
        self.me.upgrade().expect("is only made inside an Arc")
    }
}

#[async_trait]
impl Feature for Accounts {
    fn name(&self) -> &'static str {
        "accounts"
    }

    fn migrations(&self) -> &'static [&'static str] {
        store::MIGRATIONS
    }

    async fn call(&self, method: &str, params: Value) -> ApiResult<Value> {
        match method {
            "list" => answer(self.list().await?),
            "providers" => answer(self.providers()),
            "discover" => answer(self.discover(read(params)?).await?),
            "add" => answer(self.add(read_secret(params)?).await?),
            "sign_in" => answer(self.sign_in(read_secret(params)?).await?),
            "update" => answer(self.update(read(params)?).await?),
            "remove" => answer(self.remove(read::<RemoveAccount>(params)?.id).await?),
            "oauth_start" => answer(self.oauth_start(read(params)?).await?),
            "oauth_cancel" => {
                self.oauth_cancel(&read::<OauthCancel>(params)?.flow);
                answer(())
            }
            "oauth_answer" => answer(self.oauth_answer(read_secret(params)?)?),
            _ => Err(unknown_method(self.name(), method)),
        }
    }

    async fn start(&self) -> ApiResult<()> {
        self.context.db.run(store::forget_states).await
    }

    async fn stop(&self) {
        self.flows.stop();
    }
}

/// Reads parameters with a password or a code. The usual error would repeat a value of the wrong type.
fn read_secret<T: DeserializeOwned>(params: Value) -> ApiResult<T> {
    read(params).map_err(|_| ApiError::bad_request("the parameters do not fit"))
}

/// Does work to its end, also when nobody waits for it any more: a closed browser tab must not leave
/// half a mailbox behind.
async fn whole<T: Send + 'static>(work: impl Future<Output = ApiResult<T>> + Send + 'static) -> ApiResult<T> {
    tokio::spawn(work).await.map_err(ApiError::internal)?
}

fn password_key(id: &str) -> String {
    format!("account/{id}/password")
}

/// Holds the refresh token.
fn oauth_key(id: &str) -> String {
    format!("account/{id}/oauth")
}

fn random<const N: usize>() -> ApiResult<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(ApiError::internal)?;
    Ok(bytes)
}

fn new_id() -> ApiResult<String> {
    Ok(random::<16>()?.iter().map(|byte| format!("{byte:02x}")).collect())
}
