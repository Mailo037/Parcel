use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Why something did not work. The interface turns the code into a sentence in the
/// person's language, so nothing in here is ever shown as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum ErrorCode {
    /// The parameters do not fit the method.
    BadRequest,
    /// The method, mail or mailbox does not exist.
    NotFound,
    /// The website needs a login first.
    LoginNeeded,
    /// No connection to the network or to the provider.
    Offline,
    /// The provider took too long to answer.
    Timeout,
    /// No mail server is known for this address. The person has to enter it.
    ServerUnknown,
    /// The server name does not exist or refuses connections.
    ServerUnreachable,
    /// A secure connection was not possible.
    TlsFailed,
    /// The certificate is self-signed. `detail` holds its SHA-256 fingerprint.
    CertificateUntrusted,
    /// The provider refused the address or the password.
    SignInFailed,
    /// The provider wants an app password instead of the normal one.
    AppPasswordNeeded,
    /// IMAP is switched off in the settings of the mailbox.
    ImapDisabled,
    /// This build has no client ID for the provider's own sign-in page.
    OauthNotConfigured,
    /// The sign-in page reported an error or the answer did not fit.
    OauthFailed,
    /// The person closed or refused the sign-in page.
    OauthCancelled,
    /// Proton Mail Bridge does not answer on this computer.
    BridgeNotRunning,
    /// The mailbox is connected already.
    AlreadyConnected,
    /// This works only on another platform, for example Bridge on a phone.
    Unsupported,
    /// No app on this device opens this kind of file.
    NoApp,
    /// The mail has no recipient.
    RecipientMissing,
    /// An address of the mail cannot be read.
    RecipientInvalid,
    /// The provider refused a recipient.
    RecipientRefused,
    /// The provider does not send one mail to so many people.
    TooManyRecipients,
    /// The mailbox that the mail leaves from is not connected any more.
    SenderMissing,
    /// The provider does not let this mailbox send with this address.
    SenderRefused,
    /// The provider does not let other apps send from this mailbox.
    SendingDisabled,
    /// The mail or its files are larger than the provider allows.
    TooLarge,
    /// The provider does not take mail right now, for example because too many were sent.
    ProviderBusy,
    /// The provider refused the mail for another reason.
    SendRefused,
    /// The connection broke at the last moment. Nobody knows whether the mail left.
    SendUnclear,
    /// It is too late, the mail is on its way.
    AlreadySent,
    /// A server got too many requests and asked Parcel to wait. Parcel tries again later by itself.
    RateLimited,
    /// A download did not arrive whole or was changed on the way. It was thrown away.
    DownloadDamaged,
    /// The local database or the credential store failed.
    Storage,
    /// Anything else. `detail` is for the log.
    Internal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[error("{code:?}{}", detail.as_deref().map(|d| format!(": {d}")).unwrap_or_default())]
#[ts(export, export_to = "types.gen.ts")]
pub struct ApiError {
    pub code: ErrorCode,
    /// Technical detail for the log. Must never hold a password, a token or mail content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
}

impl ApiError {
    pub fn new(code: ErrorCode) -> Self {
        Self { code, detail: None }
    }

    pub fn with(code: ErrorCode, detail: impl std::fmt::Display) -> Self {
        Self { code, detail: Some(detail.to_string()) }
    }

    pub fn internal(detail: impl std::fmt::Display) -> Self {
        Self::with(ErrorCode::Internal, detail)
    }

    pub fn storage(detail: impl std::fmt::Display) -> Self {
        Self::with(ErrorCode::Storage, detail)
    }

    pub fn bad_request(detail: impl std::fmt::Display) -> Self {
        Self::with(ErrorCode::BadRequest, detail)
    }

    pub fn not_found(detail: impl std::fmt::Display) -> Self {
        Self::with(ErrorCode::NotFound, detail)
    }
}

impl From<ErrorCode> for ApiError {
    fn from(code: ErrorCode) -> Self {
        Self::new(code)
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
