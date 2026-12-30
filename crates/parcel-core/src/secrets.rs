use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use parcel_model::{ApiError, ApiResult};
use zeroize::Zeroizing;

/// Where passwords and tokens live. Never in the database, never in a log.
///
/// The native app and the website both use [`Vault`]. The app keeps its key in the credential store of the system.
/// A key names its owner, for example `account/<id>/password`.
#[async_trait]
pub trait SecretStore: Send + Sync {
    async fn get(&self, key: &str) -> ApiResult<Option<String>>;
    async fn set(&self, key: &str, value: &str) -> ApiResult<()>;
    /// Deleting a key that does not exist is fine.
    async fn delete(&self, key: &str) -> ApiResult<()>;
}

/// Forgets everything on exit. For tests.
#[derive(Default)]
pub struct MemorySecrets(Mutex<BTreeMap<String, String>>);

#[async_trait]
impl SecretStore for MemorySecrets {
    async fn get(&self, key: &str) -> ApiResult<Option<String>> {
        Ok(self.0.lock().unwrap().get(key).cloned())
    }
    async fn set(&self, key: &str, value: &str) -> ApiResult<()> {
        self.0.lock().unwrap().insert(key.into(), value.into());
        Ok(())
    }
    async fn delete(&self, key: &str) -> ApiResult<()> {
        self.0.lock().unwrap().remove(key);
        Ok(())
    }
}

/// One encrypted file (XChaCha20-Poly1305). The 32 byte key comes from outside and has to be
/// kept apart from the file, otherwise the encryption is worth nothing.
pub struct Vault {
    path: PathBuf,
    key: Zeroizing<[u8; 32]>,
    entries: tokio::sync::Mutex<Option<BTreeMap<String, String>>>,
}

const VAULT_HEADER: &[u8] = b"parcel-vault-1\n";

impl Vault {
    pub fn new(path: PathBuf, key: [u8; 32]) -> Self {
        Self { path, key: Zeroizing::new(key), entries: tokio::sync::Mutex::new(None) }
    }

    /// Opens the vault in this folder. Its key lies in `vault.key` beside it and is made on first use.
    ///
    /// That only helps when the vault alone gets into wrong hands, for example with a backup.
    /// Where the system has a credential store, use that one instead.
    pub fn open(folder: &Path) -> ApiResult<Self> {
        let file = folder.join("vault.key");
        let key = match std::fs::read_to_string(&file) {
            Ok(text) => Self::parse_key(&text)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir_all(folder).map_err(ApiError::storage)?;
                let text = Self::generate_key()?;
                write_private(&file, text.as_bytes()).map_err(ApiError::storage)?;
                Self::parse_key(&text)?
            }
            Err(error) => return Err(ApiError::storage(error)),
        };
        Ok(Self::new(folder.join("vault"), key))
    }

    /// A new random key, as text that fits into a file or an environment variable.
    pub fn generate_key() -> ApiResult<String> {
        let mut key = Zeroizing::new([0u8; 32]);
        getrandom::fill(key.as_mut()).map_err(ApiError::storage)?;
        Ok(BASE64.encode(key.as_ref()))
    }

    pub fn parse_key(text: &str) -> ApiResult<[u8; 32]> {
        BASE64
            .decode(text.trim())
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or_else(|| ApiError::storage("the vault key must be 32 bytes in base64"))
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new((&*self.key).into())
    }

    async fn load(&self) -> ApiResult<BTreeMap<String, String>> {
        let bytes = match tokio::fs::read(&self.path).await {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
            Err(error) => return Err(ApiError::storage(error)),
        };
        let body = bytes.strip_prefix(VAULT_HEADER).ok_or_else(|| ApiError::storage("this is not a Parcel vault"))?;
        let (nonce, sealed) = body.split_at_checked(24).ok_or_else(|| ApiError::storage("the vault is cut off"))?;
        let nonce = XNonce::try_from(nonce).map_err(ApiError::storage)?;
        let plain = self
            .cipher()
            .decrypt(&nonce, sealed)
            .map(Zeroizing::new)
            .map_err(|_| ApiError::storage("the vault does not open with this key"))?;
        serde_json::from_slice(&plain).map_err(|_| ApiError::storage("the vault is damaged"))
    }

    async fn save(&self, entries: &BTreeMap<String, String>) -> ApiResult<()> {
        let plain = Zeroizing::new(serde_json::to_vec(entries).map_err(ApiError::storage)?);
        let mut nonce = [0u8; 24];
        getrandom::fill(&mut nonce).map_err(ApiError::storage)?;
        let sealed = self
            .cipher()
            .encrypt(&XNonce::from(nonce), plain.as_slice())
            .map_err(|_| ApiError::storage("the vault could not be encrypted"))?;
        let bytes = [VAULT_HEADER, &nonce, &sealed].concat();
        // Write beside the old file first, so that a crash never leaves half a vault behind.
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || write_private(&path, &bytes))
            .await
            .map_err(ApiError::storage)?
            .map_err(ApiError::storage)
    }

    async fn change(&self, edit: impl FnOnce(&mut BTreeMap<String, String>)) -> ApiResult<()> {
        let mut guard = self.entries.lock().await;
        let mut entries = match guard.take() {
            Some(entries) => entries,
            None => self.load().await?,
        };
        edit(&mut entries);
        self.save(&entries).await?;
        *guard = Some(entries);
        Ok(())
    }
}

/// Writes a file that only its owner can read, and swaps it in at once.
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let next = path.with_extension("new");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&next)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&next, path)
}

#[async_trait]
impl SecretStore for Vault {
    async fn get(&self, key: &str) -> ApiResult<Option<String>> {
        let mut guard = self.entries.lock().await;
        if guard.is_none() {
            *guard = Some(self.load().await?);
        }
        Ok(guard.as_ref().and_then(|entries| entries.get(key).cloned()))
    }
    async fn set(&self, key: &str, value: &str) -> ApiResult<()> {
        self.change(|entries| {
            entries.insert(key.into(), value.into());
        })
        .await
    }
    async fn delete(&self, key: &str) -> ApiResult<()> {
        self.change(|entries| {
            entries.remove(key);
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_vault_keeps_secrets_and_hides_them() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault");
        let key = Vault::parse_key(&Vault::generate_key().unwrap()).unwrap();
        let vault = Vault::new(path.clone(), key);
        vault.set("account/1/password", "correct horse").await.unwrap();
        vault.set("account/2/password", "other").await.unwrap();
        vault.delete("account/2/password").await.unwrap();

        let again = Vault::new(path.clone(), key);
        assert_eq!(again.get("account/1/password").await.unwrap().as_deref(), Some("correct horse"));
        assert_eq!(again.get("account/2/password").await.unwrap(), None);
        let raw = std::fs::read(&path).unwrap();
        assert!(!raw.windows(7).any(|part| part == b"correct"), "the file must not show the password");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[tokio::test]
    async fn a_wrong_key_never_overwrites_the_vault() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault");
        Vault::new(path.clone(), [1; 32]).set("a", "b").await.unwrap();
        let wrong = Vault::new(path.clone(), [2; 32]);
        assert!(wrong.get("a").await.is_err());
        assert!(wrong.set("a", "c").await.is_err());
        assert_eq!(Vault::new(path, [1; 32]).get("a").await.unwrap().as_deref(), Some("b"));
    }
}
