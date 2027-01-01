use std::path::PathBuf;
use std::sync::Arc;

use futures_util::future::join_all;
use parcel_model::{ApiError, ApiResult, Call, Event};
use serde_json::Value;
use tokio::sync::broadcast;
use tokio::time::timeout;

use crate::features::{self, Feature};
use crate::{Db, SecretStore};

/// What the engine needs to know about the place where it runs.
pub struct Config {
    /// Folder for the database. It is created when it is missing.
    pub data_dir: PathBuf,
    pub secrets: Arc<dyn SecretStore>,
    pub platform: Platform,
    pub oauth: OauthClients,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Windows, macOS or Linux.
    Desktop,
    /// Android or iOS. Proton Mail Bridge cannot run here.
    Phone,
    /// The server behind the website.
    Server,
}

/// Client IDs for the sign-in pages of Google and Microsoft. Without them only passwords work.
#[derive(Debug, Clone, Default)]
pub struct OauthClients {
    pub google: Option<OauthClient>,
    pub microsoft: Option<OauthClient>,
    /// Address the sign-in page returns to. The website sets its own `https://…/oauth/callback`.
    /// Left out, the engine listens on this computer for the answer.
    pub redirect: Option<String>,
}

#[derive(Clone)]
pub struct OauthClient {
    pub id: String,
    /// Google hands one out for desktop apps too, but does not treat it as a secret there.
    pub secret: Option<String>,
}

impl std::fmt::Debug for OauthClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OauthClient").field("id", &self.id).finish_non_exhaustive()
    }
}

/// A file from a mail, ready to be saved.
#[derive(Debug, Clone)]
pub struct FileContent {
    pub name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

/// What every feature can use. Cheap to clone.
#[derive(Clone)]
pub struct Context {
    pub db: Db,
    pub secrets: Arc<dyn SecretStore>,
    pub platform: Platform,
    pub oauth: Arc<OauthClients>,
    /// The folder of the database, for files of features such as a downloaded update. None in tests of the mail.
    pub data_dir: Option<PathBuf>,
    events: broadcast::Sender<Event>,
}

impl Context {
    pub fn new(db: Db, secrets: Arc<dyn SecretStore>, platform: Platform, oauth: OauthClients) -> Self {
        Self { db, secrets, platform, oauth: Arc::new(oauth), data_dir: None, events: broadcast::channel(256).0 }
    }

    /// Tells the interface that something changed.
    pub fn emit(&self, event: Event) {
        // Nobody listening is fine.
        let _ = self.events.send(event);
    }

    pub fn events(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    /// For tests of a single feature. The database is empty and has no tables of any feature.
    #[cfg(test)]
    pub(crate) fn for_tests(platform: Platform, oauth: OauthClients) -> Self {
        Self {
            db: Db::in_memory().unwrap(),
            secrets: Arc::new(crate::MemorySecrets::default()),
            platform,
            oauth: Arc::new(oauth),
            data_dir: None,
            events: broadcast::channel(256).0,
        }
    }
}

/// The mail engine. Clone it freely, all clones are the same engine.
#[derive(Clone)]
pub struct Engine {
    context: Context,
    features: Arc<Vec<Arc<dyn Feature>>>,
}

impl Engine {
    /// Opens the database, brings it up to date and starts the background work of all features.
    pub async fn open(config: Config) -> ApiResult<Self> {
        tokio::fs::create_dir_all(&config.data_dir).await.map_err(ApiError::storage)?;
        let db = Db::open(&config.data_dir.join("parcel.db"))?;
        let mut context = Context::new(db, config.secrets, config.platform, config.oauth);
        context.data_dir = Some(config.data_dir);
        let features = features::all(&context);
        for feature in &features {
            context.db.migrate(feature.name(), feature.migrations())?;
        }
        for feature in &features {
            feature.start().await?;
        }
        Ok(Self { context, features: Arc::new(features) })
    }

    /// Answers one call from the interface. `mail.list` goes to the feature `mail` as `list`.
    pub async fn call(&self, call: Call) -> ApiResult<Value> {
        let (name, method) =
            call.method.split_once('.').ok_or_else(|| ApiError::bad_request(format!("no such method: {}", call.method)))?;
        let feature = self
            .features
            .iter()
            .find(|feature| feature.name() == name)
            .ok_or_else(|| ApiError::not_found(format!("no such feature: {name}")))?;
        // In a task of its own, so that it runs to its end even if nobody waits for the answer any more,
        // for example because the browser was closed right after "Send".
        let (feature, method, params) = (feature.clone(), method.to_owned(), call.params);
        let work = tokio::spawn(async move { feature.call(&method, params).await });
        let result = work.await.unwrap_or_else(|error| Err(ApiError::internal(error)));
        if let Err(error) = &result {
            tracing::warn!(method = %call.method, %error, "call failed");
        }
        result
    }

    /// The content of a file in a mail. It does not travel through [`Engine::call`], because it can be large.
    pub async fn file(&self, mail: i64, part: u32) -> ApiResult<FileContent> {
        for feature in self.features.iter() {
            if let Some(file) = feature.file(mail, part).await? {
                return Ok(file);
            }
        }
        Err(ApiError::not_found("no such file"))
    }

    pub fn events(&self) -> broadcast::Receiver<Event> {
        self.context.events()
    }

    /// Does what waited while Parcel was closed: looks for new mail, sends what is due.
    /// The features work side by side, so that a planned mail does not wait for a slow mailbox.
    /// The first error is returned, but only after everybody is done.
    pub async fn catch_up(&self) -> ApiResult<()> {
        join_all(self.features.iter().map(|feature| feature.catch_up())).await.into_iter().collect()
    }

    /// When the engine next has to run even if Parcel is closed, in milliseconds since 1970.
    pub async fn wake_at(&self) -> ApiResult<Option<i64>> {
        let mut next: Option<i64> = None;
        for feature in self.features.iter() {
            let time = feature.wake_at().await?;
            next = [next, time].into_iter().flatten().min();
        }
        Ok(next)
    }

    /// Stops the background work and closes connections. Call it before the process ends.
    pub async fn stop(&self) {
        // The other way round, because later features use the earlier ones until the end.
        for feature in self.features.iter().rev() {
            if timeout(feature.farewell(), feature.stop()).await.is_err() {
                tracing::warn!(feature = feature.name(), "it takes too long to end, the rest has to wait for the next start");
            }
        }
    }
}
