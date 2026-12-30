//! The two pages that the server draws itself, because the interface is not there: the end of a provider's
//! sign-in, and a visit under a wrong address. No scripts, nothing from the request.

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};

include!(concat!(env!("OUT_DIR"), "/texts.rs"));

const POLICY: HeaderValue = HeaderValue::from_static(
    "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
);

pub enum Page {
    /// The provider's sign-in page is done, the person can go back to Parcel.
    Returned,
    Refused,
    WrongAddress,
}

impl Page {
    pub fn answer(self, headers: &HeaderMap) -> Response {
        let wanted = headers.get(header::ACCEPT_LANGUAGE).and_then(|value| value.to_str().ok()).unwrap_or_default();
        let texts = pick(wanted, TEXTS);
        let (status, title, text) = match self {
            Self::Returned => (StatusCode::OK, texts.returned_title, texts.returned_text),
            Self::Refused => (StatusCode::BAD_REQUEST, texts.refused_title, texts.refused_text),
            Self::WrongAddress => (StatusCode::MISDIRECTED_REQUEST, texts.address_title, texts.address_text),
        };
        let page = include_str!("page.html")
            .replace("{language}", texts.language)
            .replace("{title}", &escaped(title))
            .replace("{text}", &escaped(text));
        (status, [(header::CONTENT_SECURITY_POLICY, POLICY)], Html(page)).into_response()
    }
}

/// The first language of the browser that Parcel has. The names are the ones of the locale files.
fn pick<'a>(wanted: &str, known: &'a [Texts]) -> &'a Texts {
    let base = |tag: &str| tag.split('-').next().unwrap_or_default().to_ascii_lowercase();
    let find = |tag: &str| {
        let tag = match tag.to_ascii_lowercase().as_str() {
            "zh-tw" | "zh-hk" | "zh-mo" => "zh-Hant",
            _ => tag,
        };
        let exact = known.iter().find(|texts| texts.language.eq_ignore_ascii_case(tag));
        exact.or_else(|| known.iter().find(|texts| base(texts.language) == base(tag)))
    };
    let tags = wanted.split(',').map(|part| part.split(';').next().unwrap_or_default().trim());
    tags.filter(|tag| !tag.is_empty()).find_map(find).or_else(|| find("en")).unwrap_or(&known[0])
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_browser_gets_its_language() {
        let texts = |language| Texts { language, ..TEXTS[0] };
        let known = ["de", "en", "pt-BR", "pt-PT", "zh-Hans", "zh-Hant"].map(texts);
        for (wanted, language) in [
            ("de-AT,de;q=0.9,en;q=0.8", "de"),
            ("fr, pt-pt;q=0.5", "pt-PT"),
            ("pt", "pt-BR"),
            ("zh-TW", "zh-Hant"),
            ("zh-CN", "zh-Hans"),
            ("fr", "en"),
            ("", "en"),
        ] {
            assert_eq!(pick(wanted, &known).language, language, "{wanted}");
        }
    }
}
