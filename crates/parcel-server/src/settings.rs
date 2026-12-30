//! What the person who runs the server can set. Everything comes from the environment.

use std::net::SocketAddr;
use std::path::PathBuf;

use parcel_core::{OauthClient, OauthClients, Vault};
use zeroize::Zeroizing;

use crate::address::{Proxies, Site};

pub struct Settings {
    /// Folder for the database, the login and the vault.
    pub data: PathBuf,
    /// Folder with the built interface.
    pub ui: PathBuf,
    pub listen: SocketAddr,
    pub site: Site,
    /// The key of the vault. Left out, it lies in the data folder.
    pub key: Option<Zeroizing<[u8; 32]>>,
    pub oauth: OauthClients,
    pub proxies: Proxies,
}

const NAMES: [&str; 11] = [
    "PARCEL_DATA",
    "PARCEL_UI",
    "PARCEL_LISTEN",
    "PARCEL_PUBLIC_URL",
    "PARCEL_KEY",
    "PARCEL_KEY_FILE",
    "PARCEL_GOOGLE_CLIENT_ID",
    "PARCEL_GOOGLE_CLIENT_SECRET",
    "PARCEL_MICROSOFT_CLIENT_ID",
    "PARCEL_MICROSOFT_CLIENT_SECRET",
    "PARCEL_TRUSTED_PROXY",
];

impl Settings {
    /// An error is a sentence for the person who runs the server.
    pub fn from_env() -> Result<Self, String> {
        Self::read(|name| std::env::var(name).ok())
    }

    /// Names that look like a setting but are none, most likely misspelled.
    pub fn unknown_names() -> Vec<String> {
        std::env::vars_os()
            .filter_map(|(name, _)| name.into_string().ok())
            .filter(|name| name.starts_with("PARCEL_") && !NAMES.contains(&name.as_str()))
            .collect()
    }

    fn read(env: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        // Docker Compose passes a setting that nobody filled in as an empty text.
        let get = |name: &str| {
            debug_assert!(NAMES.contains(&name), "{name} is missing in NAMES");
            env(name).map(|value| value.trim().to_owned()).filter(|value| !value.is_empty())
        };

        let listen = get("PARCEL_LISTEN").unwrap_or_else(|| "127.0.0.1:4600".into());
        let listen: SocketAddr = listen
            .parse()
            .map_err(|_| format!("PARCEL_LISTEN has to look like 127.0.0.1:4600 or 0.0.0.0:4600, not like {listen:?}."))?;
        let public = get("PARCEL_PUBLIC_URL");
        let site = match &public {
            Some(url) => Site::public(url).map_err(|problem| format!("PARCEL_PUBLIC_URL {problem}."))?,
            None if listen.ip().to_canonical().is_loopback() => Site::this_computer(listen),
            None => {
                return Err(format!(
                    "PARCEL_LISTEN is {listen}, so other computers can reach Parcel. Then PARCEL_PUBLIC_URL is needed too: \
                     the address people open, such as https://mail.example.com."
                ));
            }
        };

        let key = match (get("PARCEL_KEY"), get("PARCEL_KEY_FILE")) {
            (Some(_), Some(_)) => return Err("Set PARCEL_KEY or PARCEL_KEY_FILE, not both.".into()),
            (Some(text), None) => Some(("PARCEL_KEY", Zeroizing::new(text))),
            (None, Some(file)) => {
                let text = std::fs::read_to_string(&file)
                    .map_err(|error| format!("PARCEL_KEY_FILE names {file}, which cannot be read: {error}."))?;
                Some(("PARCEL_KEY_FILE", Zeroizing::new(text)))
            }
            (None, None) => None,
        };
        let key = key
            .map(|(name, text)| {
                Vault::parse_key(&text).map(Zeroizing::new).map_err(|_| {
                    format!("{name} has to hold 32 random bytes in base64. This makes a new one: openssl rand -base64 32")
                })
            })
            .transpose()?;

        let client = |provider: &str| match (
            get(&format!("PARCEL_{provider}_CLIENT_ID")),
            get(&format!("PARCEL_{provider}_CLIENT_SECRET")),
        ) {
            (Some(id), secret) => Ok(Some(OauthClient { id, secret })),
            (None, None) => Ok(None),
            (None, Some(_)) => Err(format!("PARCEL_{provider}_CLIENT_SECRET needs PARCEL_{provider}_CLIENT_ID too.")),
        };
        let oauth = OauthClients {
            google: client("GOOGLE")?,
            microsoft: client("MICROSOFT")?,
            // Without a public address the browser runs on this computer, and the engine takes the answer itself.
            redirect: public.is_some().then(|| format!("{}/oauth/callback", site.origin())),
        };

        Ok(Self {
            data: get("PARCEL_DATA").unwrap_or_else(|| "data".into()).into(),
            ui: get("PARCEL_UI").unwrap_or_else(|| "ui/dist".into()).into(),
            listen,
            site,
            key,
            oauth,
            proxies: Proxies::parse(&get("PARCEL_TRUSTED_PROXY").unwrap_or_default()).map_err(|part| {
                format!("PARCEL_TRUSTED_PROXY has to be an address or a network such as 172.30.46.0/24, not {part:?}.")
            })?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(values: &[(&str, &str)]) -> Result<Settings, String> {
        Settings::read(|name| values.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned()))
    }

    #[test]
    fn without_settings_only_this_computer_is_served() {
        let settings = read(&[]).unwrap();
        assert_eq!(settings.listen.to_string(), "127.0.0.1:4600");
        assert!(!settings.site.secure());
        assert!(settings.key.is_none());
        assert_eq!(settings.oauth.redirect, None);
    }

    #[test]
    fn a_public_server_needs_its_address() {
        assert!(read(&[("PARCEL_LISTEN", "0.0.0.0:4600")]).err().unwrap().contains("PARCEL_PUBLIC_URL"));
        assert!(read(&[("PARCEL_LISTEN", "[::1]:4600")]).is_ok());
        let settings = read(&[("PARCEL_LISTEN", "0.0.0.0:4600"), ("PARCEL_PUBLIC_URL", "https://Mail.Example.com/")]).unwrap();
        assert!(settings.site.secure());
        assert_eq!(settings.oauth.redirect.as_deref(), Some("https://mail.example.com/oauth/callback"));
    }

    #[test]
    fn wrong_values_are_named() {
        for (name, value) in [
            ("PARCEL_LISTEN", "4600"),
            ("PARCEL_PUBLIC_URL", "mail.example.com"),
            ("PARCEL_PUBLIC_URL", "http://mail.example.com"),
            ("PARCEL_PUBLIC_URL", "https://mail.example.com/parcel"),
            ("PARCEL_KEY", "short"),
            ("PARCEL_KEY_FILE", "/nowhere/vault.key"),
            ("PARCEL_GOOGLE_CLIENT_SECRET", "x"),
            ("PARCEL_TRUSTED_PROXY", "caddy"),
            ("PARCEL_TRUSTED_PROXY", "10.0.0.0/33"),
        ] {
            let problem = read(&[(name, value)]).err().unwrap_or_else(|| panic!("{name}={value} was accepted"));
            assert!(problem.contains(name), "{problem}");
        }
        assert!(read(&[("PARCEL_KEY", " "), ("PARCEL_PUBLIC_URL", "")]).is_ok(), "empty means not set");
        assert!(!read(&[("PARCEL_KEY", "c2VjcmV0")]).err().unwrap().contains("c2VjcmV0"), "a key is never shown");
    }

    #[test]
    fn the_key_comes_from_the_environment_or_a_file() {
        let text = Vault::generate_key().unwrap();
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), format!("{text}\n")).unwrap();
        let direct = read(&[("PARCEL_KEY", &text)]).unwrap().key.unwrap();
        let from_file = read(&[("PARCEL_KEY_FILE", file.path().to_str().unwrap())]).unwrap().key.unwrap();
        assert_eq!(*direct, *from_file);
        assert!(read(&[("PARCEL_KEY", &text), ("PARCEL_KEY_FILE", "x")]).is_err());
    }
}
