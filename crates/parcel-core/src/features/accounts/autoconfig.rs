//! Reads the file in which a provider describes its mail servers (Mozilla autoconfig).
//!
//! It comes from strangers. Whatever is not needed is skipped, a document type or an unknown entity ends it.

use parcel_model::{Endpoint, Security, ServerSettings};
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, escape};

use super::address::{Address, host_name};
use super::providers::set_smtp_user;

/// Real files are four levels deep.
const DEPTH: usize = 12;
const FIELD: usize = 300;

/// The first encrypted IMAP server and the first encrypted SMTP server of the file. They are in the
/// provider's order of preference.
pub(super) fn servers(xml: &str, address: &Address) -> Option<ServerSettings> {
    let mut reader = Reader::from_str(xml);
    let mut path: Vec<String> = vec![];
    let (mut imap, mut smtp) = (None, None);
    let mut draft = Draft::default();
    while imap.is_none() || smtp.is_none() {
        match reader.read_event().ok()? {
            Event::Start(tag) => {
                path.push(tag.local_name().as_ref().to_owned());
                if path.len() > DEPTH {
                    return None;
                }
                if path.len() == 3 {
                    draft = Draft { kind: kind(&tag), ..Draft::default() };
                }
            }
            Event::End(_) => {
                let place: Vec<&str> = path.iter().map(String::as_str).collect();
                match (place.as_slice(), draft.kind.as_str()) {
                    (["clientConfig", "emailProvider", "incomingServer"], "imap") => imap = imap.or(draft.finish(address)),
                    (["clientConfig", "emailProvider", "outgoingServer"], "smtp") => smtp = smtp.or(draft.finish(address)),
                    // Only the first provider counts.
                    (["clientConfig", "emailProvider"], _) => break,
                    _ => {}
                }
                path.pop();
            }
            Event::Text(text) => draft.add(&path, &text)?,
            Event::CData(text) => draft.add(&path, &text)?,
            Event::GeneralRef(name) => {
                let char = name.resolve_char_ref().ok()?.map(String::from);
                draft.add(&path, &char.or_else(|| escape::resolve_xml_entity(&name).map(str::to_owned))?)?;
            }
            Event::DocType(_) => return None,
            Event::Eof => break,
            _ => {}
        }
    }
    let ((imap, user_name), (smtp, smtp_user)) = (imap?, smtp?);
    let mut servers = ServerSettings { imap, smtp, user_name, smtp_user_name: None };
    set_smtp_user(&mut servers, smtp_user);
    Some(servers)
}

fn kind(tag: &BytesStart<'_>) -> String {
    tag.try_get_attribute("type").ok().flatten().map(|kind| kind.value.into_owned()).unwrap_or_default()
}

/// A server while it is being read.
#[derive(Default)]
struct Draft {
    kind: String,
    host: String,
    port: String,
    socket: String,
    user: String,
}

impl Draft {
    /// Nothing means that the file is not worth reading on.
    fn add(&mut self, path: &[String], text: &str) -> Option<()> {
        let [_, _, _, field] = path else { return Some(()) };
        let field = match field.as_str() {
            "hostname" => &mut self.host,
            "port" => &mut self.port,
            "socketType" => &mut self.socket,
            "username" => &mut self.user,
            _ => return Some(()),
        };
        field.push_str(text);
        (field.len() <= FIELD).then_some(())
    }

    fn finish(&self, address: &Address) -> Option<(Endpoint, String)> {
        let security = match self.socket.trim() {
            "SSL" => Security::Tls,
            "STARTTLS" => Security::Starttls,
            _ => return None,
        };
        let host = host_name(&self.host.trim().replace("%EMAILDOMAIN%", &address.domain))?;
        let port = self.port.trim().parse().ok().filter(|port| *port > 0)?;
        let user = match self.user.trim() {
            "" => address.full(),
            pattern => pattern
                .replace("%EMAILADDRESS%", &address.full())
                .replace("%EMAILLOCALPART%", &address.local)
                .replace("%EMAILDOMAIN%", &address.domain),
        };
        (!user.contains(char::is_control)).then_some((Endpoint { host, port, security }, user))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(xml: &str) -> Option<ServerSettings> {
        servers(xml, &Address::parse("ana@x.example").unwrap())
    }

    fn server(tag: &str, kind: &str, host: &str, port: &str, socket: &str, user: &str) -> String {
        format!(
            "<{tag} type=\"{kind}\"><hostname>{host}</hostname><port>{port}</port><socketType>{socket}</socketType>
             <authentication>password-cleartext</authentication><username>{user}</username></{tag}>"
        )
    }

    fn file(servers: &[String]) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<clientConfig version=\"1.1\">
             <emailProvider id=\"x.example\"><domain>x.example</domain><displayName>X &amp; Y</displayName>{}</emailProvider>
             <oAuth2><issuer>login.x.example</issuer></oAuth2></clientConfig>",
            servers.concat()
        )
    }

    fn smtp() -> String {
        server("outgoingServer", "smtp", "smtp.x.example", "587", "STARTTLS", "%EMAILADDRESS%")
    }

    #[test]
    fn takes_the_first_encrypted_servers() {
        let found = read(&file(&[
            server("incomingServer", "pop3", "pop.x.example", "995", "SSL", "%EMAILADDRESS%"),
            server("incomingServer", "imap", "old.x.example", "143", "plain", "%EMAILADDRESS%"),
            server("incomingServer", "imap", " imap.%EMAILDOMAIN%\n", "993", "SSL", "%EMAILLOCALPART%"),
            server("incomingServer", "imap", "second.x.example", "143", "STARTTLS", "%EMAILADDRESS%"),
            smtp(),
        ]))
        .unwrap();
        assert_eq!(found.imap, Endpoint { host: "imap.x.example".into(), port: 993, security: Security::Tls });
        assert_eq!(found.smtp, Endpoint { host: "smtp.x.example".into(), port: 587, security: Security::Starttls });
        assert_eq!((found.user_name.as_str(), found.smtp_user()), ("ana", "ana@x.example"));
    }

    #[test]
    fn a_file_without_a_usable_server_is_none() {
        let imap = |host, port, socket, user| file(&[server("incomingServer", "imap", host, port, socket, user), smtp()]);
        assert!(read(&imap("imap.x.example", "993", "SSL", "%EMAILADDRESS%")).is_some());
        assert!(read(&imap("imap.x.example", "143", "plain", "%EMAILADDRESS%")).is_none());
        for host in ["", "localhost", "127.0.0.1", "[::1]", "10.0.0.1", "imap.x.example:1", "a b.example"] {
            assert!(read(&imap(host, "993", "SSL", "%EMAILADDRESS%")).is_none(), "{host}");
        }
        for port in ["", "0", "-1", "65536", "x"] {
            assert!(read(&imap("imap.x.example", port, "SSL", "%EMAILADDRESS%")).is_none(), "{port}");
        }
        assert!(read(&imap("imap.x.example", "993", "SSL", "a&#13;&#10;b")).is_none());
        assert!(read(&file(&[smtp()])).is_none());
        assert!(read("<!doctype html><html><body>Not found</body></html>").is_none());
        assert!(read("").is_none());
        assert!(read("{\"no\": \"xml\"}").is_none());
    }

    #[test]
    fn servers_outside_their_place_do_not_count() {
        let imap = server("incomingServer", "imap", "imap.x.example", "993", "SSL", "%EMAILADDRESS%");
        assert!(read(&format!("<clientConfig>{imap}{}</clientConfig>", smtp())).is_none());
        assert!(read(&format!("<clientConfig><webMail>{imap}{}</webMail></clientConfig>", smtp())).is_none());
    }

    #[test]
    fn hostile_files_end_early() {
        let good = file(&[server("incomingServer", "imap", "&host;", "993", "SSL", "%EMAILADDRESS%"), smtp()]);
        assert!(read(&good).is_none(), "an unknown entity");

        let bomb = "<!DOCTYPE clientConfig [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;\">
                    <!ENTITY host \"&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;\">]>";
        assert!(read(&good.replace("<clientConfig", &format!("{bomb}<clientConfig"))).is_none(), "entity expansion");

        let outside = "<!DOCTYPE clientConfig [<!ENTITY host SYSTEM \"file:///etc/hostname\">]>";
        assert!(read(&good.replace("<clientConfig", &format!("{outside}<clientConfig"))).is_none(), "a local file");

        assert!(read(&"<a>".repeat(1_000_000)).is_none(), "very deep");
        let long = file(&[server("incomingServer", "imap", &"a".repeat(1_000_000), "993", "SSL", "x"), smtp()]);
        assert!(read(&long).is_none(), "very long");
        assert!(read("<clientConfig><emailProvider><incomingServer type=\"imap\"><hostname>").is_none(), "cut off");
    }
}
