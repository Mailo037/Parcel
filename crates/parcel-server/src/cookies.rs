//! The two cookies of a browser. One opens Parcel. The other one only says that this browser was logged in
//! before, so that strangers who guess the password cannot make it wait.

use axum::http::{HeaderMap, HeaderValue, header};

use crate::address::Site;
use crate::login::{KNOWN_TIME, Pass, SESSION_TIME};

const SESSION: &str = "parcel-session";
const KNOWN: &str = "parcel-known";

pub fn session<'a>(site: &Site, headers: &'a HeaderMap) -> Option<&'a str> {
    find(site, headers, SESSION)
}

pub fn known<'a>(site: &Site, headers: &'a HeaderMap) -> Option<&'a str> {
    find(site, headers, KNOWN)
}

pub fn keep(site: &Site, pass: &Pass) -> [HeaderValue; 2] {
    [keep_session(site, &pass.session), cookie(site, KNOWN, &pass.known, KNOWN_TIME)]
}

pub fn keep_session(site: &Site, token: &str) -> HeaderValue {
    cookie(site, SESSION, token, SESSION_TIME)
}

pub fn drop_session(site: &Site) -> HeaderValue {
    cookie(site, SESSION, "", 0)
}

/// A name with `__Host-` can only be set by this very address and through an encrypted connection.
fn full_name(site: &Site, name: &str) -> String {
    if site.secure() { format!("__Host-{name}") } else { name.to_owned() }
}

fn cookie(site: &Site, name: &str, value: &str, seconds: i64) -> HeaderValue {
    let name = full_name(site, name);
    let secure = if site.secure() { "; Secure" } else { "" };
    HeaderValue::try_from(format!("{name}={value}; Path=/; Max-Age={seconds}; HttpOnly; SameSite=Strict{secure}"))
        .expect("tokens are plain letters")
}

fn find<'a>(site: &Site, headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let name = full_name(site, name);
    let all = headers.get_all(header::COOKIE).iter().filter_map(|value| value.to_str().ok());
    all.flat_map(|line| line.split(';')).find_map(|pair| pair.trim().strip_prefix(&name)?.strip_prefix('='))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_encrypted_address_gets_secure_cookies() {
        let public = Site::public("https://mail.example").unwrap();
        let here = Site::public("http://localhost").unwrap();
        let kept = "Path=/; Max-Age=2592000; HttpOnly; SameSite=Strict";
        assert_eq!(keep_session(&public, "abc"), format!("__Host-parcel-session=abc; {kept}; Secure"));
        assert_eq!(keep_session(&here, "abc"), format!("parcel-session=abc; {kept}"));

        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, "x-parcel-session=1; parcel-session=2; __Host-parcel-session=3".parse().unwrap());
        assert_eq!(session(&public, &headers), Some("3"));
        assert_eq!(session(&here, &headers), Some("2"));
        assert_eq!(known(&here, &headers), None);
    }
}
