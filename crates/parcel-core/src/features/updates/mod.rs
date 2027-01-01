//! New versions of Parcel. Looks on GitHub for them, fetches the file for this device into the folder `updates`
//! beside the database and checks it, also whether it is signed, see [`signature`]. Installing it is up to the app around the engine, see `native/src/update.rs`.
//! The website comes with its server and only shows its version.
//!
//! GitHub only answers a few questions an hour, see [`github`]. Parcel asks by itself at most every twelve hours,
//! longer after failures, and a person who asks gets the last answer again when it is younger than a minute.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use async_trait::async_trait;
use parcel_model::{ApiError, ApiResult, ErrorCode, Event, Release, ReleaseNotes, SetAutoUpdate, UpdatePhase, Updates as State};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use self::github::{Answer, Asset, Found};
use self::store::Saved;
use super::{Feature, answer, read, unknown_method};
use crate::net::tls;
use crate::{Context, Platform};

mod github;
mod signature;
mod store;
#[cfg(test)]
mod tests;

/// The folder beside the database that holds a fetched version.
const FOLDER: &str = "updates";
/// Parcel looks by itself this often.
const EVERY: i64 = 12 * 60 * 60_000;
/// After questions without an answer it waits longer each time, in minutes. The last one repeats.
const PAUSES: [i64; 5] = [5, 15, 60, 180, 720];
/// A person who asks again within this time gets the last answer.
const FRESH: i64 = 60_000;
/// The first look after the start waits until the mail is fetched.
const SETTLE: Duration = if cfg!(test) { Duration::from_millis(10) } else { Duration::from_secs(30) };
/// The interface hears about a download at most this often.
const PROGRESS: Duration = Duration::from_millis(250);
/// No version of Parcel is larger. A larger file is not what it claims to be.
const LARGEST: u64 = 1 << 30;

/// Which file of a release this device installs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The installer of the Windows app.
    Windows {
        arm: bool,
    },
    /// The disk image of the macOS app.
    Mac,
    /// The AppImage for Linux. Packages (deb, rpm) belong to the system, which Parcel must not change.
    AppImage,
    Android,
    /// The IPA of the iOS app, for sideloading.
    Ios,
}

impl Target {
    /// None where Parcel cannot update itself: on the website, and on systems without a release.
    pub fn of(platform: Platform) -> Option<Self> {
        match platform {
            Platform::Desktop if cfg!(windows) => Some(Self::Windows { arm: cfg!(target_arch = "aarch64") }),
            Platform::Desktop if cfg!(target_os = "macos") => Some(Self::Mac),
            // Set by every AppImage for what runs inside it.
            Platform::Desktop if cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some() => Some(Self::AppImage),
            Platform::Phone if cfg!(target_os = "ios") => Some(Self::Ios),
            Platform::Phone => Some(Self::Android),
            _ => None,
        }
    }

    /// The name of the file in the folder `updates`.
    pub fn file(self) -> &'static str {
        match self {
            Self::Windows { .. } => "parcel-setup.exe",
            Self::Mac => "parcel.dmg",
            Self::AppImage => "parcel.AppImage",
            Self::Android => "parcel.apk",
            Self::Ios => "parcel.ipa",
        }
    }

    /// Tauri names the installer `Parcel_1.2.0_x64-setup.exe`. Android takes the file for its processor, or one for all.
    /// The others have one file each, and the one for macOS runs on both processors.
    fn pick(self, assets: &[Asset]) -> Option<&Asset> {
        let named = |end: &str| assets.iter().find(|asset| asset.name.to_ascii_lowercase().ends_with(end));
        match self {
            Self::Windows { arm: false } => named("_x64-setup.exe"),
            Self::Windows { arm: true } => named("_arm64-setup.exe"),
            Self::Mac => named("_universal.dmg"),
            Self::AppImage => named(if cfg!(target_arch = "aarch64") { "_aarch64.appimage" } else { "_amd64.appimage" }),
            Self::Android => {
                let own = if cfg!(target_arch = "x86_64") { "x86_64.apk" } else { "arm64.apk" };
                named(own).or_else(|| named("universal.apk")).or_else(|| named(".apk"))
            }
            Self::Ios => named(".ipa"),
        }
    }
}

/// The checked file of a new version, when there is one. The app around the engine installs it from here.
pub fn installer(data_dir: &Path, platform: Platform) -> Option<PathBuf> {
    let path = data_dir.join(FOLDER).join(Target::of(platform)?.file());
    path.is_file().then_some(path)
}

/// Where new versions come from. Tests put a server of their own here.
#[derive(Clone)]
pub struct Source {
    /// The latest releases in the API of GitHub, newest first.
    pub releases: String,
    /// The version that runs.
    pub version: String,
    pub target: Option<Target>,
    /// The public keys that a release may be signed with. Without any, the hash of GitHub has to be enough.
    pub keys: Vec<Vec<u8>>,
    /// Addresses that a download may come from, also after a redirect.
    pub allowed: fn(&reqwest::Url) -> bool,
}

impl Source {
    pub fn github(platform: Platform) -> Self {
        Self {
            releases: "https://api.github.com/repos/Mailo037/Parcel/releases?per_page=20".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            target: Target::of(platform),
            keys: signature::keys(),
            allowed: |url| {
                let host = url.host_str().unwrap_or_default();
                url.scheme() == "https" && (host == "github.com" || host.ends_with(".githubusercontent.com"))
            },
        }
    }
}

pub struct Updates {
    me: Weak<Self>,
    context: Context,
    source: Source,
    phase: Mutex<UpdatePhase>,
    /// One question or download at a time.
    busy: tokio::sync::Mutex<()>,
    wake: Notify,
    /// Looks by itself from time to time, once the interface asked for it.
    looking: Mutex<Option<JoinHandle<()>>>,
    fetching: Mutex<Vec<JoinHandle<()>>>,
}

impl Updates {
    pub fn new(context: Context) -> Arc<Self> {
        let source = Source::github(context.platform);
        Self::with(context, source)
    }

    pub fn with(context: Context, source: Source) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            context,
            source,
            phase: Mutex::new(UpdatePhase::Idle),
            busy: tokio::sync::Mutex::new(()),
            wake: Notify::new(),
            looking: Mutex::default(),
            fetching: Mutex::default(),
        })
    }

    fn folder(&self) -> Option<PathBuf> {
        Some(self.context.data_dir.as_ref()?.join(FOLDER))
    }

    fn target(&self) -> Option<Target> {
        self.source.target.filter(|_| self.context.data_dir.is_some())
    }

    fn tell(&self) {
        self.context.emit(Event::Feature { name: self.name().into(), data: json!({ "kind": "changed" }) });
    }

    fn set(&self, phase: UpdatePhase) {
        *self.phase.lock().unwrap() = phase;
        self.tell();
    }

    async fn load(&self) -> ApiResult<Saved> {
        self.context.db.run(store::load).await
    }

    async fn save(&self, saved: Saved) -> ApiResult<()> {
        self.context.db.run(move |tx| store::save(tx, &saved)).await
    }

    /// The newest release, when it is newer than the version that runs.
    fn newer<'a>(&self, saved: &'a Saved) -> Option<&'a Found> {
        saved.release.as_ref().filter(|found| is_newer(&found.version, &self.source.version))
    }

    async fn state(&self) -> ApiResult<State> {
        let saved = self.load().await?;
        let newer = self.newer(&saved);
        let mut phase = self.phase.lock().unwrap().clone();
        if phase == UpdatePhase::Idle && newer.is_some_and(|found| saved.ready.as_ref() == Some(&found.version)) {
            phase = UpdatePhase::Ready;
        }
        Ok(State {
            version: self.source.version.clone(),
            supported: self.target().is_some(),
            auto: saved.auto,
            newer: newer.map(|found| Release {
                version: found.version.clone(),
                notes: found.notes.clone(),
                published: found.published.clone(),
                size: found.file.as_ref().map_or(0, |file| file.size),
                earlier: found
                    .earlier
                    .iter()
                    .filter(|note| is_newer(&note.version, &self.source.version))
                    .map(|note| ReleaseNotes {
                        version: note.version.clone(),
                        notes: note.notes.clone(),
                        published: note.published.clone(),
                    })
                    .collect(),
            }),
            phase,
            checked_at: saved.checked_at,
            blocked_until: saved.blocked_until.filter(|until| *until > now()),
        })
    }

    /// Starts looking by itself, once. The interface asks for it, so that a run in the background of a phone
    /// does not fetch anything.
    async fn watch(&self) -> ApiResult<()> {
        if self.target().is_none() {
            return Ok(());
        }
        let mut looking = self.looking.lock().unwrap();
        if looking.as_ref().is_some_and(|task| !task.is_finished()) {
            return Ok(());
        }
        let Some(me) = self.me.upgrade() else { return Ok(()) };
        *looking = Some(tokio::spawn(async move {
            if let Err(error) = me.tidy().await {
                tracing::warn!(%error, "the folder of updates could not be tidied");
            }
            tokio::time::sleep(SETTLE).await;
            loop {
                let next = match me.load().await {
                    Ok(saved) => next_look(&saved),
                    Err(_) => now() + PAUSES[0] * 60_000,
                };
                let wait = Duration::from_millis((next - now()).max(0) as u64);
                tokio::select! {
                    () = tokio::time::sleep(wait) => {
                        if let Err(error) = me.check(false).await {
                            tracing::warn!(%error, "looking for a new version failed");
                        }
                    }
                    () = me.wake.notified() => {}
                }
            }
        }));
        Ok(())
    }

    /// Throws away a version that is installed by now, and a file that is not complete.
    async fn tidy(&self) -> ApiResult<()> {
        let (Some(folder), Some(target)) = (self.folder(), self.target()) else { return Ok(()) };
        let _busy = self.busy.lock().await;
        let mut saved = self.load().await?;
        let ready = saved.ready.clone().filter(|version| is_newer(version, &self.source.version));
        let whole = folder.join(target.file()).is_file();
        if ready.is_some() && whole {
            return Ok(());
        }
        empty(&folder).await?;
        if saved.ready.is_some() {
            saved.ready = None;
            self.save(saved).await?;
        }
        Ok(())
    }

    /// Asks GitHub for the newest release. `asked` is a person who wants to know now, otherwise only when it is due.
    async fn check(&self, asked: bool) -> ApiResult<()> {
        let Some(target) = self.target() else { return Err(ErrorCode::Unsupported.into()) };
        let Ok(_busy) = self.busy.try_lock() else { return Ok(()) };
        let mut saved = self.load().await?;
        let time = now();
        let waiting = saved.blocked_until.is_some_and(|until| until > time);
        let fresh = saved.last_try.is_some_and(|last| time - last < FRESH);
        if waiting || (asked && fresh) || (!asked && next_look(&saved) > time) {
            self.tell();
            return Ok(());
        }
        self.set(UpdatePhase::Checking);
        saved.last_try = Some(time);
        let client = tls::http()?;
        let version = self.source.version.clone();
        // What a version before signatures kept does not say where they are, so GitHub has to tell everything again.
        let old = saved.release.as_ref().and_then(|found| found.file.as_ref()).is_some_and(|file| file.name.is_empty());
        let asked_with = saved.tag.clone().filter(|_| !old);
        let answer =
            github::latest(&client, &self.source.releases, &version, asked_with.as_deref(), time, |assets| target.pick(assets))
                .await;
        let result = match answer {
            Ok((answer, limit)) => {
                match answer {
                    Answer::Same => {}
                    Answer::New { found, tag } => (saved.release, saved.tag) = (Some(*found), tag),
                    Answer::Nothing => (saved.release, saved.tag) = (None, None),
                }
                saved.checked_at = Some(time);
                saved.failures = 0;
                saved.blocked_until = limit.wait_until;
                Ok(())
            }
            Err(problem) => {
                saved.failures = saved.failures.saturating_add(1);
                saved.blocked_until = problem.limit.wait_until;
                Err(problem.error)
            }
        };
        let fetch = saved.auto
            && self.newer(&saved).is_some_and(|found| found.file.is_some() && saved.ready.as_ref() != Some(&found.version));
        self.save(saved).await?;
        drop(_busy);
        match result {
            Ok(()) => {
                self.set(UpdatePhase::Idle);
                if fetch {
                    self.fetch_later();
                }
                Ok(())
            }
            Err(error) => {
                self.set(UpdatePhase::Failed { error: error.clone() });
                Err(error)
            }
        }
    }

    fn fetch_later(&self) {
        let Some(me) = self.me.upgrade() else { return };
        let task = tokio::spawn(async move {
            if let Err(error) = me.download().await {
                tracing::warn!(%error, "the new version could not be fetched");
            }
        });
        let mut fetching = self.fetching.lock().unwrap();
        fetching.retain(|task| !task.is_finished());
        fetching.push(task);
    }

    /// Fetches the file of the newest release for this device and checks it.
    async fn download(&self) -> ApiResult<()> {
        let (Some(folder), Some(target)) = (self.folder(), self.target()) else { return Err(ErrorCode::Unsupported.into()) };
        // Waits for a question that is still on its way.
        let _busy = self.busy.lock().await;
        let mut saved = self.load().await?;
        let found = self.newer(&saved).cloned().ok_or_else(|| ApiError::not_found("no newer version"))?;
        let file = found
            .file
            .clone()
            .ok_or_else(|| ApiError::with(ErrorCode::Unsupported, "the release has no file for this device"))?;
        let path = folder.join(target.file());
        if saved.ready.as_ref() == Some(&found.version) && path.is_file() {
            self.set(UpdatePhase::Idle);
            return Ok(());
        }
        self.set(UpdatePhase::Downloading { done: 0, total: file.size });
        let result = self.fetch(&folder, &path, &file, &found.version).await;
        if let Err(error) = result {
            let _ = empty(&folder).await;
            self.set(UpdatePhase::Failed { error: error.clone() });
            return Err(error);
        }
        saved.ready = Some(found.version);
        self.save(saved).await?;
        self.set(UpdatePhase::Idle);
        Ok(())
    }

    async fn fetch(&self, folder: &Path, path: &Path, file: &github::File, version: &str) -> ApiResult<()> {
        let url = reqwest::Url::parse(&file.url).map_err(|error| ApiError::with(ErrorCode::DownloadDamaged, error))?;
        if !(self.source.allowed)(&url) || file.size == 0 || file.size > LARGEST {
            return Err(ApiError::with(ErrorCode::DownloadDamaged, "the file of the release looks wrong"));
        }
        empty(folder).await?;
        tokio::fs::create_dir_all(folder).await.map_err(ApiError::storage)?;
        let client = tls::http_download(self.source.allowed)?;
        // First the signature, so that nothing large is fetched for nothing.
        let signed = match self.source.keys.as_slice() {
            [] => None,
            keys => Some(self.signed_hash(&client, file, version, keys).await?),
        };
        let mut response = self.get(&client, url).await?;
        let part = path.with_extension("part");
        let mut out = tokio::fs::File::create(&part).await.map_err(ApiError::storage)?;
        let mut hash = Sha256::new();
        let mut done = 0u64;
        let mut told = tokio::time::Instant::now();
        while let Some(chunk) = response.chunk().await.map_err(|error| github::lost(&error))? {
            done += chunk.len() as u64;
            if done > file.size {
                return Err(ApiError::with(ErrorCode::DownloadDamaged, "the file is larger than GitHub said"));
            }
            hash.update(&chunk);
            out.write_all(&chunk).await.map_err(ApiError::storage)?;
            if told.elapsed() >= PROGRESS {
                told = tokio::time::Instant::now();
                self.set(UpdatePhase::Downloading { done, total: file.size });
            }
        }
        if done != file.size {
            return Err(ApiError::with(ErrorCode::DownloadDamaged, format!("{done} of {} bytes", file.size)));
        }
        let sum: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
        if file.sha256.as_ref().is_some_and(|wanted| *wanted != sum) {
            return Err(ApiError::with(ErrorCode::DownloadDamaged, "the checksum is not the one of GitHub"));
        }
        if signed.is_some_and(|wanted| wanted != sum) {
            return Err(ApiError::with(ErrorCode::DownloadDamaged, "the checksum is not the signed one"));
        }
        out.sync_all().await.map_err(ApiError::storage)?;
        drop(out);
        tokio::fs::rename(&part, path).await.map_err(ApiError::storage)
    }

    async fn get(&self, client: &reqwest::Client, url: reqwest::Url) -> ApiResult<reqwest::Response> {
        let user_agent = format!("Parcel/{}", self.source.version);
        let response =
            client.get(url).header(reqwest::header::USER_AGENT, user_agent).send().await.map_err(|error| github::lost(&error))?;
        match response.status() {
            status if status.is_success() => Ok(response),
            status @ (reqwest::StatusCode::TOO_MANY_REQUESTS | reqwest::StatusCode::FORBIDDEN) => {
                Err(ApiError::with(ErrorCode::RateLimited, status))
            }
            status => Err(ApiError::internal(format!("the download answered {status}"))),
        }
    }

    /// The hash that the file must have, from the signed list of its release.
    async fn signed_hash(
        &self,
        client: &reqwest::Client,
        file: &github::File,
        version: &str,
        keys: &[Vec<u8>],
    ) -> ApiResult<String> {
        let bad = |detail: &str| ApiError::with(ErrorCode::DownloadDamaged, detail);
        let url = file.hashes.as_deref().ok_or_else(|| bad("the release is not signed"))?;
        let url = reqwest::Url::parse(url).map_err(|error| ApiError::with(ErrorCode::DownloadDamaged, error))?;
        if !(self.source.allowed)(&url) {
            return Err(bad("the hashes of the release lie somewhere else"));
        }
        let mut response = self.get(client, url).await?;
        let mut list = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|error| github::lost(&error))? {
            list.extend_from_slice(&chunk);
            if list.len() > signature::LARGEST {
                return Err(bad("the list of hashes is too large"));
            }
        }
        let list = String::from_utf8(list).map_err(|_| bad("the list of hashes is no text"))?;
        signature::hash(&list, keys, version, &file.name).map_err(bad)
    }

    async fn auto(&self, set: SetAutoUpdate) -> ApiResult<()> {
        let mut saved = self.load().await?;
        saved.auto = set.on;
        let fetch = set.on
            && self.newer(&saved).is_some_and(|found| found.file.is_some() && saved.ready.as_ref() != Some(&found.version));
        self.save(saved).await?;
        if fetch && self.target().is_some() {
            self.fetch_later();
        }
        self.wake.notify_one();
        Ok(())
    }
}

#[async_trait]
impl Feature for Updates {
    fn name(&self) -> &'static str {
        "updates"
    }

    fn migrations(&self) -> &'static [&'static str] {
        store::MIGRATIONS
    }

    async fn call(&self, method: &str, params: Value) -> ApiResult<Value> {
        match method {
            "state" => {}
            "watch" => self.watch().await?,
            // The answer tells what went wrong, so the error itself is not needed.
            "check" => {
                let _ = self.check(true).await;
            }
            "download" => {
                if self.target().is_none() {
                    return Err(ErrorCode::Unsupported.into());
                }
                self.newer(&self.load().await?).ok_or_else(|| ApiError::not_found("no newer version"))?;
                self.fetch_later();
            }
            "auto" => self.auto(read(params)?).await?,
            _ => return Err(unknown_method(self.name(), method)),
        }
        answer(self.state().await?)
    }

    async fn stop(&self) {
        if let Some(task) = self.looking.lock().unwrap().take() {
            task.abort();
        }
        for task in self.fetching.lock().unwrap().drain(..) {
            task.abort();
        }
    }
}

/// When Parcel looks by itself next.
fn next_look(saved: &Saved) -> i64 {
    let after = match (saved.failures, saved.checked_at, saved.last_try) {
        (0, Some(checked), _) => checked + EVERY,
        (0, None, _) => 0,
        (failures, _, last) => {
            let pause = PAUSES[(failures as usize - 1).min(PAUSES.len() - 1)];
            last.unwrap_or(0) + pause * 60_000
        }
    };
    after.max(saved.blocked_until.unwrap_or(0))
}

/// Whether `candidate` is a later version than `current`. `1.10.0` is later than `1.9.2`, and a version with a
/// dash, such as `2.0.0-beta`, is not offered.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    /// The numbers, and whether it is a test version. What follows `+` only describes the build.
    fn parts(version: &str) -> Option<(Vec<u64>, bool)> {
        let version = version.trim().trim_start_matches('v');
        let version = version.split_once('+').map_or(version, |(version, _)| version);
        let (core, early) = version.split_once('-').map_or((version, false), |(core, _)| (core, true));
        let numbers: Option<Vec<u64>> = core.split('.').map(|part| part.parse().ok()).collect();
        Some((numbers?, early))
    }
    let (Some((mut new, early)), Some((mut old, old_early))) = (parts(candidate), parts(current)) else { return false };
    if early {
        return false;
    }
    let length = new.len().max(old.len());
    new.resize(length, 0);
    old.resize(length, 0);
    new > old || (new == old && old_early)
}

async fn empty(folder: &Path) -> ApiResult<()> {
    match tokio::fs::remove_dir_all(folder).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(ApiError::storage(error)),
    }
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_millis() as i64)
}
