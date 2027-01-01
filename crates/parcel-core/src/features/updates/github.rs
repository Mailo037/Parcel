//! The newest release on GitHub, asked politely, with the notes of every version in between.
//!
//! Without a login GitHub answers 60 questions an hour for each address, and a home network shares them. So Parcel
//! sends the tag of the last answer: an unchanged release then costs nothing. It reads how many questions are left,
//! and it waits as long as GitHub asks when there are none.

use std::cmp::Ordering;

use parcel_model::{ApiError, ErrorCode};
use reqwest::StatusCode;
use reqwest::header::{ACCEPT, ETAG, HeaderMap, IF_NONE_MATCH, RETRY_AFTER, USER_AGENT};
use serde::{Deserialize, Serialize};

use super::{is_newer, signature};

/// Fewer questions than this left, and Parcel waits until GitHub has new ones. Others in the same network need some too.
const FEW_LEFT: u32 = 5;
/// GitHub asks to wait at least a minute when it says nothing more.
const SHORTEST_WAIT: i64 = 60_000;
/// Notes longer than this are cut. They come from the changelog and are never that long.
const LONGEST_NOTES: usize = 6_000;
/// Versions between the one that runs and the newest whose notes are shown. Who skipped more reads the changelog.
const MOST_EARLIER: usize = 10;

/// A release as Parcel keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub version: String,
    pub notes: String,
    pub published: Option<String>,
    /// The file for this device. None when the release has none.
    pub file: Option<File>,
    /// The versions between the one that runs and this one, newest first.
    #[serde(default)]
    pub earlier: Vec<Note>,
}

/// What a version that was skipped brought.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub version: String,
    pub notes: String,
    pub published: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    /// Its name among the files of the release. Empty when a version of Parcel before signatures kept it.
    #[serde(default)]
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Lower-case hex of its SHA-256, when GitHub tells it.
    pub sha256: Option<String>,
    /// The address of the signed hashes of this release, see [`super::signature`].
    #[serde(default)]
    pub hashes: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    /// Nothing changed since the answer with this tag.
    Same,
    New {
        found: Box<Found>,
        tag: Option<String>,
    },
    /// There is no release yet.
    Nothing,
}

/// What GitHub said about the questions that are left.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    /// No question before this time, in milliseconds since 1970.
    pub wait_until: Option<i64>,
}

#[derive(Debug)]
pub struct Problem {
    pub error: ApiError,
    pub limit: Limit,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

impl Release {
    fn version(&self) -> String {
        self.tag_name.trim().trim_start_matches('v').to_owned()
    }

    fn notes(&self) -> String {
        cut(self.body.as_deref().unwrap_or_default().trim(), LONGEST_NOTES)
    }
}

#[derive(Deserialize)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    pub browser_download_url: String,
    /// `sha256:<hex>` for files that were uploaded since mid 2025.
    #[serde(default)]
    pub digest: Option<String>,
}

/// Asks for the latest releases, newest first. `version` is the one that runs, `pick` chooses the file for this device
/// among the files of the newest.
pub async fn latest(
    client: &reqwest::Client,
    address: &str,
    version: &str,
    tag: Option<&str>,
    now: i64,
    pick: impl Fn(&[Asset]) -> Option<&Asset>,
) -> Result<(Answer, Limit), Problem> {
    let mut request = client
        .get(address)
        .header(ACCEPT, "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28")
        .header(USER_AGENT, format!("Parcel/{version}"));
    if let Some(tag) = tag {
        request = request.header(IF_NONE_MATCH, tag);
    }
    let response = request.send().await.map_err(|error| Problem { error: lost(&error), limit: Limit::default() })?;
    let status = response.status();
    let limit = limit(response.headers(), status, now);
    let fail = |error: ApiError| Problem { error, limit };
    match status {
        StatusCode::NOT_MODIFIED => Ok((Answer::Same, limit)),
        StatusCode::NOT_FOUND => Ok((Answer::Nothing, limit)),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS if limit.wait_until.is_some() => {
            Err(fail(ApiError::with(ErrorCode::RateLimited, status)))
        }
        status if status.is_success() => {
            let tag = response.headers().get(ETAG).and_then(|value| value.to_str().ok()).map(str::to_owned);
            let releases: Vec<Release> = response.json().await.map_err(|error| fail(lost(&error)))?;
            let mut releases: Vec<Release> =
                releases.into_iter().filter(|release| !release.draft && !release.prerelease).collect();
            // GitHub sorts by the time of the tag. The numbers decide.
            releases.sort_by(|one, other| {
                match (is_newer(&one.version(), &other.version()), is_newer(&other.version(), &one.version())) {
                    (true, _) => Ordering::Less,
                    (_, true) => Ordering::Greater,
                    _ => Ordering::Equal,
                }
            });
            let mut releases = releases.into_iter();
            let Some(release) = releases.next() else { return Ok((Answer::Nothing, limit)) };
            let earlier = releases
                .filter(|earlier| is_newer(&earlier.version(), version) && is_newer(&release.version(), &earlier.version()))
                .take(MOST_EARLIER)
                .map(|earlier| Note {
                    version: earlier.version(),
                    notes: earlier.notes(),
                    published: earlier.published_at.clone(),
                })
                .collect();
            let file = pick(&release.assets).map(|asset| File {
                name: asset.name.clone(),
                url: asset.browser_download_url.clone(),
                size: asset.size,
                sha256: asset.digest.as_deref().and_then(|digest| digest.strip_prefix("sha256:")).map(str::to_ascii_lowercase),
                hashes: release
                    .assets
                    .iter()
                    .find(|asset| asset.name == signature::LIST)
                    .map(|asset| asset.browser_download_url.clone()),
            });
            let found =
                Found { version: release.version(), notes: release.notes(), published: release.published_at, file, earlier };
            Ok((Answer::New { found: Box::new(found), tag }, limit))
        }
        status => Err(fail(ApiError::internal(format!("GitHub answered {status}")))),
    }
}

/// Reads what GitHub says about its limit. A refusal without a word still means a minute of rest.
fn limit(headers: &HeaderMap, status: StatusCode, now: i64) -> Limit {
    let number = |name| headers.get(name).and_then(|value| value.to_str().ok()).and_then(|text| text.trim().parse::<i64>().ok());
    let after = number(RETRY_AFTER.as_str()).map(|seconds| now + seconds.max(0) * 1000);
    let left = number("x-ratelimit-remaining");
    let reset = number("x-ratelimit-reset").map(|seconds| seconds * 1000).filter(|reset| *reset > now);
    let empty = left.is_some_and(|left| left < FEW_LEFT.into()).then_some(reset).flatten();
    let refused = matches!(status, StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS);
    let wait_until = match (after, empty) {
        (Some(after), Some(empty)) => Some(after.max(empty)),
        (one, other) => one.or(other),
    };
    // A 403 without any of this is a refusal of another kind, for example a blocked address.
    let wait_until = match wait_until {
        Some(until) if refused => Some(until.max(now + SHORTEST_WAIT)),
        None if refused && left == Some(0) => Some(now + SHORTEST_WAIT),
        other => other,
    };
    Limit { wait_until }
}

/// The connection did not work. What went wrong is for the log only.
pub fn lost(error: &reqwest::Error) -> ApiError {
    let code = if error.is_timeout() { ErrorCode::Timeout } else { ErrorCode::Offline };
    ApiError::with(code, error)
}

fn cut(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use reqwest::header::HeaderValue;

    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(*name, HeaderValue::from_str(value).unwrap());
        }
        map
    }

    #[test]
    fn github_is_asked_to_wait_for() {
        let now = 1_000_000;
        // Plenty left.
        let plenty = headers(&[("x-ratelimit-remaining", "50"), ("x-ratelimit-reset", "2000")]);
        assert_eq!(limit(&plenty, StatusCode::OK, now).wait_until, None);
        // Few left: the others in the same network get the rest.
        let few = headers(&[("x-ratelimit-remaining", "2"), ("x-ratelimit-reset", "2000")]);
        assert_eq!(limit(&few, StatusCode::OK, now).wait_until, Some(2_000_000));
        // None left.
        let none = headers(&[("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "5000")]);
        assert_eq!(limit(&none, StatusCode::FORBIDDEN, now).wait_until, Some(5_000_000));
        // Retry-After counts in seconds, and never less than a minute after a refusal.
        assert_eq!(limit(&headers(&[("retry-after", "120")]), StatusCode::TOO_MANY_REQUESTS, now).wait_until, Some(1_120_000));
        assert_eq!(limit(&headers(&[("retry-after", "1")]), StatusCode::TOO_MANY_REQUESTS, now).wait_until, Some(1_060_000));
        // A reset in the past is no reason to wait.
        let old = headers(&[("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "10")]);
        assert_eq!(limit(&old, StatusCode::FORBIDDEN, now).wait_until, Some(now + SHORTEST_WAIT));
        // A refusal for another reason.
        assert_eq!(limit(&HeaderMap::new(), StatusCode::FORBIDDEN, now).wait_until, None);
    }

    #[test]
    fn long_notes_are_cut() {
        assert_eq!(cut("äöü", 2), "äö…");
        assert_eq!(cut("abc", 3), "abc");
    }
}
