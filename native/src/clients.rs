//! Client IDs for the sign-in pages of Google and Microsoft. [BUILD.md](../../BUILD.md) says where to get them.

use parcel_core::{OauthClient, OauthClients};

/// The environment counts first. A released app carries the values from the time it was built.
pub fn oauth() -> OauthClients {
    let google = client(
        pick("PARCEL_GOOGLE_CLIENT_ID", option_env!("PARCEL_GOOGLE_CLIENT_ID")),
        pick("PARCEL_GOOGLE_CLIENT_SECRET", option_env!("PARCEL_GOOGLE_CLIENT_SECRET")),
    );
    let microsoft = client(pick("PARCEL_MICROSOFT_CLIENT_ID", option_env!("PARCEL_MICROSOFT_CLIENT_ID")), None);
    OauthClients { google, microsoft, redirect: None }
}

fn client(id: Option<String>, secret: Option<String>) -> Option<OauthClient> {
    id.map(|id| OauthClient { id, secret })
}

/// Empty means missing, because the build server passes on variables that nobody has set.
fn pick(name: &str, built_in: Option<&str>) -> Option<String> {
    let filled = |text: &str| Some(text.trim().to_owned()).filter(|text| !text.is_empty());
    std::env::var(name).ok().as_deref().and_then(filled).or_else(|| built_in.and_then(filled))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_values_are_missing() {
        // Nobody sets this name, so only the value from the build counts.
        let name = "PARCEL_TEST_NOT_SET";
        assert_eq!(pick(name, None), None);
        assert_eq!(pick(name, Some(" ")), None);
        assert_eq!(pick(name, Some("id\n")).as_deref(), Some("id"));
        assert!(client(None, Some("secret without an id".into())).is_none());
    }

    #[test]
    fn the_environment_counts_first() {
        // PATH is always set and never empty here.
        assert_eq!(pick("PATH", Some("built in")), std::env::var("PATH").ok());
    }
}
