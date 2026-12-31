//! Encrypted connections: public certificates, and single self-signed ones that the person agreed to.

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use parcel_model::{ApiError, ApiResult, Endpoint, ErrorCode};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, ClientConfig, DigitallySignedStruct, OtherError, RootCertStore, SignatureScheme};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};
use tokio_rustls::TlsConnector;

const CONNECT_LIMIT: Duration = Duration::from_secs(20);
/// So long an address of a server is tried alone before the next one is tried as well.
const HEAD_START: Duration = Duration::from_millis(300);

/// The only place that names the crypto library.
#[allow(deprecated)] // rustls deprecates ring's provider, because it has no post-quantum key exchange yet.
fn provider() -> Arc<CryptoProvider> {
    static PROVIDER: OnceLock<Arc<CryptoProvider>> = OnceLock::new();
    PROVIDER.get_or_init(|| Arc::new(rustls::crypto::ring::default_provider())).clone()
}

fn public_verifier() -> Arc<WebPkiServerVerifier> {
    static VERIFIER: OnceLock<Arc<WebPkiServerVerifier>> = OnceLock::new();
    VERIFIER
        .get_or_init(|| {
            let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider())
                .build()
                .expect("the built-in certificates load")
        })
        .clone()
}

fn config(verifier: Arc<dyn ServerCertVerifier>) -> ClientConfig {
    ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .expect("the provider supports the default protocols")
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth()
}

/// SHA-256 of a certificate as lower-case hex, the form that `trusted_certificate` holds.
pub fn fingerprint(certificate: &[u8]) -> String {
    Sha256::digest(certificate).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Accepts public certificates, and the one certificate with a fingerprint the person agreed to.
/// Remembers what was wrong with a refused one.
#[derive(Debug)]
struct Verifier {
    public: Arc<WebPkiServerVerifier>,
    trusted: Option<String>,
    refused: Mutex<Option<ApiError>>,
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let print = fingerprint(end_entity);
        if self.trusted.as_deref().is_some_and(|trusted| trusted.eq_ignore_ascii_case(&print)) {
            return Ok(ServerCertVerified::assertion());
        }
        self.public.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now).inspect_err(|error| {
            let error = match error {
                rustls::Error::InvalidCertificate(reason) if self_signed(reason) => {
                    ApiError::with(ErrorCode::CertificateUntrusted, print)
                }
                other => ApiError::with(ErrorCode::TlsFailed, other),
            };
            *self.refused.lock().unwrap() = Some(error);
        })
    }

    // These two prove that the server owns the key of its certificate, also for a self-signed one.
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.public.verify_tls12_signature(message, certificate, signature)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.public.verify_tls13_signature(message, certificate, signature)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.public.supported_verify_schemes()
    }
}

/// Nobody known vouches for the certificate. An expired one or one for another name is a different
/// problem, the person cannot wave that through.
fn self_signed(reason: &CertificateError) -> bool {
    match reason {
        CertificateError::UnknownIssuer => true,
        // Proton Mail Bridge uses its own authority as the certificate of the server.
        CertificateError::Other(OtherError(other)) => format!("{other:?}").contains("CaUsedAsEndEntity"),
        _ => false,
    }
}

pub trait Io: AsyncRead + AsyncWrite + Unpin + Send + std::fmt::Debug {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send + std::fmt::Debug> Io for T {}
/// A connection, whether it is encrypted already or not.
pub type Stream = Box<dyn Io>;

/// This computer itself. Only here a connection may stay without encryption.
pub fn is_this_computer(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Opens the bare connection. Encrypt it with [`encrypt`] before anything secret is sent.
pub async fn open(endpoint: &Endpoint) -> ApiResult<TcpStream> {
    let reach = async { race(by_turns(tokio::net::lookup_host((endpoint.host.as_str(), endpoint.port)).await?.collect())).await };
    let tcp = timeout(CONNECT_LIMIT, reach).await.map_err(|_| ApiError::new(ErrorCode::Timeout))?;
    let tcp = tcp.map_err(|error| match error.kind() {
        std::io::ErrorKind::NetworkDown | std::io::ErrorKind::NetworkUnreachable => ApiError::with(ErrorCode::Offline, error),
        _ => ApiError::with(ErrorCode::ServerUnreachable, error),
    })?;
    tcp.set_nodelay(true).map_err(|error| ApiError::with(ErrorCode::ServerUnreachable, error))?;
    Ok(tcp)
}

/// IPv4 and IPv6 take turns, because mostly one of the two does not work at all.
fn by_turns(found: Vec<SocketAddr>) -> Vec<SocketAddr> {
    let first = found.first().is_some_and(SocketAddr::is_ipv6);
    let (some, others): (Vec<_>, Vec<_>) = found.into_iter().partition(|address| address.is_ipv6() == first);
    (0..some.len().max(others.len())).flat_map(|turn| [some.get(turn), others.get(turn)]).flatten().copied().collect()
}

/// Connects to the address that answers first. Some networks lose every packet to an address without a word,
/// and the system would wait for that one until the time for all of them is over.
async fn race(addresses: Vec<SocketAddr>) -> std::io::Result<TcpStream> {
    let mut left = addresses.into_iter();
    let mut tries = FuturesUnordered::new();
    let mut refusal = std::io::ErrorKind::NotFound.into();
    loop {
        tries.extend(left.next().map(TcpStream::connect));
        tokio::select! {
            end = tries.next() => match end {
                Some(Ok(tcp)) => return Ok(tcp),
                Some(Err(error)) => refusal = error,
                None => return Err(refusal),
            },
            () = sleep(HEAD_START), if left.len() > 0 => {}
        }
    }
}

/// Turns a connection into an encrypted one. `trusted` is the fingerprint of a self-signed
/// certificate that the person agreed to.
pub async fn encrypt(plain: Stream, host: &str, trusted: Option<&str>) -> ApiResult<Stream> {
    let name =
        ServerName::try_from(host.to_owned()).map_err(|_| ApiError::with(ErrorCode::ServerUnreachable, "not a server name"))?;
    let verifier =
        Arc::new(Verifier { public: public_verifier(), trusted: trusted.map(str::to_owned), refused: Mutex::new(None) });
    let connector = TlsConnector::from(Arc::new(config(verifier.clone())));
    match timeout(CONNECT_LIMIT, connector.connect(name, plain)).await {
        Ok(Ok(stream)) => Ok(Box::new(stream)),
        Ok(Err(error)) => {
            let refused = verifier.refused.lock().unwrap().take();
            Err(refused.unwrap_or_else(|| ApiError::with(ErrorCode::TlsFailed, error)))
        }
        Err(_) => Err(ApiError::new(ErrorCode::Timeout)),
    }
}

/// For web requests of the engine: sign-in pages of providers and looking up mail servers.
/// Follows no redirects and gives up after 20 seconds.
pub fn http() -> ApiResult<reqwest::Client> {
    web().build().map_err(ApiError::internal)
}

/// Like [`http`], but only reaches public addresses. For names that somebody else chose, so that nobody
/// can use the server behind the website to look around in its own network.
///
/// A web address with a bare IP does not ask for a name and gets past this, refuse it before.
pub fn http_public() -> ApiResult<reqwest::Client> {
    // A proxy would look up the name itself, and nobody would check its answer.
    web().no_proxy().dns_resolver(PublicOnly).build().map_err(ApiError::internal)
}

/// For large downloads, such as a new version of Parcel. Follows up to five redirects, but only to addresses that
/// `allowed` accepts, and gives up when nothing arrives for 20 seconds instead of after a fixed time.
pub fn http_download(allowed: fn(&reqwest::Url) -> bool) -> ApiResult<reqwest::Client> {
    let redirects = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= 5 {
            attempt.error("too many redirects")
        } else if allowed(attempt.url()) {
            attempt.follow()
        } else {
            attempt.error("a redirect to a strange address")
        }
    });
    reqwest::Client::builder()
        .tls_backend_preconfigured(config(public_verifier()))
        .redirect(redirects)
        .connect_timeout(CONNECT_LIMIT)
        .read_timeout(CONNECT_LIMIT)
        .build()
        .map_err(ApiError::internal)
}

fn web() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .tls_backend_preconfigured(config(public_verifier()))
        .redirect(reqwest::redirect::Policy::none())
        .timeout(CONNECT_LIMIT)
        // Its own limit, so that `is_connect` tells a server out of reach from an answer that got lost.
        .connect_timeout(CONNECT_LIMIT)
}

/// Finds addresses as the system does and leaves out the ones that are not public. The connection goes
/// to an address from this list, so a second answer cannot change it after the check.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<_> =
                tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|address| is_public(address.ip())).collect();
            if found.is_empty() {
                return Err("the name has no public address".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

/// Whether an address belongs to the internet, and not to this computer or a network around it.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_multicast()
                || ip.is_documentation()
                || a == 0
                || a >= 240
                || (a == 100 && (64..128).contains(&b)) // shared by the customers of one provider
                || (a, b, c) == (192, 0, 0)
                || (a == 198 && (b == 18 || b == 19)))
        }
        IpAddr::V6(ip) => {
            let [a, b, c, d, e, f, g, h] = ip.segments();
            let inside = |high: u16, low: u16| {
                let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
                is_public(IpAddr::from([a, b, c, d]))
            };
            match a {
                // These carry an IPv4 address that the packet ends up at.
                0x64 if (b, c, d, e, f) == (0xff9b, 0, 0, 0, 0) => inside(g, h),
                0x2002 => inside(b, c),
                0x2001 if b == 0 || b == 0xdb8 => false,
                _ => (0x2000..0x4000).contains(&a),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_of_the_internet_are_public() {
        for ip in ["9.9.9.9", "172.32.0.1", "100.128.0.1", "2a00:1450::1", "64:ff9b::909:909", "2002:909:909::1"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "0.0.0.0",
            "10.1.2.3",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.1.1",
            "198.18.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "::ffff:9.9.9.9",
            "64:ff9b::a00:1",
            "2002:7f00:1::1",
            "2001:db8::1",
            "fc00::1",
            "fe80::1",
            "ff02::1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn both_kinds_of_addresses_take_turns() {
        let read = |text: &str| text.split(' ').map(|address| address.parse().unwrap()).collect::<Vec<SocketAddr>>();
        assert_eq!(by_turns(read("[::1]:1 [::2]:1 [::3]:1 1.1.1.1:1")), read("[::1]:1 1.1.1.1:1 [::2]:1 [::3]:1"));
        assert_eq!(by_turns(read("1.1.1.1:1 [::1]:1 [::2]:1")), read("1.1.1.1:1 [::1]:1 [::2]:1"));
        assert!(by_turns(vec![]).is_empty());
    }

    #[tokio::test]
    async fn a_silent_address_does_not_hold_up_the_others() {
        let open = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let good = open.local_addr().unwrap();
        let silent = silent().await;
        let start = tokio::time::Instant::now();
        assert_eq!(race(vec![silent.0, good]).await.unwrap().peer_addr().unwrap(), good);
        // One that refuses is over at once, and the last word counts when nobody answers.
        let closed = "127.0.0.1:1".parse().unwrap();
        assert_eq!(race(vec![closed, closed, good]).await.unwrap().peer_addr().unwrap(), good);
        assert_eq!(race(vec![closed]).await.unwrap_err().kind(), std::io::ErrorKind::ConnectionRefused);
        assert!(race(vec![]).await.is_err());
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    /// An address that does not answer: its list of visitors is full. Lives as long as the answer.
    async fn silent() -> (SocketAddr, tokio::net::TcpListener, Vec<tokio::task::JoinHandle<()>>) {
        let socket = tokio::net::TcpSocket::new_v4().unwrap();
        socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let listener = socket.listen(1).unwrap();
        let address = listener.local_addr().unwrap();
        let visit = || {
            tokio::spawn(async move {
                let _visitor = TcpStream::connect(address).await;
                std::future::pending().await
            })
        };
        let visitors = (0..4).map(|_| visit()).collect();
        sleep(Duration::from_millis(50)).await;
        (address, listener, visitors)
    }

    #[tokio::test]
    async fn a_name_that_leads_inside_is_not_followed() {
        let name = "localhost".parse().unwrap();
        assert!(PublicOnly.resolve(name).await.is_err());
        assert!(http_public().unwrap().get("https://localhost:1/").send().await.unwrap_err().is_connect());
    }
}
