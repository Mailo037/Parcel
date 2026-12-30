//! Connected mailboxes: finding the servers, signing in, keeping the sign-in.
//!
//! Other features ask [`Accounts`] for a mailbox and its [`Access`] and never see where they are stored.

use std::sync::Arc;

use async_trait::async_trait;
use parcel_model::{Account, AccountId, AccountState, ApiError, ApiResult, ServerSettings};
use serde_json::Value;
use tokio::sync::watch;

use super::{Feature, answer, unknown_method};
use crate::Context;

pub struct Accounts {
    #[allow(dead_code)]
    context: Context,
    changes: watch::Sender<u64>,
}

/// Everything that is needed to sign in to the servers of a mailbox right now.
#[derive(Clone)]
pub struct Access {
    pub account: Account,
    pub servers: ServerSettings,
    pub proof: Proof,
    /// SHA-256 fingerprint of a self-signed certificate that the person agreed to.
    pub trusted_certificate: Option<String>,
}

#[derive(Clone)]
pub enum Proof {
    Password(String),
    /// A fresh access token for XOAUTH2.
    Token(String),
}

impl Accounts {
    pub fn new(context: Context) -> Arc<Self> {
        Arc::new(Self { context, changes: watch::Sender::new(0) })
    }

    pub async fn list(&self) -> ApiResult<Vec<Account>> {
        Ok(vec![])
    }

    /// Servers and a working sign-in. Renews an expired token on the way.
    /// Used for IMAP by `mail` and for SMTP by the feature that sends mail.
    pub async fn access(&self, id: &AccountId) -> ApiResult<Access> {
        Err(ApiError::not_found(format!("no such mailbox: {id}")))
    }

    /// The mailboxes to keep in sync. The number grows whenever the servers or the sign-in of a mailbox
    /// change, so that a connection with the old ones can be closed and opened again.
    pub async fn connected(&self) -> ApiResult<Vec<(AccountId, u64)>> {
        Ok(vec![])
    }

    /// Wakes up when [`Accounts::connected`] has a new answer. Renaming a mailbox or a new state does not count.
    pub fn watch(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    /// How many unread mails are in the inbox. Kept here, because the interface shows it with the mailbox.
    pub async fn set_unread(&self, _id: &AccountId, _unread: u32) -> ApiResult<()> {
        Ok(())
    }

    /// Reports how a mailbox is doing. The interface hears about it when something changed.
    pub async fn set_state(&self, _id: &AccountId, _state: AccountState) -> ApiResult<()> {
        Ok(())
    }
}

#[async_trait]
impl Feature for Accounts {
    fn name(&self) -> &'static str {
        "accounts"
    }

    async fn call(&self, method: &str, _params: Value) -> ApiResult<Value> {
        match method {
            "list" => answer(self.list().await?),
            _ => Err(unknown_method(self.name(), method)),
        }
    }
}
