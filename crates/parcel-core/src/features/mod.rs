//! What Parcel can do. One folder per feature, one line per feature in [`all`].
//!
//! To add a feature: create `features/<name>/mod.rs`, implement [`Feature`], add it to [`all`]
//! and put its types into `parcel-model`. To remove one, delete the folder and the line.
//! Nothing else has to change.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use parcel_model::{ApiError, ApiResult};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{Context, FileContent};

pub mod accounts;
pub mod compose;
pub mod mail;
pub mod schedule;
pub mod updates;

/// The only place that knows all features. The order is the start order.
pub(crate) fn all(context: &Context) -> Vec<Arc<dyn Feature>> {
    let accounts = accounts::Accounts::new(context.clone());
    let mail = mail::MailFeature::new(context.clone(), accounts.clone());
    let desk = Arc::new(compose::desk::Office { accounts: accounts.clone(), mail: mail.clone() });
    let compose = compose::Compose::new(context.clone(), desk.clone());
    let schedule = schedule::Schedule::new(context.clone(), compose.clone(), desk);
    vec![accounts, mail, compose, schedule, updates::Updates::new(context.clone())]
}

#[async_trait]
pub trait Feature: Send + Sync {
    /// First half of every method name, for example `mail` in `mail.list`.
    fn name(&self) -> &'static str;

    /// SQL steps for its own tables. Only ever add to the end.
    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    /// Answers a call. `method` comes without the name of the feature.
    async fn call(&self, method: &str, params: Value) -> ApiResult<Value>;

    /// Starts background work. All tables of all features exist by now.
    async fn start(&self) -> ApiResult<()> {
        Ok(())
    }

    async fn stop(&self) {}

    /// The longest time that `stop` may take. A server that does not answer must not hold up the end of Parcel.
    fn farewell(&self) -> Duration {
        Duration::from_secs(4)
    }

    /// Does what waited while Parcel was closed, and returns when it is finished. A phone calls this
    /// from time to time when nobody has Parcel open.
    async fn catch_up(&self) -> ApiResult<()> {
        Ok(())
    }

    /// When this feature next has something to do even if Parcel is closed, in milliseconds since 1970.
    async fn wake_at(&self) -> ApiResult<Option<i64>> {
        Ok(None)
    }

    /// The content of a file in a mail, if this feature owns the mail.
    async fn file(&self, _mail: i64, _part: u32) -> ApiResult<Option<FileContent>> {
        Ok(None)
    }
}

/// Reads the parameters of a call.
pub fn read<T: DeserializeOwned>(params: Value) -> ApiResult<T> {
    serde_json::from_value(params).map_err(ApiError::bad_request)
}

/// Wraps the answer of a call.
pub fn answer<T: Serialize>(value: T) -> ApiResult<Value> {
    serde_json::to_value(value).map_err(ApiError::internal)
}

pub fn unknown_method(feature: &str, method: &str) -> ApiError {
    ApiError::not_found(format!("no such method: {feature}.{method}"))
}
