//! The login of the website: one password for the whole server.
//!
//! It has its own small database beside the mail, and the engine knows nothing about it. Tokens and the
//! setup code are stored as hashes only, the password as argon2id.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use argon2::password_hash::phc::PasswordHash;
use argon2::{Algorithm, Argon2, Params, PasswordHasher, PasswordVerifier, Version};
use parcel_core::Db;
use parcel_core::model::{ApiError, ApiResult, LoginAnswer, LoginStatus};
use rusqlite::OptionalExtension;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::sync::{Semaphore, watch};
use zeroize::Zeroizing;

mod tries;

pub use tries::Sender;
use tries::Tries;

/// Name of the database in the data folder.
pub const FILE: &str = "login.db";
pub const SHORTEST_PASSWORD: usize = 10;
/// A session ends after this many seconds without use.
pub const SESSION_TIME: i64 = 30 * DAY;
/// A browser that was logged in is remembered this long, only to tell it from strangers.
pub const KNOWN_TIME: i64 = 365 * DAY;
const DAY: i64 = 24 * 60 * 60;
/// How often the use of a session is written down.
const RENEW_AFTER: i64 = 60 * 60;

const MIGRATIONS: &[&str] = &["
    CREATE TABLE login_owner (id INTEGER PRIMARY KEY CHECK (id = 1), password TEXT, code BLOB) STRICT;
    INSERT INTO login_owner (id) VALUES (1);
    CREATE TABLE login_sessions (token BLOB PRIMARY KEY, seen INTEGER NOT NULL) STRICT;
    CREATE TABLE login_known (token BLOB PRIMARY KEY, seen INTEGER NOT NULL) STRICT;
"];

type Hash = [u8; 32];

pub struct Login {
    db: Db,
    tries: Mutex<Tries>,
    /// Checking a password needs much memory on purpose. One at a time, so that strangers cannot use it all up.
    turn: Arc<Semaphore>,
    ended: watch::Sender<()>,
}

/// The secrets of a browser that just logged in. They go into its cookies and are not kept here.
pub struct Pass {
    pub session: String,
    pub known: String,
}

/// A session that is valid.
#[derive(Clone)]
pub struct Session {
    token: Hash,
    /// It is in use again after a while, so its cookie needs a new end too.
    pub renewed: bool,
}

impl Login {
    /// Opens the database in this folder, or makes a new one.
    pub fn open(folder: &Path) -> ApiResult<Self> {
        let db = Db::open(&folder.join(FILE))?;
        db.migrate("login", MIGRATIONS)?;
        Ok(Self { db, tries: Mutex::default(), turn: Arc::new(Semaphore::new(1)), ended: watch::Sender::new(()) })
    }

    /// A new code for the first password, or nothing when there is a password. An older code stops working.
    pub async fn new_code(&self) -> ApiResult<Option<String>> {
        let code = random_code()?;
        let stored = hash(&code);
        let changed =
            self.db.run(move |tx| tx.execute("UPDATE login_owner SET code = ?1 WHERE password IS NULL", [stored])).await?;
        Ok((changed > 0).then_some(code))
    }

    /// Forgets the password and every browser. Returns the code for a new password.
    pub async fn reset(&self) -> ApiResult<String> {
        self.db
            .run(|tx| {
                tx.execute_batch("UPDATE login_owner SET password = NULL; DELETE FROM login_sessions; DELETE FROM login_known;")
            })
            .await?;
        self.ended.send_replace(());
        self.new_code().await?.ok_or_else(|| ApiError::storage("the password was set again at the same moment"))
    }

    /// With whether the cookie of the session has to be sent again, as in [`Session::renewed`].
    pub async fn status(&self, session: Option<&str>) -> ApiResult<(LoginStatus, bool)> {
        if self.owner().await?.0.is_none() {
            return Ok((LoginStatus::Setup, false));
        }
        Ok(match self.session(session).await? {
            Some(session) => (LoginStatus::Open, session.renewed),
            None => (LoginStatus::Closed, false),
        })
    }

    /// Sets the first password.
    pub async fn setup(&self, sender: &Sender, code: &str, password: String) -> ApiResult<(LoginAnswer, Option<Pass>)> {
        long_enough(&password)?;
        let (None, Some(wanted)) = self.owner().await? else {
            return Err(ApiError::bad_request("there is a password already"));
        };
        if let Err(wait) = self.begin(sender) {
            return Ok((LoginAnswer::TooEarly { wait }, None));
        }
        let code: String = code.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_uppercase();
        if !bool::from(hash(&code).ct_eq(&wanted)) {
            return Ok((self.wrong(sender), None));
        }
        let password = self.hash_password(password).await?;
        let changed = self
            .db
            .run(move |tx| {
                let set = "UPDATE login_owner SET password = ?1, code = NULL WHERE password IS NULL AND code = ?2";
                tx.execute(set, (password, wanted))
            })
            .await?;
        if changed == 0 {
            return Err(ApiError::bad_request("there is a password already"));
        }
        self.right(sender);
        Ok((LoginAnswer::Done, Some(self.let_in(sender).await?)))
    }

    pub async fn enter(&self, sender: &Sender, password: String) -> ApiResult<(LoginAnswer, Option<Pass>)> {
        let answer = self.check(sender, password).await?;
        let pass = if answer == LoginAnswer::Done { Some(self.let_in(sender).await?) } else { None };
        Ok((answer, pass))
    }

    /// Sets another password. Every other browser is logged out.
    pub async fn change(&self, session: &Session, old: String, new: String) -> ApiResult<LoginAnswer> {
        long_enough(&new)?;
        let answer = self.check(&Sender::Known(session.token), old).await?;
        if answer == LoginAnswer::Done {
            let password = self.hash_password(new).await?;
            let token = session.token;
            self.db
                .run(move |tx| {
                    tx.execute("UPDATE login_owner SET password = ?1", [password])?;
                    tx.execute("DELETE FROM login_sessions WHERE token <> ?1", [token])
                })
                .await?;
            self.ended.send_replace(());
        }
        Ok(answer)
    }

    pub async fn leave(&self, session: &str) -> ApiResult<()> {
        let token = hash(session);
        self.db.run(move |tx| tx.execute("DELETE FROM login_sessions WHERE token = ?1", [token])).await?;
        self.ended.send_replace(());
        Ok(())
    }

    /// Ends every session, this one too.
    pub async fn leave_everywhere(&self) -> ApiResult<()> {
        self.db.run(|tx| tx.execute("DELETE FROM login_sessions", [])).await?;
        self.ended.send_replace(());
        Ok(())
    }

    /// Finds the session of a cookie and notes that it is in use.
    pub async fn session(&self, cookie: Option<&str>) -> ApiResult<Option<Session>> {
        let Some(token) = cookie.map(hash) else { return Ok(None) };
        let now = now();
        self.db
            .run(move |tx| {
                let find = "SELECT seen FROM login_sessions WHERE token = ?1 AND seen > ?2";
                let seen: Option<i64> = tx.query_row(find, (token, now - SESSION_TIME), |row| row.get(0)).optional()?;
                let Some(seen) = seen else { return Ok(None) };
                let renewed = now - seen > RENEW_AFTER;
                if renewed {
                    tx.execute("UPDATE login_sessions SET seen = ?2 WHERE token = ?1", (token, now))?;
                }
                Ok(Some(Session { token, renewed }))
            })
            .await
    }

    /// Whether a session that was found before still is one. Does not count as use.
    pub async fn lasts(&self, session: &Session) -> bool {
        let (token, oldest) = (session.token, now() - SESSION_TIME);
        let find = "SELECT 1 FROM login_sessions WHERE token = ?1 AND seen > ?2";
        self.db.run(move |tx| tx.query_row(find, (token, oldest), |_| Ok(())).optional()).await.is_ok_and(|row| row.is_some())
    }

    /// Wakes up whenever a session may have ended.
    pub fn watch(&self) -> watch::Receiver<()> {
        self.ended.subscribe()
    }

    /// Whether this cookie belongs to a browser that was logged in before.
    pub async fn known(&self, cookie: Option<&str>) -> ApiResult<Option<Sender>> {
        let Some(token) = cookie.map(hash) else { return Ok(None) };
        let find = "SELECT 1 FROM login_known WHERE token = ?1 AND seen > ?2";
        let row = self.db.run(move |tx| tx.query_row(find, (token, now() - KNOWN_TIME), |_| Ok(())).optional()).await?;
        Ok(row.map(|()| Sender::Known(token)))
    }

    /// The hash of the password and the hash of the setup code.
    async fn owner(&self) -> ApiResult<(Option<String>, Option<Hash>)> {
        self.db.run(|tx| tx.query_row("SELECT password, code FROM login_owner", [], |row| Ok((row.get(0)?, row.get(1)?)))).await
    }

    async fn check(&self, sender: &Sender, password: String) -> ApiResult<LoginAnswer> {
        let (Some(wanted), _) = self.owner().await? else {
            return Err(ApiError::bad_request("there is no password yet"));
        };
        if let Err(wait) = self.begin(sender) {
            return Ok(LoginAnswer::TooEarly { wait });
        }
        let password = Zeroizing::new(password);
        let fits = self
            .slowly(move || {
                let wanted = PasswordHash::new(&wanted).map_err(ApiError::storage)?;
                Ok(argon2().verify_password(password.as_bytes(), &wanted).is_ok())
            })
            .await?;
        if !fits {
            return Ok(self.wrong(sender));
        }
        self.right(sender);
        Ok(LoginAnswer::Done)
    }

    /// Starts a session. A browser that logs in again gets new tokens for the old ones.
    async fn let_in(&self, sender: &Sender) -> ApiResult<Pass> {
        let pass = Pass { session: random_token()?, known: random_token()? };
        let (session, known, now) = (hash(&pass.session), hash(&pass.known), now());
        let old = if let Sender::Known(token) = sender { Some(*token) } else { None };
        self.db
            .run(move |tx| {
                tx.execute("DELETE FROM login_sessions WHERE seen <= ?1", [now - SESSION_TIME])?;
                tx.execute("DELETE FROM login_known WHERE seen <= ?1 OR token = ?2", (now - KNOWN_TIME, old))?;
                tx.execute("INSERT INTO login_sessions (token, seen) VALUES (?1, ?2)", (session, now))?;
                tx.execute("INSERT INTO login_known (token, seen) VALUES (?1, ?2)", (known, now))
            })
            .await?;
        Ok(pass)
    }

    async fn hash_password(&self, password: String) -> ApiResult<String> {
        let password = Zeroizing::new(password);
        self.slowly(move || argon2().hash_password(password.as_bytes()).map(|hash| hash.to_string()).map_err(ApiError::internal))
            .await
    }

    /// Runs `work` away from the async threads, one after the other.
    async fn slowly<T: Send + 'static>(&self, work: impl FnOnce() -> ApiResult<T> + Send + 'static) -> ApiResult<T> {
        let turn = self.turn.clone().acquire_owned().await.map_err(ApiError::internal)?;
        tokio::task::spawn_blocking(move || {
            let _turn = turn;
            work()
        })
        .await
        .map_err(ApiError::internal)?
    }

    fn tries(&self) -> std::sync::MutexGuard<'_, Tries> {
        self.tries.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn begin(&self, sender: &Sender) -> Result<(), u32> {
        self.tries().begin(sender, Instant::now()).map_err(seconds)
    }

    fn wrong(&self, sender: &Sender) -> LoginAnswer {
        LoginAnswer::Wrong { wait: seconds(self.tries().wrong(sender, Instant::now())) }
    }

    fn right(&self, sender: &Sender) {
        self.tries().right(sender);
    }
}

/// argon2id with 64 MiB and 3 rounds, the second choice of RFC 9106. The settings are stored with each
/// hash, so other ones only count for new passwords.
fn argon2() -> Argon2<'static> {
    let params = Params::new(64 * 1024, 3, 1, None).expect("the settings are in range");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

fn long_enough(password: &str) -> ApiResult<()> {
    if password.chars().count() < SHORTEST_PASSWORD {
        return Err(ApiError::bad_request("the password is too short"));
    }
    Ok(())
}

/// Tokens and codes are random, so a fast hash is enough. Looking one up by its hash gives nothing away
/// through the time it takes.
fn hash(secret: &str) -> Hash {
    Sha256::digest(secret.as_bytes()).into()
}

fn random_token() -> ApiResult<String> {
    let mut bytes = Zeroizing::new([0u8; 32]);
    getrandom::fill(bytes.as_mut()).map_err(ApiError::internal)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// 60 random bits as 12 characters that are hard to mix up.
fn random_code() -> ApiResult<String> {
    const LETTERS: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes).map_err(ApiError::internal)?;
    Ok(bytes.iter().map(|byte| char::from(LETTERS[usize::from(byte % 32)])).collect())
}

/// The code as it is shown: `K7QF-2M9X-PR4T`.
pub fn readable(code: &str) -> String {
    code.as_bytes().chunks(4).map(String::from_utf8_lossy).collect::<Vec<_>>().join("-")
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64)
}

/// Whole seconds, rounded up, so that nobody comes a moment too early.
fn seconds(wait: Duration) -> u32 {
    wait.as_millis().div_ceil(1000) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &str = "ten letters";

    fn stranger() -> Sender {
        Sender::stranger([203, 0, 113, 5].into())
    }

    async fn with_password(folder: &Path) -> (Login, Pass) {
        let login = Login::open(folder).unwrap();
        let code = login.new_code().await.unwrap().unwrap();
        let (_, pass) = login.setup(&stranger(), &readable(&code).to_lowercase(), PASSWORD.into()).await.unwrap();
        (login, pass.unwrap())
    }

    #[tokio::test]
    async fn the_code_works_once_and_only_the_newest() {
        let dir = tempfile::tempdir().unwrap();
        let login = Login::open(dir.path()).unwrap();
        let old = login.new_code().await.unwrap().unwrap();
        let code = login.new_code().await.unwrap().unwrap();
        assert!(login.status(None).await.unwrap().0 == LoginStatus::Setup);
        assert!(login.setup(&stranger(), &code, "too short".into()).await.is_err());
        assert!(matches!(login.setup(&stranger(), &old, PASSWORD.into()).await.unwrap(), (LoginAnswer::Wrong { .. }, None)));
        assert!(login.enter(&stranger(), PASSWORD.into()).await.is_err(), "no password yet");
        assert!(login.setup(&stranger(), &code, PASSWORD.into()).await.unwrap().0 == LoginAnswer::Done);
        assert!(login.setup(&stranger(), &code, PASSWORD.into()).await.is_err());
        assert_eq!(login.new_code().await.unwrap(), None);
    }

    #[tokio::test]
    async fn nothing_secret_is_stored() {
        let dir = tempfile::tempdir().unwrap();
        let (login, pass) = with_password(dir.path()).await;
        let (password, code) = login.owner().await.unwrap();
        assert!(password.unwrap().starts_with("$argon2id$v=19$m=65536,t=3,p=1$"));
        assert_eq!(code, None);
        drop(login);
        for entry in std::fs::read_dir(dir.path()).unwrap() {
            let bytes = std::fs::read(entry.unwrap().path()).unwrap();
            for secret in [PASSWORD, &pass.session, &pass.known] {
                assert!(!bytes.windows(secret.len()).any(|part| part == secret.as_bytes()));
            }
        }
    }

    #[tokio::test]
    async fn sessions_slide_and_end() {
        let dir = tempfile::tempdir().unwrap();
        let (login, pass) = with_password(dir.path()).await;
        let seen = |time: i64| login.db.run(move |tx| tx.execute("UPDATE login_sessions SET seen = ?1", [time]));
        let session = login.session(Some(&pass.session)).await.unwrap().unwrap();
        assert!(!session.renewed);

        seen(now() - SESSION_TIME + 60).await.unwrap();
        assert!(login.session(Some(&pass.session)).await.unwrap().unwrap().renewed);
        assert!(!login.session(Some(&pass.session)).await.unwrap().unwrap().renewed, "used a moment ago");
        seen(now() - SESSION_TIME + 60).await.unwrap();
        assert!(login.status(Some(&pass.session)).await.unwrap() == (LoginStatus::Open, true), "the cookie lasts longer too");

        seen(now() - SESSION_TIME).await.unwrap();
        assert!(!login.lasts(&session).await);
        assert!(login.session(Some(&pass.session)).await.unwrap().is_none());
        assert!(login.session(Some("made up")).await.unwrap().is_none());
        assert!(login.session(None).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn another_password_ends_the_other_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let (login, here) = with_password(dir.path()).await;
        let (_, there) = login.enter(&stranger(), PASSWORD.into()).await.unwrap();
        let (here, there) = (here.session, there.unwrap().session);
        let session = login.session(Some(&here)).await.unwrap().unwrap();

        assert!(matches!(
            login.change(&session, "wrong password".into(), "0123456789".into()).await.unwrap(),
            LoginAnswer::Wrong { .. }
        ));
        assert!(login.change(&session, PASSWORD.into(), "short".into()).await.is_err());
        assert!(login.status(Some(&there)).await.unwrap().0 == LoginStatus::Open);
        assert!(login.change(&session, PASSWORD.into(), "0123456789".into()).await.unwrap() == LoginAnswer::Done);
        assert!(login.status(Some(&here)).await.unwrap().0 == LoginStatus::Open);
        assert!(login.status(Some(&there)).await.unwrap().0 == LoginStatus::Closed);
        assert!(matches!(login.enter(&stranger(), PASSWORD.into()).await.unwrap().0, LoginAnswer::Wrong { .. }));
        assert!(login.enter(&stranger(), "0123456789".into()).await.unwrap().0 == LoginAnswer::Done);
    }

    #[tokio::test]
    async fn strangers_cannot_make_a_known_browser_wait() {
        let dir = tempfile::tempdir().unwrap();
        let (login, pass) = with_password(dir.path()).await;
        for _ in 0..3 {
            assert!(matches!(login.enter(&stranger(), "guess".into()).await.unwrap().0, LoginAnswer::Wrong { .. }));
        }
        assert!(matches!(login.enter(&stranger(), PASSWORD.into()).await.unwrap().0, LoginAnswer::TooEarly { wait: 1..=5 }));
        assert!(login.known(Some("made up")).await.unwrap().is_none());
        let owner = login.known(Some(&pass.known)).await.unwrap().unwrap();
        let (answer, again) = login.enter(&owner, PASSWORD.into()).await.unwrap();
        assert!(answer == LoginAnswer::Done);
        assert!(login.known(Some(&pass.known)).await.unwrap().is_none(), "the old token was replaced");
        assert!(login.known(Some(&again.unwrap().known)).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn a_reset_forgets_everything() {
        let dir = tempfile::tempdir().unwrap();
        let (login, pass) = with_password(dir.path()).await;
        // The command runs as a program of its own beside the server.
        let code = Login::open(dir.path()).unwrap().reset().await.unwrap();
        assert!(login.status(Some(&pass.session)).await.unwrap().0 == LoginStatus::Setup);
        assert!(login.session(Some(&pass.session)).await.unwrap().is_none());
        assert!(login.known(Some(&pass.known)).await.unwrap().is_none());
        assert!(login.setup(&stranger(), &code, "another password".into()).await.unwrap().0 == LoginAnswer::Done);
    }
}
