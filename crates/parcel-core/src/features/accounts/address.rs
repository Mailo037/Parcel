//! A mail address that somebody typed.

use parcel_model::{ApiError, ApiResult};
use url::Host;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Address {
    pub local: String,
    /// Lower case and in the ASCII form that DNS and mail servers understand.
    pub domain: String,
    /// The domain as it was typed, for the name of the mailbox.
    typed: String,
}

impl Address {
    pub fn parse(text: &str) -> ApiResult<Self> {
        let bad = || ApiError::bad_request("not a mail address");
        let (local, typed) = text.trim().split_once('@').ok_or_else(bad)?;
        // Quoted names are legal and nobody has one. Without them nothing in here can end a header or a command.
        let odd = |c: char| c.is_whitespace() || c.is_control() || "<>()[]\\,;:\"@".contains(c);
        if local.is_empty() || local.len() > 64 || local.contains(odd) || typed.contains(['@', '%']) {
            return Err(bad());
        }
        let domain = host_name(typed).ok_or_else(bad)?;
        Ok(Self { local: local.into(), domain, typed: typed.to_lowercase() })
    }

    pub fn full(&self) -> String {
        format!("{}@{}", self.local, self.domain)
    }

    /// The same for every way to write the address of one mailbox. Gmail ignores dots and has two domains.
    pub fn mailbox(&self) -> String {
        let local = self.local.to_lowercase();
        match self.domain.as_str() {
            "gmail.com" | "googlemail.com" => format!("{}@gmail.com", local.replace('.', "")),
            domain => format!("{local}@{domain}"),
        }
    }

    /// `studio.example` and `mail.studio.co.uk` are both "Studio".
    pub fn domain_name(&self) -> String {
        const SECOND: [&str; 9] = ["ac", "co", "com", "edu", "gov", "ne", "net", "or", "org"];
        let mut labels: Vec<&str> = self.typed.split('.').collect();
        labels.pop();
        if labels.len() > 1 && labels.last().is_some_and(|label| SECOND.contains(label)) {
            labels.pop();
        }
        let mut letters = labels.last().copied().unwrap_or(&self.typed).chars();
        letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
    }
}

/// Checks the name of a server on the internet and brings it into its ASCII form. Bare IP addresses and
/// names without a dot are none.
pub(super) fn host_name(text: &str) -> Option<String> {
    let Ok(Host::Domain(name)) = Host::parse(text) else { return None };
    let good = |label: &str| {
        (1..=63).contains(&label.len())
            && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    (name.len() <= 253 && name.contains('.') && name.split('.').all(good)).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good_addresses_are_brought_into_form() {
        for (typed, full) in [
            ("ana@x.example", "ana@x.example"),
            ("  Ana.Bell+mail@X.Example\n", "Ana.Bell+mail@x.example"),
            ("ana@müller.example", "ana@xn--mller-kva.example"),
            ("jörg@x.example", "jörg@x.example"),
        ] {
            assert_eq!(Address::parse(typed).unwrap().full(), full, "{typed}");
        }
    }

    #[test]
    fn everything_else_is_refused() {
        for typed in [
            "",
            "ana",
            "@x.example",
            "ana@",
            "ana@@x.example",
            "ana@b@x.example",
            "ana@localhost",
            "ana@x..example",
            "ana@.example",
            "ana@x.example.",
            "ana@-x.example",
            "ana@x_y.example",
            "ana@127.0.0.1",
            "ana@0x7f.1",
            "ana@[::1]",
            "ana@x.example/path",
            "ana@x.example:993",
            "ana@x%2eexample",
            "ana bell@x.example",
            "ana\r\nBcc: b@x.example",
            "<ana@x.example>",
            "\"ana\"@x.example",
        ] {
            assert!(Address::parse(typed).is_err(), "{typed:?}");
        }
        assert!(Address::parse(&format!("{}@x.example", "a".repeat(65))).is_err());
        assert!(Address::parse(&format!("ana@{}example", "abcdefg.".repeat(40))).is_err());
    }

    #[test]
    fn one_mailbox_has_one_key() {
        let key = |typed: &str| Address::parse(typed).unwrap().mailbox();
        assert_eq!(key("Ana@X.example"), key("ana@x.example"));
        assert_eq!(key("ana.bell@googlemail.com"), key("AnaBell@gmail.com"));
        assert_ne!(key("ana.bell@x.example"), key("anabell@x.example"));
    }

    #[test]
    fn own_domains_give_a_name() {
        for (typed, name) in [
            ("a@studio.example", "Studio"),
            ("a@mail.studio.co.uk", "Studio"),
            ("a@co.example", "Co"),
            ("a@müller-söhne.example", "Müller-söhne"),
        ] {
            assert_eq!(Address::parse(typed).unwrap().domain_name(), name);
        }
    }
}
