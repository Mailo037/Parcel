//! The vault with the passwords is an encrypted file. Its key lies in the credential store of the system.

use std::path::Path;

use keyring_core::{Entry, Error};
use parcel_core::model::{ApiError, ApiResult};
use parcel_core::{SecretStore, Vault};

const SERVICE: &str = "app.parcel.mail";
/// The Windows installer deletes this entry too, see `installer/hooks.nsh`.
const NAME: &str = "vault";

pub fn vault(folder: &Path) -> ApiResult<Vault> {
    // Without a credential store the key lies beside the vault. It stays there, because that vault knows no other.
    #[cfg(any(target_os = "linux", target_os = "ios"))]
    if folder.join("vault.key").exists() {
        return Vault::open(folder);
    }
    #[cfg(target_os = "ios")]
    if !folder.join("vault").exists() && entry(NAME).is_ok_and(|entry| unsigned(&entry)) {
        tracing::warn!("this app was signed without the right to use the Keychain, the key of the vault is kept in a file");
        return Vault::open(folder);
    }
    match entry(NAME).map_err(ApiError::storage).and_then(|entry| key(&entry)) {
        Ok(key) => open(folder, key),
        // The key of a vault that is there already lies in the store. An error is better than a second key.
        #[cfg(target_os = "linux")]
        Err(error) if !folder.join("vault").exists() => {
            tracing::warn!(%error, "no Secret Service on this system, the key of the vault is kept in a file");
            Vault::open(folder)
        }
        Err(error) => Err(error),
    }
}

/// Where the key lies. Nothing is read or written yet.
fn entry(name: &str) -> keyring_core::Result<Entry> {
    use keyring_core::api::CredentialStoreApi;
    #[cfg(windows)]
    let entry = {
        // The vault belongs to this computer, so its key does not travel with a company profile.
        let here = std::collections::HashMap::from([("persistence", "Local")]);
        windows_native_keyring_store::Store::new()?.build(SERVICE, name, Some(&here))
    };
    #[cfg(target_os = "macos")]
    let entry = apple_native_keyring_store::keychain::Store::new()?.build(SERVICE, name, None);
    #[cfg(target_os = "ios")]
    let entry = {
        // Mail has to arrive while the phone is locked, so the key stays readable after the first unlock.
        let unlocked = std::collections::HashMap::from([("access-policy", "AfterFirstUnlock")]);
        apple_native_keyring_store::protected::Store::new()?.build(SERVICE, name, Some(&unlocked))
    };
    #[cfg(target_os = "linux")]
    let entry = zbus_secret_service_keyring_store::Store::new()?.build(SERVICE, name, None);
    entry
}

/// Some sideload tools, and the simulator, run an app without the entitlements that the Keychain asks for.
/// Any other failure can pass, for example a phone that nobody unlocked yet.
#[cfg(target_os = "ios")]
fn unsigned(entry: &Entry) -> bool {
    const MISSING_ENTITLEMENT: i32 = -34018;
    let Err(Error::PlatformFailure(error)) = entry.get_password() else { return false };
    error.downcast_ref::<security_framework::base::Error>().is_some_and(|error| error.code() == MISSING_ENTITLEMENT)
}

/// The saved key. On the first start, or when it is damaged, a new one.
fn key(entry: &Entry) -> ApiResult<[u8; 32]> {
    match entry.get_password() {
        Ok(text) => {
            if let Ok(key) = Vault::parse_key(&text) {
                return Ok(key);
            }
        }
        Err(Error::NoEntry | Error::BadEncoding(_)) => {}
        Err(error) => return Err(ApiError::storage(error)),
    }
    let text = Vault::generate_key()?;
    entry.set_password(&text).map_err(ApiError::storage)?;
    Vault::parse_key(&text)
}

/// A vault that does not open has lost its key. The old file is kept, and the mailboxes ask for their passwords again.
fn open(folder: &Path, key: [u8; 32]) -> ApiResult<Vault> {
    let path = folder.join("vault");
    let vault = Vault::new(path.clone(), key);
    if let Err(error) = tauri::async_runtime::block_on(vault.get("")) {
        // A file that cannot even be read is another problem, and starting anew would not solve it.
        std::fs::read(&path).map_err(ApiError::storage)?;
        tracing::warn!(%error, "the saved passwords cannot be read, a new vault is started");
        let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |time| time.as_secs());
        std::fs::rename(&path, folder.join(format!("vault-{now}.old"))).map_err(ApiError::storage)?;
    }
    Ok(vault)
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyring_core::api::CredentialStoreApi;
    use keyring_core::mock;
    use parcel_core::model::ErrorCode;
    use tauri::async_runtime::block_on;

    fn pretended() -> Entry {
        mock::Store::new().unwrap().build(SERVICE, NAME, None).unwrap()
    }

    fn files(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> =
            std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    #[test]
    fn the_key_is_made_once_and_replaced_when_damaged() {
        let entry = pretended();
        let first = key(&entry).unwrap();
        assert_eq!(key(&entry).unwrap(), first);
        entry.set_password("not a key").unwrap();
        let second = key(&entry).unwrap();
        assert_ne!(second, first);
        assert_eq!(key(&entry).unwrap(), second);
    }

    #[test]
    fn a_store_that_fails_is_an_error_and_keeps_its_key() {
        let entry = pretended();
        let first = key(&entry).unwrap();
        let store: &mock::Cred = entry.as_any().downcast_ref().unwrap();
        store.set_error(Error::NoStorageAccess("locked".into()));
        assert_eq!(key(&entry).unwrap_err().code, ErrorCode::Storage);
        assert_eq!(key(&entry).unwrap(), first);
    }

    /// The other systems might ask the person for permission.
    #[cfg(windows)]
    #[test]
    fn the_credential_manager_keeps_the_key() {
        let entry = || entry("test").unwrap();
        let first = key(&entry()).unwrap();
        assert_eq!(key(&entry()).unwrap(), first);
        entry().delete_credential().unwrap();
        assert_ne!(key(&entry()).unwrap(), first);
        entry().delete_credential().unwrap();
    }

    #[test]
    fn a_vault_without_its_key_is_put_aside() {
        let dir = tempfile::tempdir().unwrap();
        let vault = open(dir.path(), [1; 32]).unwrap();
        block_on(vault.set("account/1/password", "old")).unwrap();
        // The right key changes nothing.
        let vault = open(dir.path(), [1; 32]).unwrap();
        assert_eq!(block_on(vault.get("account/1/password")).unwrap().as_deref(), Some("old"));
        assert_eq!(files(dir.path()), ["vault"]);

        let vault = open(dir.path(), [2; 32]).unwrap();
        assert_eq!(block_on(vault.get("account/1/password")).unwrap(), None);
        block_on(vault.set("account/1/password", "new")).unwrap();
        let names = files(dir.path());
        assert!(names.len() == 2 && names[1].starts_with("vault-") && names[1].ends_with(".old"), "{names:?}");
        let old = Vault::new(dir.path().join(&names[1]), [1; 32]);
        assert_eq!(block_on(old.get("account/1/password")).unwrap().as_deref(), Some("old"));
    }

    #[test]
    fn a_vault_that_cannot_be_read_stays_where_it_is() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("vault")).unwrap();
        assert!(open(dir.path(), [1; 32]).is_err());
        assert_eq!(files(dir.path()), ["vault"]);
    }
}
