//! Who is asking and for which address: the public address of Parcel, the visitor behind a proxy,
//! and whether a request comes from Parcel's own page.

use std::net::{IpAddr, SocketAddr};

use axum::http::uri::Authority;
use axum::http::{HeaderMap, HeaderName, header};
use url::{Host, Url};

const SEC_FETCH_SITE: HeaderName = HeaderName::from_static("sec-fetch-site");
const FORWARDED_FOR: HeaderName = HeaderName::from_static("x-forwarded-for");

/// The address under which people open Parcel. Requests for any other name are refused, so that a
/// stranger's web page cannot point its own name at this server and talk to it (DNS rebinding).
#[derive(Debug, Clone)]
pub struct Site {
    origin: String,
    /// Name and port of the public address. Missing when Parcel only runs for this computer,
    /// then each of its own names is fine.
    host: Option<String>,
}

impl Site {
    pub fn this_computer(listen: SocketAddr) -> Self {
        Self { origin: format!("http://{listen}"), host: None }
    }

    /// The error completes a sentence that starts with the name of the setting.
    pub fn public(text: &str) -> Result<Self, String> {
        let url = Url::parse(text)
            .ok()
            .filter(|url| url.has_host() && matches!(url.scheme(), "http" | "https"))
            .ok_or_else(|| format!("has to look like https://mail.example.com, not like {text:?}"))?;
        let plain = url.path() == "/" && url.query().is_none() && url.fragment().is_none() && url.username().is_empty();
        if !plain || url.password().is_some() {
            return Err("must not have anything after the name and the port".into());
        }
        let local = match url.host() {
            Some(Host::Domain(name)) => name == "localhost",
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            None => false,
        };
        let origin = url.origin().ascii_serialization();
        if url.scheme() == "https" {
            let host = origin.trim_start_matches("https://").to_owned();
            return Ok(Self { origin, host: Some(host) });
        }
        if !local {
            return Err("has to start with https://. Only localhost works without encryption".into());
        }
        Ok(Self { origin, host: None })
    }

    /// The public address without a slash at the end.
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// Browsers only reach Parcel through an encrypted connection.
    pub fn secure(&self) -> bool {
        self.host.is_some()
    }

    /// The origin that belongs to the `Host` of this request, or nothing when that name is not Parcel's.
    pub fn origin_of(&self, headers: &HeaderMap) -> Option<String> {
        let text = headers.get(header::HOST)?.to_str().ok()?.to_ascii_lowercase();
        if let Some(own) = &self.host {
            return (text.strip_suffix(":443").unwrap_or(&text) == own).then(|| self.origin.clone());
        }
        // The port may be another one, for example with a development server in front.
        let authority: Authority = text.parse().ok()?;
        let name = authority.host().trim_matches(['[', ']']);
        let own = name == "localhost" || name.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
        (own && !text.contains('@')).then(|| format!("http://{text}"))
    }

    /// Whether a browser says that Parcel's own page sent this request. A request that says nothing
    /// about it does not count.
    pub fn sent_by_own_page(&self, headers: &HeaderMap) -> bool {
        let origin = headers.get(header::ORIGIN).map(|value| {
            let own = self.origin_of(headers);
            value.to_str().is_ok_and(|text| Some(text) == own.as_deref())
        });
        let site = headers.get(SEC_FETCH_SITE).map(|value| value == "same-origin");
        origin.or(site) == Some(true) && site != Some(false)
    }
}

/// Whether another website made the browser send this request.
pub fn sent_by_stranger(headers: &HeaderMap) -> bool {
    headers.get(SEC_FETCH_SITE).is_some_and(|value| value != "same-origin" && value != "none")
}

/// Proxies whose word about the visitor's address is believed.
#[derive(Debug, Clone, Default)]
pub struct Proxies(Vec<(IpAddr, u32)>);

impl Proxies {
    /// Addresses and networks with commas between them. The error is the part that is wrong.
    pub fn parse(text: &str) -> Result<Self, String> {
        let parts = text.split(',').map(str::trim).filter(|part| !part.is_empty());
        parts.map(|part| network(part).ok_or_else(|| part.to_owned())).collect::<Result<_, _>>().map(Self)
    }

    fn trusts(&self, address: IpAddr) -> bool {
        self.0.iter().any(|(network, bits)| match (network, address) {
            (IpAddr::V4(network), IpAddr::V4(address)) => (network.to_bits() ^ address.to_bits()).leading_zeros() >= *bits,
            (IpAddr::V6(network), IpAddr::V6(address)) => (network.to_bits() ^ address.to_bits()).leading_zeros() >= *bits,
            _ => false,
        })
    }

    /// The address of the visitor. Every proxy adds the address it was called from at the end of
    /// `X-Forwarded-For`, so the list is read from there, as long as the last sender is a trusted proxy.
    /// Whatever a visitor wrote into it himself comes before that and is never reached.
    pub fn visitor(&self, peer: IpAddr, headers: &HeaderMap) -> IpAddr {
        let hops: Vec<&str> = headers
            .get_all(FORWARDED_FOR)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .collect();
        let mut visitor = peer.to_canonical();
        for hop in hops.into_iter().rev() {
            let Ok(address) = hop.trim().parse::<IpAddr>() else { break };
            if !self.trusts(visitor) {
                break;
            }
            visitor = address.to_canonical();
        }
        visitor
    }
}

/// `10.0.0.0/8` or a single address.
fn network(text: &str) -> Option<(IpAddr, u32)> {
    let (address, bits) = text.split_once('/').map_or((text, None), |(address, bits)| (address, Some(bits)));
    let address = address.parse::<IpAddr>().ok()?;
    let all = if address.is_ipv4() { 32 } else { 128 };
    let bits = bits.map_or(Some(all), |bits| bits.parse().ok())?;
    (bits <= all).then_some((address, bits))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(values: &[(&'static str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in values {
            headers.append(HeaderName::from_static(name), value.parse().unwrap());
        }
        headers
    }

    #[test]
    fn only_its_own_names_are_answered() {
        let public = Site::public("https://mail.example").unwrap();
        let port = Site::public("https://mail.example:8443").unwrap();
        let here = Site::public("http://localhost:4600").unwrap();
        for (site, host, fine) in [
            (&public, "mail.example", true),
            (&public, "MAIL.example:443", true),
            (&public, "mail.example:4600", false),
            (&public, "evil.example", false),
            (&public, "localhost", false),
            (&port, "mail.example:8443", true),
            (&port, "mail.example", false),
            (&here, "localhost:4600", true),
            (&here, "127.0.0.1:5173", true),
            (&here, "[::1]:4600", true),
            (&here, "localhost.evil.example:4600", false),
            (&here, "evil.example", false),
            (&here, "evil.example@localhost", false),
        ] {
            assert_eq!(site.origin_of(&headers(&[("host", host)])).is_some(), fine, "{host}");
        }
        assert_eq!(public.origin_of(&HeaderMap::new()), None);
    }

    #[test]
    fn changes_only_come_from_the_own_page() {
        let site = Site::public("https://mail.example").unwrap();
        let own = "https://mail.example";
        for (origin, fetch, fine) in [
            (Some(own), Some("same-origin"), true),
            (Some(own), None, true),
            (None, Some("same-origin"), true),
            (None, None, false),
            (Some("https://evil.example"), None, false),
            (Some("https://sub.mail.example"), Some("same-site"), false),
            (Some("http://mail.example"), None, false),
            (Some("null"), Some("cross-site"), false),
            (Some(own), Some("cross-site"), false),
            (None, Some("none"), false),
        ] {
            let mut all = headers(&[("host", "mail.example")]);
            origin.map(|value| all.insert(header::ORIGIN, value.parse().unwrap()));
            fetch.map(|value| all.insert(SEC_FETCH_SITE, value.parse().unwrap()));
            assert_eq!(site.sent_by_own_page(&all), fine, "{origin:?} {fetch:?}");
        }
    }

    #[test]
    fn only_a_named_proxy_is_believed() {
        let visitor = |proxies: &str, peer: &str, forwarded: &[(&'static str, &str)]| {
            Proxies::parse(proxies).unwrap().visitor(peer.parse().unwrap(), &headers(forwarded)).to_string()
        };
        let claim = [("x-forwarded-for", "198.51.100.7")];
        assert_eq!(visitor("", "203.0.113.5", &claim), "203.0.113.5");
        assert_eq!(visitor("172.30.46.0/24", "172.30.47.2", &claim), "172.30.47.2");
        assert_eq!(visitor("172.30.46.0/24", "172.30.46.2", &claim), "198.51.100.7");
        assert_eq!(visitor("172.30.46.0/24", "::ffff:172.30.46.2", &claim), "198.51.100.7");
        // The visitor made up the first address, the proxy added the second one.
        assert_eq!(visitor("127.0.0.1", "127.0.0.1", &[("x-forwarded-for", "1.1.1.1, 198.51.100.7")]), "198.51.100.7");
        // Two proxies, also in two headers.
        let chain = [("x-forwarded-for", "9.9.9.9"), ("x-forwarded-for", "2001:db8::7, 10.0.0.9")];
        assert_eq!(visitor("127.0.0.1, 10.0.0.0/8", "127.0.0.1", &chain), "2001:db8::7");
        assert_eq!(visitor("::1", "::1", &[("x-forwarded-for", "nonsense")]), "::1");
        assert_eq!(visitor("fd00::/8", "fd12::1", &claim), "198.51.100.7");
    }
}
