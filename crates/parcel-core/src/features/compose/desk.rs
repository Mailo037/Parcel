use std::sync::Arc;

use async_trait::async_trait;
use parcel_model::{Account, AccountId, ApiResult, FolderRole, Mail, MailId, Person};

use crate::FileContent;
use crate::features::accounts::{Access, Accounts};
use crate::features::mail::MailFeature;

/// What writing needs from the features around it. Tests put a pretended one here.
#[async_trait]
pub trait Desk: Send + Sync {
    async fn accounts(&self) -> ApiResult<Vec<Account>>;
    async fn access(&self, id: &AccountId) -> ApiResult<Access>;
    /// The server refused the token from [`Desk::access`]. The next one is a new one.
    async fn forget_token(&self, id: &AccountId);
    /// A token for sending through Microsoft Graph, if the mailbox has such a sign-in.
    async fn graph_token(&self, id: &AccountId) -> ApiResult<Option<String>>;
    async fn mail(&self, id: MailId) -> ApiResult<Mail>;
    async fn file(&self, id: MailId, part: u32) -> ApiResult<FileContent>;
    async fn message_ids(&self, id: MailId) -> ApiResult<(Option<String>, Vec<String>)>;
    async fn store(&self, account: &AccountId, folder: FolderRole, raw: Vec<u8>, replaces: Option<MailId>) -> ApiResult<MailId>;
    async fn erase(&self, id: MailId) -> ApiResult<()>;
    async fn mark_answered(&self, id: MailId) -> ApiResult<()>;
    async fn people(&self, words: &str, limit: u32) -> ApiResult<Vec<Person>>;
    async fn has_reply(&self, message_id: &str) -> ApiResult<bool>;
}

/// The real one.
pub struct Office {
    pub accounts: Arc<Accounts>,
    pub mail: Arc<MailFeature>,
}

#[async_trait]
impl Desk for Office {
    async fn accounts(&self) -> ApiResult<Vec<Account>> {
        self.accounts.list().await
    }
    async fn access(&self, id: &AccountId) -> ApiResult<Access> {
        self.accounts.access(id).await
    }
    async fn forget_token(&self, id: &AccountId) {
        self.accounts.forget_token(id).await;
    }
    async fn graph_token(&self, id: &AccountId) -> ApiResult<Option<String>> {
        self.accounts.graph_token(id).await
    }
    async fn mail(&self, id: MailId) -> ApiResult<Mail> {
        self.mail.get(id).await
    }
    async fn file(&self, id: MailId, part: u32) -> ApiResult<FileContent> {
        self.mail.file(id, part).await
    }
    async fn message_ids(&self, id: MailId) -> ApiResult<(Option<String>, Vec<String>)> {
        self.mail.message_ids(id).await
    }
    async fn store(&self, account: &AccountId, folder: FolderRole, raw: Vec<u8>, replaces: Option<MailId>) -> ApiResult<MailId> {
        self.mail.store(account, folder, raw, replaces).await
    }
    async fn erase(&self, id: MailId) -> ApiResult<()> {
        self.mail.erase(id).await
    }
    async fn mark_answered(&self, id: MailId) -> ApiResult<()> {
        self.mail.mark_answered(id).await
    }
    async fn people(&self, words: &str, limit: u32) -> ApiResult<Vec<Person>> {
        self.mail.people(words, limit).await
    }
    async fn has_reply(&self, message_id: &str) -> ApiResult<bool> {
        self.mail.has_reply(message_id).await
    }
}
