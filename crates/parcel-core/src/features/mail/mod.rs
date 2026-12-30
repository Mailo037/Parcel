//! Received mail: sync with the servers, lists across all mailboxes, reading, moving, marking.

use std::sync::Arc;

use async_trait::async_trait;
use parcel_model::{ApiResult, MailPage};
use serde_json::Value;

use super::accounts::Accounts;
use super::{Feature, answer, unknown_method};
use crate::Context;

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
