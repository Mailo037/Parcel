//! Trying a sign-in at the mail server and saving the one that works.

use std::time::Duration;

use parcel_model::{
    Account, AccountId, AddAccount, ApiError, ApiResult, Endpoint, ErrorCode, Event, Security, ServerSettings, SignInAgain,
    SignInKind,
};
use tokio::time::timeout;

use super::address::Address;
use super::providers::{Entry, Kind, OTHER, Quirk, UserName, set_smtp_user};
use super::store::{self, NewMailbox, SignIn};
use super::tokens::{Token, Tokens};
use super::{Accounts, Proof, new_id, oauth_key, password_key, whole};
use crate::net::{imap, tls};

const GOODBYE: Duration = Duration::from_secs(5);

/// Everything that is known before the first try.
pub(super) struct Attempt<'a> {
    pub entry: Option<&'a Entry>,
    pub servers: ServerSettings,
    /// User names to try, the most likely one first.
    pub names: Vec<String>,
    /// The user name for sending, when it does not follow the one for reading.
    pub smtp_user: Option<String>,
    pub certificate: Option<String>,
}

pub(super) enum Secret {
    Password(String),
    Tokens { refresh: String, scope: &'static str, access: Token },
}

/// Who a new mailbox belongs to.
pub(super) struct New {
    provider: String,
    name: String,
    mailbox: String,
    address: String,
}

impl New {
    pub fn of(entry: Option<&Entry>, address: &Address) -> Self {
        let own = entry.filter(|entry| entry.domains.contains(&address.domain));
        Self {
            provider: entry.map_or(OTHER, |entry| &entry.id).into(),
            name: own.map_or_else(|| address.domain_name(), |entry| entry.name.clone()),
            mailbox: address.mailbox(),
            address: address.full(),
        }
    }
}

impl Accounts {
    pub(super) async fn add(&self, params: AddAccount) -> ApiResult<Account> {
        let address = Address::parse(&params.address)?;
        let given = params.servers.map(tidy).transpose()?;
        let table = &self.world.table;
        let entry = match &given {
            // A tile can be the wrong one, the address is not.
            None => table.by_domain(&address.domain).or(table.by_id(&params.provider)),
            Some(given) => table.by_id(&params.provider).or(table.by_imap_host(&given.imap.host, Kind::OwnDomain)),
        };
        self.takes_password(entry)?;
        let password = tidy_password(entry, params.password)?;
        let key = address.mailbox();
        if self.context.db.run(move |tx| store::is_connected(tx, &key)).await? {
            return Err(ErrorCode::AlreadyConnected.into());
        }

        let usual = entry.map_or(UserName::FullThenLocal, |entry| entry.imap_user).of(&address);
        let typed = given.as_ref().map(|given| given.user_name.clone()).filter(|name| !name.is_empty());
        let smtp_user = match (&given, &typed) {
            (Some(given), _) if given.smtp_user_name.is_some() => given.smtp_user_name.clone(),
            // Somebody who types a user name of their own means it for both.
            (_, Some(name)) if !usual.contains(name) => None,
            // Left out, the name for sending is the one that turns out to work for reading.
            _ => entry.filter(|entry| entry.smtp_user != entry.imap_user).map(|entry| entry.smtp_user.of(&address).remove(0)),
        };
        let names = match typed {
            Some(name) if usual.contains(&name) => {
                let others = usual.into_iter().filter(|other| *other != name).collect::<Vec<_>>();
                std::iter::once(name.clone()).chain(others).collect()
            }
            Some(name) => vec![name],
            None => usual,
        };
        let servers = given.or_else(|| entry?.servers(&address)).ok_or(ErrorCode::ServerUnknown)?;
        let attempt = Attempt { entry, servers, names, smtp_user, certificate: params.trust_certificate };
        let (servers, certificate) = self.open(attempt, &Proof::Password(password.clone())).await?;

        let sign_in = SignIn { servers, certificate, oauth: false };
        self.save_new(New::of(entry, &address), sign_in, Secret::Password(password)).await
    }

    /// A new password for a mailbox that is connected already.
    pub(super) async fn sign_in(&self, params: SignInAgain) -> ApiResult<Account> {
        let mailbox = self.mailbox(&params.id).await?;
        let entry = self.world.table.by_id(&mailbox.account.provider);
        self.takes_password(entry)?;
        let password = tidy_password(entry, params.password)?;
        let attempt = Attempt {
            entry,
            names: vec![mailbox.servers.user_name.clone()],
            smtp_user: mailbox.servers.smtp_user_name.clone(),
            servers: mailbox.servers,
            certificate: params.trust_certificate.or(mailbox.certificate),
        };
        let (servers, certificate) = self.open(attempt, &Proof::Password(password.clone())).await?;
        let sign_in = SignIn { servers, certificate, oauth: false };
        self.save_again(params.id, sign_in, Secret::Password(password)).await
    }

    fn takes_password(&self, entry: Option<&Entry>) -> ApiResult<()> {
        let Some(entry) = entry else { return Ok(()) };
        if self.ways(entry).iter().any(|way| *way != SignInKind::Oauth) {
            return Ok(());
        }
        Err(match entry.oauth {
            Some(company) if self.client(company).is_none() => ErrorCode::OauthNotConfigured.into(),
            Some(_) => ApiError::bad_request("this provider only knows its own sign-in page"),
            None => ErrorCode::Unsupported.into(),
        })
    }

    /// Tries the user names one after the other and answers with the settings that worked.
    pub(super) async fn open(&self, attempt: Attempt<'_>, proof: &Proof) -> ApiResult<(ServerSettings, Option<String>)> {
        let Attempt { entry, mut servers, names, smtp_user, mut certificate } = attempt;
        let bridge = entry.is_some_and(Entry::is_bridge) && tls::is_this_computer(&servers.imap.host);
        // The certificates of a known provider are in order. Another one is somebody in between, whatever the person says.
        if !bridge && entry.and_then(|entry| entry.imap.as_ref()).is_some_and(|imap| *imap == servers.imap) {
            certificate = None;
        }
        let mut refused = None;
        for name in names {
            servers.user_name = name;
            let mut result = imap::sign_in(&servers, proof, certificate.as_deref()).await;
            if let Err(error) = &result
                && bridge
                && error.code == ErrorCode::CertificateUntrusted
            {
                // Bridge makes its own certificate, and nobody can step in between on the same computer.
                certificate = error.detail.clone();
                result = imap::sign_in(&servers, proof, certificate.as_deref()).await;
            }
            match result {
                Ok(mut session) => {
                    // Saying goodbye must not keep the person waiting.
                    tokio::spawn(async move { timeout(GOODBYE, session.logout()).await });
                    if let Some(name) = smtp_user {
                        set_smtp_user(&mut servers, name);
                    }
                    return Ok((servers, certificate));
                }
                Err(error) if error.code == ErrorCode::SignInFailed => _ = refused.get_or_insert(error),
                Err(error) if bridge && matches!(error.code, ErrorCode::ServerUnreachable | ErrorCode::Timeout) => {
                    return Err(ErrorCode::BridgeNotRunning.into());
                }
                Err(error) => return Err(error),
            }
        }
        Err(match refused {
            // Whoever connects a mailbox has just copied the password, but may not know about the switch.
            Some(error) if error.detail.as_deref() == Some(imap::OR_IMAP_IS_OFF) => ErrorCode::ImapDisabled.into(),
            error => error.unwrap_or_else(|| ErrorCode::SignInFailed.into()),
        })
    }

    pub(super) async fn save_new(&self, new: New, sign_in: SignIn, secret: Secret) -> ApiResult<Account> {
        let me = self.shared();
        whole(async move {
            let id = new_id()?;
            let gate = me.gate(&id);
            let mut tokens = gate.lock().await;
            me.keep(&id, secret, &mut tokens).await?;
            let New { provider, name, mailbox, address } = new;
            let row = NewMailbox { id: id.clone(), mailbox, address, name, provider, sign_in };
            let saved = me.context.db.run(move |tx| store::insert(tx, &row)).await;
            if !matches!(saved, Ok(Some(_))) {
                me.drop_gate(&id);
                me.forget(&id, &mut tokens).await?;
            }
            let account = saved?.ok_or(ErrorCode::AlreadyConnected)?;
            me.changed();
            Ok(account)
        })
        .await
    }

    pub(super) async fn save_again(&self, id: AccountId, sign_in: SignIn, secret: Secret) -> ApiResult<Account> {
        let me = self.shared();
        whole(async move {
            let gate = me.gate(&id);
            let mut tokens = gate.lock().await;
            // It may have been removed in the meantime.
            me.mailbox(&id).await?;
            tokens.clear();
            me.keep(&id, secret, &mut tokens).await?;
            let account = me.context.db.run(move |tx| store::set_sign_in(tx, &id, &sign_in)).await?;
            me.changed();
            account.ok_or_else(|| ApiError::not_found("no such mailbox"))
        })
        .await
    }

    pub(super) async fn remove(&self, id: AccountId) -> ApiResult<()> {
        let me = self.shared();
        whole(async move {
            let gate = me.gate(&id);
            // Waits for a renewal, which would put a secret back otherwise.
            let mut tokens = gate.lock().await;
            me.mailbox(&id).await?;
            me.forget(&id, &mut tokens).await?;
            let row = id.clone();
            me.context.db.run(move |tx| store::remove(tx, &row)).await?;
            me.drop_gate(&id);
            me.changed();
            Ok(())
        })
        .await
    }

    /// Saves one secret and deletes the one of the other kind.
    async fn keep(&self, id: &str, secret: Secret, tokens: &mut Tokens) -> ApiResult<()> {
        let secrets = &self.context.secrets;
        match secret {
            Secret::Password(password) => {
                secrets.set(&password_key(id), &password).await?;
                secrets.delete(&oauth_key(id)).await
            }
            Secret::Tokens { refresh, scope, access } => {
                secrets.set(&oauth_key(id), &refresh).await?;
                tokens.insert(scope.into(), access);
                secrets.delete(&password_key(id)).await
            }
        }
    }

    async fn forget(&self, id: &str, tokens: &mut Tokens) -> ApiResult<()> {
        tokens.clear();
        self.context.secrets.delete(&password_key(id)).await?;
        self.context.secrets.delete(&oauth_key(id)).await
    }

    /// The servers or the sign-in of a mailbox are different now, or a mailbox came or went.
    fn changed(&self) {
        self.changes.send_modify(|number| *number += 1);
        self.context.emit(Event::AccountsChanged);
    }
}

/// Checks servers that somebody typed.
fn tidy(mut servers: ServerSettings) -> ApiResult<ServerSettings> {
    let server = |server: &mut Endpoint| {
        server.host = server.host.trim().trim_end_matches('.').to_owned();
        if server.host.is_empty() || server.host.contains(|c: char| c.is_whitespace() || c.is_control()) || server.port == 0 {
            return Err(ApiError::bad_request("not a server"));
        }
        if server.security == Security::None && !tls::is_this_computer(&server.host) {
            return Err(ApiError::with(ErrorCode::TlsFailed, "a connection without encryption"));
        }
        Ok(())
    };
    server(&mut servers.imap)?;
    server(&mut servers.smtp)?;
    servers.user_name = servers.user_name.trim().to_owned();
    servers.smtp_user_name = servers.smtp_user_name.map(|name| name.trim().to_owned()).filter(|name| !name.is_empty());
    if servers.user_name.contains(char::is_control) || servers.smtp_user().contains(char::is_control) {
        return Err(ApiError::bad_request("not a user name"));
    }
    Ok(servers)
}

fn tidy_password(entry: Option<&Entry>, password: String) -> ApiResult<String> {
    if password.is_empty() || password.contains('\0') {
        return Err(ApiError::bad_request("not a password"));
    }
    if entry.is_some_and(|entry| entry.has(Quirk::SpacedAppPassword)) {
        let joined: String = password.split_whitespace().collect();
        if joined.len() == 16 && joined.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return Ok(joined);
        }
    }
    Ok(password)
}
