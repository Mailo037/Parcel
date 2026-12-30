//! Handing a finished mail to the provider over SMTP.

use parcel_model::{ApiError, ServerSettings};

use crate::features::accounts::Proof;

/// What goes on the envelope, and the mail itself.
pub struct Letter<'a> {
    pub from: &'a str,
    /// Every recipient, also the hidden ones.
    pub to: &'a [String],
    /// The whole message with CRLF line ends.
    pub raw: &'a [u8],
}

/// Why a provider did not take a mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub error: ApiError,
    /// The recipients it refused.
    pub recipients: Vec<String>,
}

/// Everything is over there except the last word. Until [`Parting::finish`] the mail has not been sent.
pub struct Parting {}

impl Parting {
    /// Says the last word. An error with `send_unclear` means that the answer got lost and the mail may have left.
    pub async fn finish(self) -> Result<(), Refusal> {
        unimplemented!()
    }
}

/// Connects, signs in and hands over the whole mail except for the very end.
pub async fn hand_over(
    _servers: &ServerSettings,
    _proof: &Proof,
    _trusted: Option<&str>,
    _letter: Letter<'_>,
) -> Result<Parting, Refusal> {
    unimplemented!()
}
