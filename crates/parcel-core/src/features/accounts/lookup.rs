//! The real network behind `discover`: small files over HTTPS, and DNS.

use std::cmp::Reverse;
use std::time::Duration;

use async_trait::async_trait;
use hickory_resolver::TokioResolver;
use hickory_resolver::config::ResolverConfig;
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::proto::rr::{RData, RecordType};
use reqwest::header::LOCATION;
use reqwest::{Client, Response, Url};
use tokio::sync::OnceCell;
use tokio::time::timeout;

use super::address::host_name;
use super::discover::Lookup;
use crate::Platform;
use crate::net::tls;

/// For one file with all its redirects, or for one DNS question.
const LIMIT: Duration = Duration::from_secs(7);
const REDIRECTS: usize = 3;
const FILE_SIZE: usize = 128 * 1024;

pub(super) struct Network {
    /// On the website the domain comes from somebody who must not see the network of the server.
    only_public: bool,
    client: OnceCell<Client>,
    /// Left out means the ones of the system. Only tests have others.
    name_servers: Option<ResolverConfig>,
}

impl Network {
    pub fn new(platform: Platform) -> Self {
        Self { only_public: platform == Platform::Server, client: OnceCell::new(), name_servers: None }
    }

    async fn client(&self) -> Option<&Client> {
        let make = || async { if self.only_public { tls::http_public() } else { tls::http() } };
        self.client.get_or_try_init(make).await.ok()
    }

    async fn records(&self, name: String, kind: RecordType) -> Vec<RData> {
        // Made new each time, because a laptop changes its network. When the settings of the system cannot be
        // read there is no answer: asking a public server would tell a stranger where somebody has mail.
        let builder = match &self.name_servers {
            Some(servers) => TokioResolver::builder_with_config(servers.clone(), TokioRuntimeProvider::default()),
            None => match TokioResolver::builder_tokio() {
                Ok(builder) => builder,
                Err(_) => return vec![],
            },
        };
        let Ok(resolver) = builder.build() else { return vec![] };
        match timeout(LIMIT, resolver.lookup(name, kind)).await {
            Ok(Ok(answer)) => answer.answers().iter().map(|record| record.data.clone()).collect(),
            _ => vec![],
        }
    }
}

#[async_trait]
impl Lookup for Network {
    async fn file(&self, url: &str) -> Option<String> {
        let client = self.client().await?;
        timeout(LIMIT, async {
            let mut url = Url::parse(url).ok().filter(allowed)?;
            for _ in 0..=REDIRECTS {
                let answer = client.get(url.clone()).send().await.ok()?;
                if !answer.status().is_redirection() {
                    return if answer.status().is_success() { text(answer, FILE_SIZE).await } else { None };
                }
                url = url.join(answer.headers().get(LOCATION)?.to_str().ok()?).ok().filter(allowed)?;
            }
            None
        })
        .await
        .ok()
        .flatten()
    }

    async fn mx(&self, domain: &str) -> Option<String> {
        let records = self.records(format!("{domain}."), RecordType::MX).await;
        let mut servers: Vec<_> =
            records.iter().filter_map(|record| if let RData::MX(mx) = record { Some(mx) } else { None }).collect();
        servers.sort_by_key(|mx| mx.preference);
        servers.first().filter(|mx| !mx.exchange.is_root()).map(|mx| mx.exchange.to_ascii())
    }

    async fn srv(&self, service: &str, domain: &str) -> Option<(String, u16)> {
        let records = self.records(format!("{service}._tcp.{domain}."), RecordType::SRV).await;
        let mut places: Vec<_> =
            records.iter().filter_map(|record| if let RData::SRV(srv) = record { Some(srv) } else { None }).collect();
        places.sort_by_key(|srv| (srv.priority, Reverse(srv.weight)));
        // The root as target means that the service is not offered.
        let best = places.first().filter(|srv| !srv.target.is_root())?;
        Some((best.target.to_ascii().trim_end_matches('.').to_owned(), best.port))
    }
}

/// Only HTTPS on its own port and only names, also after a redirect.
fn allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().and_then(host_name).is_some()
}

/// The body of an answer, as long as it is small enough.
pub(super) async fn text(mut answer: Response, limit: usize) -> Option<String> {
    let mut body = vec![];
    while let Some(part) = answer.chunk().await.ok()? {
        if body.len() + part.len() > limit {
            return None;
        }
        body.extend_from_slice(&part);
    }
    Some(String::from_utf8_lossy(&body).into_owned())
}

#[cfg(test)]
mod tests {
    use hickory_resolver::config::{ConnectionConfig, NameServerConfig};
    use hickory_resolver::proto::op::Message;
    use hickory_resolver::proto::rr::Record;
    use hickory_resolver::proto::rr::rdata::{MX, SRV};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, UdpSocket};

    use super::*;

    /// A network with one name server that knows these records.
    async fn network(records: Vec<(&'static str, RData)>) -> Network {
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let address = socket.local_addr().unwrap();
        tokio::spawn(async move {
            let mut bytes = [0; 1024];
            while let Ok((size, from)) = socket.recv_from(&mut bytes).await {
                let mut message = Message::from_vec(&bytes[..size]).unwrap();
                let question = message.queries[0].clone();
                let fits = |name: &str, data: &RData| {
                    question.name().to_ascii().eq_ignore_ascii_case(name) && data.record_type() == question.query_type()
                };
                for (_, data) in records.iter().filter(|(name, data)| fits(name, data)) {
                    message.add_answer(Record::from_rdata(question.name().clone(), 60, data.clone()));
                }
                socket.send_to(&message.into_response().to_vec().unwrap(), from).await.unwrap();
            }
        });
        let mut connection = ConnectionConfig::udp();
        connection.port = address.port();
        let server = NameServerConfig::new(address.ip(), true, vec![connection]);
        let name_servers = Some(ResolverConfig::from_name_servers(vec![server]));
        Network { name_servers, ..Network::new(Platform::Server) }
    }

    #[tokio::test]
    async fn dns_answers_are_put_in_order() {
        let name = |text: &str| text.parse().unwrap();
        let network = network(vec![
            ("x.example.", RData::MX(MX::new(20, name("second.x.example.")))),
            ("x.example.", RData::MX(MX::new(10, name("First.x.example.")))),
            ("none.example.", RData::MX(MX::new(0, name(".")))),
            ("_imaps._tcp.x.example.", RData::SRV(SRV::new(1, 0, 1, name("late.x.example.")))),
            ("_imaps._tcp.x.example.", RData::SRV(SRV::new(0, 1, 2, name("light.x.example.")))),
            ("_imaps._tcp.x.example.", RData::SRV(SRV::new(0, 9, 993, name("imap.x.example.")))),
            ("_imap._tcp.x.example.", RData::SRV(SRV::new(0, 0, 0, name(".")))),
        ])
        .await;
        assert!(network.mx("x.example").await.unwrap().eq_ignore_ascii_case("first.x.example."));
        assert_eq!(network.mx("none.example").await, None);
        assert_eq!(network.srv("_imaps", "x.example").await, Some(("imap.x.example".into(), 993)));
        assert_eq!(network.srv("_imap", "x.example").await, None, "not offered");
        assert_eq!(network.srv("_submissions", "x.example").await, None);
    }

    #[test]
    fn only_plain_https_names_are_asked() {
        let allowed = |url: &str| allowed(&Url::parse(url).unwrap());
        assert!(allowed("https://autoconfig.x.example/mail/config-v1.1.xml"));
        for url in [
            "http://x.example/",
            "https://x.example:8443/",
            "https://a:b@x.example/",
            "https://localhost/",
            "https://127.0.0.1/",
            "https://2130706433/",
            "https://[::1]/",
            "https://192.168.1.1/admin",
            "file:///etc/passwd",
        ] {
            assert!(!allowed(url), "{url}");
        }
    }

    #[tokio::test]
    async fn an_endless_answer_is_cut_off() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let (mut tcp, _) = listener.accept().await.unwrap();
                let _ = tcp.read(&mut [0; 1024]).await;
                let _ = tcp.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n").await;
                while tcp.write_all(&[b'a'; 1024]).await.is_ok() {}
            }
        });
        let answer = tls::http().unwrap().get(url).send().await.unwrap();
        assert_eq!(text(answer, FILE_SIZE).await, None);
    }
}
