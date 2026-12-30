//! The mail providers that Parcel knows. The list itself is `providers.json`, the ones shown as tiles first.
//!
//! To add one, copy an entry. `mx` holds the endings of the mail servers of customers with a domain of their own.
//! Some of these endings come from the list of emails-help (https://emails.help, CC BY 4.0).

use std::sync::Arc;

use parcel_model::{Endpoint, Provider, ServerSettings, SignInKind};
use serde::Deserialize;

use super::address::Address;

/// The provider of a mailbox that belongs to none of the known ones.
pub(super) const OTHER: &str = "other";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub mx: Vec<String>,
    /// Missing where mail apps cannot connect at all.
    #[serde(default)]
    pub imap: Option<Endpoint>,
    #[serde(default)]
    pub smtp: Option<Endpoint>,
    #[serde(default)]
    pub imap_user: UserName,
    #[serde(default)]
    pub smtp_user: UserName,
    /// Every way the provider offers, best one first. What works here is up to `Accounts::ways`.
    pub sign_in: Vec<SignInKind>,
    #[serde(default)]
    pub oauth: Option<Company>,
    #[serde(default)]
    pub app_password_url: Option<String>,
    #[serde(default)]
    pub help_url: Option<String>,
    #[serde(default)]
    pub imap_off_by_default: bool,
    #[serde(default)]
    pub quirks: Vec<Quirk>,
}

/// What a server takes as user name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum UserName {
    #[default]
    Full,
    Local,
    LocalThenFull,
    FullThenLocal,
}

/// Whose sign-in page it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Company {
    Google,
    Microsoft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Quirk {
    /// Refuses to open a folder until the client has told its name with the command ID.
    ImapId,
    /// Shows app passwords in groups of four letters. The spaces are not part of them.
    SpacedAppPassword,
    /// The SMTP server refuses some new mailboxes. Those can still send through Microsoft Graph.
    GraphSend,
}

impl UserName {
    /// The names to try, in this order.
    pub fn of(self, address: &Address) -> Vec<String> {
        match self {
            UserName::Full => vec![address.full()],
            UserName::Local => vec![address.local.clone()],
            UserName::LocalThenFull => vec![address.local.clone(), address.full()],
            UserName::FullThenLocal => vec![address.full(), address.local.clone()],
        }
    }
}

impl Entry {
    pub fn servers(&self, address: &Address) -> Option<ServerSettings> {
        let user_name = self.imap_user.of(address).remove(0);
        let mut servers = ServerSettings { imap: self.imap.clone()?, smtp: self.smtp.clone()?, user_name, smtp_user_name: None };
        set_smtp_user(&mut servers, self.smtp_user.of(address).remove(0));
        Some(servers)
    }

    pub fn has(&self, quirk: Quirk) -> bool {
        self.quirks.contains(&quirk)
    }

    pub fn is_bridge(&self) -> bool {
        self.sign_in.contains(&SignInKind::Bridge)
    }

    /// What the interface gets to see.
    pub fn show(&self, sign_in: Vec<SignInKind>) -> Provider {
        Provider {
            id: self.id.clone(),
            name: self.name.clone(),
            featured: self.featured,
            sign_in,
            domains: self.domains.clone(),
            app_password_url: self.app_password_url.clone(),
            help_url: self.help_url.clone(),
            imap_off_by_default: self.imap_off_by_default,
        }
    }
}

/// Keeps a name for sending only when it is not the one for reading.
pub(super) fn set_smtp_user(servers: &mut ServerSettings, name: String) {
    servers.smtp_user_name = (name != servers.user_name).then_some(name);
}

/// Some providers have two entries: one for people with an address of the provider, and one for customers
/// with a domain of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Person,
    OwnDomain,
}

#[derive(Clone)]
pub(super) struct Table(Arc<Vec<Entry>>);

impl Table {
    pub fn load() -> Self {
        Self::parse(include_str!("providers.json")).expect("a test reads the same file")
    }

    pub fn parse(text: &str) -> serde_json::Result<Self> {
        serde_json::from_str(text).map(|entries| Self(Arc::new(entries)))
    }

    pub fn all(&self) -> &[Entry] {
        &self.0
    }

    pub fn by_id(&self, id: &str) -> Option<&Entry> {
        self.0.iter().find(|entry| entry.id == id)
    }

    pub fn by_domain(&self, domain: &str) -> Option<&Entry> {
        self.0.iter().find(|entry| entry.domains.iter().any(|known| known == domain))
    }

    /// Whose server this is, so that a domain that is not in the list still leads to its provider.
    pub fn by_imap_host(&self, host: &str, kind: Kind) -> Option<&Entry> {
        // Bridge answers on this computer. So does any other server here.
        self.pick(kind, |entry| {
            !entry.is_bridge() && entry.imap.as_ref().is_some_and(|imap| imap.host.eq_ignore_ascii_case(host))
        })
    }

    /// The entry for a mailbox that signed in at a company.
    pub fn by_company(&self, company: Company, domain: &str, kind: Kind) -> Option<&Entry> {
        let theirs = |entry: &Entry| entry.oauth == Some(company);
        self.by_domain(domain).filter(|entry| theirs(entry)).or_else(|| self.pick(kind, theirs))
    }

    /// The longest ending wins: Outlook.com and Microsoft 365 share theirs.
    pub fn by_mx(&self, host: &str) -> Option<&Entry> {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        let fits = |ending: &str| host.strip_suffix(ending).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'));
        self.0
            .iter()
            .filter_map(|entry| Some((entry.mx.iter().filter(|ending| fits(ending)).map(String::len).max()?, entry)))
            .max_by_key(|(length, _)| *length)
            .map(|(_, entry)| entry)
    }

    fn pick(&self, kind: Kind, fits: impl Fn(&Entry) -> bool) -> Option<&Entry> {
        let found: Vec<_> = self.0.iter().filter(|entry| fits(entry)).collect();
        let best = found.iter().find(|entry| entry.domains.is_empty() == (kind == Kind::OwnDomain));
        best.or(found.first()).copied()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use parcel_model::Security;

    use super::super::address::host_name;
    use super::*;

    #[test]
    fn the_table_makes_sense() {
        let table = Table::load();
        let mut ids = HashSet::new();
        let mut domains = HashSet::new();
        for entry in table.all() {
            let id = &entry.id;
            assert!(ids.insert(id) && id != OTHER, "{id} is there twice");
            assert!(!entry.name.is_empty() && entry.help_url.is_some(), "{id}");
            for ending in entry.domains.iter().chain(&entry.mx) {
                assert_eq!(host_name(ending).as_ref(), Some(ending), "{id}");
            }
            for domain in &entry.domains {
                assert!(domains.insert(domain), "{domain} is there twice");
            }
            for url in entry.app_password_url.iter().chain(&entry.help_url) {
                assert!(url::Url::parse(url).is_ok_and(|url| url.scheme() == "https"), "{id}: {url}");
            }

            assert_eq!(entry.imap.is_some(), entry.smtp.is_some(), "{id}");
            assert_eq!(entry.imap.is_some(), !entry.sign_in.is_empty(), "{id}");
            for server in entry.imap.iter().chain(&entry.smtp) {
                let expected = match (entry.is_bridge(), server.port) {
                    (true, 1143 | 1025) | (false, 587) => Security::Starttls,
                    (false, 993 | 465) => Security::Tls,
                    other => panic!("{id}: {other:?}"),
                };
                assert_eq!(server.security, expected, "{id}");
                if entry.is_bridge() {
                    assert_eq!(server.host, "127.0.0.1", "{id}");
                } else {
                    assert_eq!(host_name(&server.host).as_ref(), Some(&server.host), "{id}");
                }
            }
            assert_eq!(entry.sign_in.contains(&SignInKind::Oauth), entry.oauth.is_some(), "{id}");
            let sure = matches!(entry.smtp_user, UserName::Full | UserName::Local);
            assert!(sure || entry.smtp_user == entry.imap_user, "{id}: only reading is tried out");
        }
    }

    #[test]
    fn tiles_come_first_and_are_few() {
        let table = Table::load();
        let tiles: Vec<_> = table.all().iter().take_while(|entry| entry.featured).map(|entry| entry.id.as_str()).collect();
        assert_eq!(tiles[..7], ["gmail", "outlook", "proton", "icloud", "yahoo", "gmx", "webde"]);
        assert!(tiles.len() <= 10);
        assert_eq!(table.all().iter().filter(|entry| entry.featured).count(), tiles.len());
    }

    #[test]
    fn mail_servers_lead_to_their_provider() {
        let table = Table::load();
        for (host, id) in [
            ("ASPMX.L.google.com.", Some("google_workspace")),
            ("alt2.aspmx.l.google.com", Some("google_workspace")),
            ("smtp.google.com", Some("google_workspace")),
            ("x-example.mail.protection.outlook.com", Some("microsoft365")),
            ("x-example.olc.protection.outlook.com", Some("outlook")),
            ("in1-smtp.messagingengine.com", Some("fastmail")),
            ("evilmigadu.com", None),
            ("migadu.com.x.example", None),
        ] {
            assert_eq!(table.by_mx(host).map(|entry| entry.id.as_str()), id, "{host}");
        }
    }

    #[test]
    fn people_and_companies_get_their_own_entry() {
        let table = Table::load();
        let id = |entry: Option<&Entry>| entry.map(|entry| entry.id.clone()).unwrap_or_default();
        assert_eq!(id(table.by_company(Company::Microsoft, "x.example", Kind::Person)), "outlook");
        assert_eq!(id(table.by_company(Company::Microsoft, "x.example", Kind::OwnDomain)), "microsoft365");
        assert_eq!(id(table.by_company(Company::Google, "gmail.com", Kind::OwnDomain)), "gmail");
        assert_eq!(id(table.by_imap_host("IMAP.gmail.com", Kind::OwnDomain)), "google_workspace");
        assert_eq!(id(table.by_imap_host("imap.gmx.net", Kind::OwnDomain)), "gmx");
        assert_eq!(id(table.by_imap_host("127.0.0.1", Kind::Person)), "");
    }

    #[test]
    fn user_names_take_the_form_the_server_wants() {
        let table = Table::load();
        let names = |typed: &str| {
            let address = Address::parse(typed).unwrap();
            let servers = table.by_domain(&address.domain).unwrap().servers(&address).unwrap();
            (servers.user_name.clone(), servers.smtp_user().to_owned())
        };
        assert_eq!(names("ana@gmail.com"), ("ana@gmail.com".into(), "ana@gmail.com".into()));
        assert_eq!(names("ana@icloud.com"), ("ana".into(), "ana@icloud.com".into()));
        assert_eq!(names("ana@yandex.com"), ("ana".into(), "ana".into()));
    }
}
