//! Received mail: sync with the servers, lists across all mailboxes, reading, moving, marking.

use std::sync::Arc;

use async_trait::async_trait;
use parcel_model::{AccountId, ApiError, ApiResult, FolderRole, Mail, MailId, MailPage, Person};
use serde_json::Value;

use super::accounts::Accounts;
use super::{Feature, answer, unknown_method};
use crate::{Context, FileContent};

pub mod content;

pub struct MailFeature {
    #[allow(dead_code)]
    context: Context,
    #[allow(dead_code)]
    accounts: Arc<Accounts>,
}

impl MailFeature {
    pub fn new(context: Context, accounts: Arc<Accounts>) -> Arc<Self> {
        Arc::new(Self { context, accounts })
    }

    /// An open mail. Loads its text from the provider when it is not here yet.
    pub async fn get(&self, id: MailId) -> ApiResult<Mail> {
        Err(ApiError::not_found(format!("no such mail: {id}")))
    }

    /// A file from a mail, for saving and forwarding.
    pub async fn file(&self, id: MailId, part: u32) -> ApiResult<FileContent> {
        Err(ApiError::not_found(format!("no such file: {id}/{part}")))
    }

    /// The Message-ID and the References of a mail, without angle brackets. For answers that stay in their thread.
    pub async fn message_ids(&self, id: MailId) -> ApiResult<(Option<String>, Vec<String>)> {
        Err(ApiError::not_found(format!("no such mail: {id}")))
    }

    /// Puts a finished message into drafts or sent mail. It shows at once and is uploaded in the background.
    /// `replaces` is an older version of a draft that goes away.
    pub async fn store(
        &self,
        _account: &AccountId,
        _folder: FolderRole,
        _raw: Vec<u8>,
        _replaces: Option<MailId>,
    ) -> ApiResult<MailId> {
        Err(ApiError::internal("not built yet"))
    }

    /// Notes that the person answered a mail, here and at the provider.
    pub async fn mark_answered(&self, _id: MailId) -> ApiResult<()> {
        Ok(())
    }

    /// People from received and sent mail whose name or address has a word that starts like this, most used first.
    pub async fn people(&self, _words: &str, _limit: u32) -> ApiResult<Vec<Person>> {
        Ok(vec![])
    }

    /// Whether somebody answered the mail with this Message-ID.
    pub async fn has_reply(&self, _message_id: &str) -> ApiResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl Feature for MailFeature {
    fn name(&self) -> &'static str {
        "mail"
    }

    async fn call(&self, method: &str, _params: Value) -> ApiResult<Value> {
        match method {
            "list" => answer(MailPage::default()),
            _ => Err(unknown_method(self.name(), method)),
        }
    }
}
