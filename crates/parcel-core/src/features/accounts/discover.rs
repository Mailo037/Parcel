//! Finds the servers of an address before anybody has typed a password.
//!
//! Known domains need no network. For others only the domain is sent out, never the address.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::stream::{FuturesOrdered, StreamExt};
use parcel_model::{Endpoint, Security, ServerSettings};

use super::address::{Address, host_name};
use super::autoconfig;
use super::providers::{Entry, Kind, Table};

/// All ways run at the same time and each has a limit of its own. This one is for all of them together.
pub(super) const LIMIT: Duration = Duration::from_secs(15);

/// The network as [`discover`] needs it. Tests bring their own.
#[async_trait]
pub(super) trait Lookup: Send + Sync {
    /// The text of a small file. `url` starts with `https://`.
    async fn file(&self, url: &str) -> Option<String>;
    /// The mail server that a domain prefers.
    async fn mx(&self, domain: &str) -> Option<String>;
    /// Where a domain offers a service such as `_imaps`, the best place first.
    async fn srv(&self, service: &str, domain: &str) -> Option<(String, u16)>;
}

pub(super) enum Found {
    Known(Entry),
    Servers {
        servers: ServerSettings,
        /// They come from an answer without a signature and lead away from the domain of the address.
        unsure: bool,
    },
}

type Way = Pin<Box<dyn Future<Output = Option<Found>> + Send>>;

/// Asks the provider table, the provider itself, the public list of Thunderbird, the mail servers of the
/// domain and its service records. The first of them that knows something wins, whoever answers first.
pub(super) async fn discover(table: &Table, lookup: &Arc<dyn Lookup>, address: &Address, limit: Duration) -> Option<Found> {
    let domain = &address.domain;
    if let Some(entry) = table.by_domain(domain) {
        return Some(Found::Known(entry.clone()));
    }
    let files = [
        (Kind::OwnDomain, format!("https://autoconfig.{domain}/.well-known/client-autoconfig.xml")),
        (Kind::OwnDomain, format!("https://autoconfig.{domain}/mail/config-v1.1.xml")),
        (Kind::OwnDomain, format!("https://{domain}/.well-known/autoconfig/mail/config-v1.1.xml")),
        // Thunderbird lists the domains that a provider gives to people.
        (Kind::Person, format!("https://autoconfig.thunderbird.net/v1.1/{domain}")),
    ];
    let mut ways: FuturesOrdered<Way> = FuturesOrdered::new();
    for (kind, url) in files {
        let (table, lookup, address) = (table.clone(), lookup.clone(), address.clone());
        ways.push_back(Box::pin(async move {
            let servers = autoconfig::servers(&lookup.file(&url).await?, &address)?;
            let known = table.by_imap_host(&servers.imap.host, kind).cloned();
            Some(known.map_or(Found::Servers { servers, unsure: false }, Found::Known))
        }));
    }
    let (by_mx, by_srv) = (lookup.clone(), lookup.clone());
    let (table, domain, address) = (table.clone(), domain.clone(), address.clone());
    ways.push_back(Box::pin(async move { table.by_mx(&by_mx.mx(&domain).await?).cloned().map(Found::Known) }));
    ways.push_back(Box::pin(async move { services(&*by_srv, &address).await }));

    let first = async {
        while let Some(found) = ways.next().await {
            if found.is_some() {
                return found;
            }
        }
        None
    };
    tokio::time::timeout(limit, first).await.ok().flatten()
}

/// Service records (RFC 6186 and RFC 8314). They say nothing about the user name.
async fn services(lookup: &dyn Lookup, address: &Address) -> Option<Found> {
    let domain = &address.domain;
    let (imaps, imap, submissions, submission) = tokio::join!(
        lookup.srv("_imaps", domain),
        lookup.srv("_imap", domain),
        lookup.srv("_submissions", domain),
        lookup.srv("_submission", domain),
    );
    let server = |tls: Option<(String, u16)>, starttls: Option<(String, u16)>| {
        let tls = tls.map(|place| (place, Security::Tls));
        let ((host, port), security) = tls.or_else(|| starttls.map(|place| (place, Security::Starttls)))?;
        Some(Endpoint { host: host_name(&host)?, port, security })
    };
    let (imap, smtp) = (server(imaps, imap)?, server(submissions, submission)?);
    let own = |host: &str| host.strip_suffix(domain.as_str()).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'));
    let unsure = !own(&imap.host) || !own(&smtp.host);
    let servers = ServerSettings { imap, smtp, user_name: address.full(), smtp_user_name: None };
    Some(Found::Servers { servers, unsure })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct Fake {
        files: HashMap<String, String>,
        mx: Option<String>,
        srv: HashMap<String, (String, u16)>,
        slow: Option<String>,
        asked: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl Lookup for Fake {
        async fn file(&self, url: &str) -> Option<String> {
            self.asked.lock().unwrap().push(url.into());
            if self.slow.as_deref() == Some(url) {
                std::future::pending::<()>().await;
            }
            self.files.get(url).cloned()
        }
        async fn mx(&self, domain: &str) -> Option<String> {
            self.asked.lock().unwrap().push(domain.into());
            self.mx.clone()
        }
        async fn srv(&self, service: &str, domain: &str) -> Option<(String, u16)> {
            self.asked.lock().unwrap().push(domain.into());
            self.srv.get(service).cloned()
        }
    }

    const OWN: &str = "https://autoconfig.x.example/mail/config-v1.1.xml";
    const LIST: &str = "https://autoconfig.thunderbird.net/v1.1/x.example";

    fn config(imap: &str) -> String {
        let server = |tag: &str, kind: &str, host: &str, port: u16| {
            format!(
                "<{tag} type=\"{kind}\"><hostname>{host}</hostname><port>{port}</port><socketType>SSL</socketType>
                 <username>%EMAILADDRESS%</username></{tag}>"
            )
        };
        let (imap, smtp) = (server("incomingServer", "imap", imap, 993), server("outgoingServer", "smtp", "smtp.x.example", 465));
        format!("<clientConfig><emailProvider>{imap}{smtp}</emailProvider></clientConfig>")
    }

    /// The id of a known provider, or the IMAP server.
    async fn find(fake: Fake, address: &str) -> (Option<String>, Vec<String>) {
        let fake = Arc::new(fake);
        let lookup: Arc<dyn Lookup> = fake.clone();
        let found = discover(&Table::load(), &lookup, &Address::parse(address).unwrap(), Duration::from_millis(200)).await;
        let found = found.map(|found| match found {
            Found::Known(entry) => entry.id,
            Found::Servers { servers, unsure } => {
                format!("{}:{}{}", servers.imap.host, servers.imap.port, if unsure { "?" } else { "" })
            }
        });
        (found, std::mem::take(&mut *fake.asked.lock().unwrap()))
    }

    #[tokio::test]
    async fn known_domains_stay_offline() {
        let (found, asked) = find(Fake::default(), "ana@tutanota.com").await;
        assert_eq!((found.as_deref(), asked.len()), (Some("tuta"), 0));
    }

    #[tokio::test]
    async fn the_provider_itself_is_asked_first_and_never_hears_the_address() {
        let files = HashMap::from([(OWN.into(), config("imap.x.example")), (LIST.into(), config("list.x.example"))]);
        let fake = Fake { files, mx: Some("mx.migadu.com".into()), ..Fake::default() };
        let (found, asked) = find(fake, "ana.bell@x.example").await;
        assert_eq!(found.as_deref(), Some("imap.x.example:993"));
        assert!(asked.iter().all(|request| !request.contains("ana") && !request.contains('@')), "{asked:?}");
    }

    #[tokio::test]
    async fn known_servers_lead_to_the_provider() {
        let files = HashMap::from([(LIST.into(), config("imap.mail.yahoo.com"))]);
        assert_eq!(find(Fake { files, ..Fake::default() }, "ana@x.example").await.0.as_deref(), Some("yahoo"));
        let mx = Some("x-example.mail.protection.outlook.com".into());
        assert_eq!(find(Fake { mx, ..Fake::default() }, "ana@x.example").await.0.as_deref(), Some("microsoft365"));
    }

    #[tokio::test]
    async fn service_records_come_last() {
        let place = |host: &str, port| (host.to_owned(), port);
        let srv = HashMap::from([
            ("_imap".into(), place("imap.x.example", 143)),
            ("_submissions".into(), place("smtp.x.example", 465)),
            ("_submission".into(), place("other.x.example", 587)),
        ]);
        let found = find(Fake { srv: srv.clone(), ..Fake::default() }, "ana@x.example").await.0;
        assert_eq!(found.as_deref(), Some("imap.x.example:143"));
        let fake = Fake { srv, mx: Some("mx.migadu.com".into()), ..Fake::default() };
        assert_eq!(find(fake, "ana@x.example").await.0.as_deref(), Some("migadu"));

        for (imap, smtp) in
            [("mail.y.example", "smtp.x.example"), ("imap.x.example", "x.y.example"), ("imap.evilx.example", "x.example")]
        {
            let srv = HashMap::from([("_imaps".into(), place(imap, 993)), ("_submissions".into(), place(smtp, 465))]);
            let found = find(Fake { srv, ..Fake::default() }, "ana@x.example").await.0.unwrap();
            assert_eq!(found, format!("{imap}:993?"), "anybody in the network can say that");
        }

        let inside = HashMap::from([("_imaps".into(), place("10.0.0.1", 993)), ("_submissions".into(), place("x.example", 465))]);
        assert_eq!(find(Fake { srv: inside, ..Fake::default() }, "ana@x.example").await.0, None);
    }

    #[tokio::test]
    async fn nobody_waits_forever() {
        let files = HashMap::from([(LIST.into(), config("list.x.example"))]);
        let (found, _) = find(Fake { files, slow: Some(OWN.into()), ..Fake::default() }, "ana@x.example").await;
        assert_eq!(found, None);
    }
}
