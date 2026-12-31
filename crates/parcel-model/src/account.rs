use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ErrorCode;

pub type AccountId = String;

/// A connected mailbox as the interface sees it. Never holds a secret.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Account {
    pub id: AccountId,
    /// The name the person gave it, for example "Studio".
    pub name: String,
    pub address: String,
    /// The name that recipients see next to the address. May be empty.
    pub sender_name: String,
    /// Id of an entry of `accounts.providers`, or "other".
    pub provider: String,
    pub stamp: Stamp,
    /// The colour of the mailbox: its stamp, and the app while only its mail is shown.
    pub color: Color,
    pub state: AccountState,
    /// Unread mail in the inbox.
    #[ts(type = "number")]
    pub unread: u32,
}

/// The picture and the paper colour of a mailbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum Stamp {
    Home,
    Private,
    Studio,
    Club,
    Other,
    Work,
    Family,
    Travel,
    /// The logo of the provider, or the initials of the mailbox when Parcel has no logo for it.
    Logo,
    /// The initials of the mailbox's name.
    Letter,
}

impl Stamp {
    /// The stamps with a picture, in the order new mailboxes get them.
    pub const PICTURES: [Stamp; 8] =
        [Stamp::Home, Stamp::Private, Stamp::Studio, Stamp::Club, Stamp::Other, Stamp::Work, Stamp::Family, Stamp::Travel];
}

/// The colour of a mailbox. The interface has a paper, a line and an ink for each, in light and dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum Color {
    Blue,
    Teal,
    Violet,
    Green,
    Orange,
    Rose,
    Sky,
    Amber,
    Plum,
    Red,
    Lime,
    Slate,
}

impl Color {
    /// All colours, in the order new mailboxes get them.
    pub const ALL: [Color; 12] = [
        Color::Blue,
        Color::Teal,
        Color::Violet,
        Color::Green,
        Color::Orange,
        Color::Rose,
        Color::Sky,
        Color::Amber,
        Color::Plum,
        Color::Red,
        Color::Lime,
        Color::Slate,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum AccountState {
    /// First download or a refresh is running.
    Syncing,
    /// Everything is up to date and new mail arrives by itself.
    Ready,
    /// No connection right now. Parcel tries again by itself.
    Offline,
    /// The provider refused the saved sign-in. The person has to sign in again.
    SignInNeeded,
    /// Something else keeps failing.
    Failed { code: ErrorCode },
}

/// How a person proves to a provider that the mailbox is theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum SignInKind {
    /// The normal password of the mailbox.
    Password,
    /// A separate password that the person creates in the provider's settings.
    AppPassword,
    /// The provider's own sign-in page.
    Oauth,
    /// The user name and password that Proton Mail Bridge shows.
    Bridge,
}

/// A provider that Parcel knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Provider {
    pub id: String,
    /// A proper name, the same in every language.
    pub name: String,
    /// Shown as a tile when a mailbox is added. The others are found by address.
    pub featured: bool,
    /// Ways to sign in that work in this build on this platform, best one first.
    /// Empty means that the provider cannot be connected from here.
    pub sign_in: Vec<SignInKind>,
    /// Address endings that belong to this provider.
    pub domains: Vec<String>,
    /// Page of the provider where an app password is created.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub app_password_url: Option<String>,
    /// Page of the provider that explains how to switch on IMAP or what else is needed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub help_url: Option<String>,
    /// IMAP is off by default and has to be switched on at the provider first.
    pub imap_off_by_default: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "types.gen.ts")]
pub enum Security {
    /// Encrypted from the first byte.
    Tls,
    /// Starts plain and switches to encryption before anything secret is sent.
    Starttls,
    /// Never encrypted. Only allowed for this computer itself.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Endpoint {
    pub host: String,
    pub port: u16,
    pub security: Security,
}

/// Where a mailbox is read (IMAP) and where its mail is sent (SMTP).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct ServerSettings {
    pub imap: Endpoint,
    pub smtp: Endpoint,
    /// What the server wants as user name. Often the whole address.
    pub user_name: String,
    /// Only there when sending needs another user name than reading, as at iCloud.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub smtp_user_name: Option<String>,
}

impl ServerSettings {
    /// The user name for sending.
    pub fn smtp_user(&self) -> &str {
        self.smtp_user_name.as_deref().unwrap_or(&self.user_name)
    }
}

/// Parameters of `accounts.discover`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct DiscoverAccount {
    pub address: String,
}

/// What Parcel found out about an address before anybody typed a password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct Discovery {
    /// Id of a known provider, or "other".
    pub provider: String,
    /// Missing when nothing was found. Then the person has to enter the servers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub servers: Option<ServerSettings>,
    /// Somebody in the network could have made the servers up. The person has to see them before the
    /// password goes there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub unsure: bool,
    pub sign_in: Vec<SignInKind>,
}

/// Parameters of `accounts.add`: checks the sign-in, saves the mailbox and starts the first download.
/// The answer is an [`Account`].
#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct AddAccount {
    pub provider: String,
    pub address: String,
    pub password: String,
    /// Only needed when the provider is not known or the person changed the servers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub servers: Option<ServerSettings>,
    /// The fingerprint from `certificate_untrusted` that the person agreed to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub trust_certificate: Option<String>,
}

/// Parameters of `accounts.sign_in`: a new password for a mailbox that is connected already.
#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct SignInAgain {
    pub id: AccountId,
    pub password: String,
    /// The fingerprint from `certificate_untrusted` that the person agreed to, when the server has a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub trust_certificate: Option<String>,
}

/// Parameters of `accounts.oauth_start`. The answer is an [`OauthPage`].
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct OauthStart {
    pub provider: String,
    /// Fills in the address on the sign-in page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub address: Option<String>,
    /// Set to sign in again to a mailbox that is connected already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<AccountId>,
}

/// The interface opens `url`. The end arrives as an `oauth_done` or `oauth_failed` event with the same `flow`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct OauthPage {
    pub flow: String,
    pub url: String,
}

/// Parameters of `accounts.oauth_cancel`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct OauthCancel {
    pub flow: String,
}

/// Parameters of `accounts.oauth_answer`: what the sign-in page sent back to the website. The app
/// listens for it by itself. The end arrives as an event, as always.
#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct OauthAnswer {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
}

/// Parameters of `accounts.update`. Fields that are left out stay as they are.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct UpdateAccount {
    pub id: AccountId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sender_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stamp: Option<Stamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub color: Option<Color>,
}

/// Parameters of `accounts.remove`. The mail stays at the provider.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "types.gen.ts")]
pub struct RemoveAccount {
    pub id: AccountId,
}

// Passwords and codes must not reach a log by accident.
impl std::fmt::Debug for AddAccount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddAccount").field("provider", &self.provider).field("servers", &self.servers).finish_non_exhaustive()
    }
}

impl std::fmt::Debug for SignInAgain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignInAgain").field("id", &self.id).finish_non_exhaustive()
    }
}

impl std::fmt::Debug for OauthAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OauthAnswer").field("error", &self.error).finish_non_exhaustive()
    }
}
