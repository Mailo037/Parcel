//! The way out for Microsoft mailboxes that do not let apps send over SMTP.

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use parcel_model::{ApiError, ApiResult, ErrorCode};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Client, Request};
use serde_json::Value;

use super::smtp::{Parting, Refusal};
use super::tls;

const SEND_MAIL: &str = "https://graph.microsoft.com/v1.0/me/sendMail";
/// The most that is read of an error.
const ANSWER_SIZE: usize = 64 * 1024;

/// A mail that is ready to be posted.
pub(super) struct Mail {
    client: Client,
    request: Request,
}

/// Gets everything ready. Nothing goes out before [`Parting::finish`].
///
/// `token` is an access token for `https://graph.microsoft.com/Mail.Send`, the one for SMTP does not work here.
/// Graph finds the recipients only in the headers of the mail, so `raw` must hold its `Bcc` header.
pub fn hand_over(token: &str, raw: &[u8]) -> Result<Parting, Refusal> {
    Ok(Parting::by_graph(Mail::new(SEND_MAIL, token, raw)?))
}

impl Mail {
    fn new(address: &str, token: &str, raw: &[u8]) -> ApiResult<Self> {
        let body = BASE64.encode(raw);
        // One minute, and as long as a slow line needs: 32 KB a second.
        let limit = Duration::from_secs(60 + body.len() as u64 / (32 * 1024));
        let post = tls::http()?.post(address).timeout(limit).bearer_auth(token).header(CONTENT_TYPE, "text/plain").body(body);
        let (client, request) = post.build_split();
        Ok(Self { client, request: request.map_err(ApiError::internal)? })
    }

    pub(super) async fn finish(self) -> ApiResult<()> {
        let mut answer = self.client.execute(self.request).await.map_err(|error| {
            let code = if error.is_connect() { ErrorCode::Offline } else { ErrorCode::SendUnclear };
            ApiError::with(code, error)
        })?;
        let status = answer.status();
        if status.is_success() {
            return Ok(());
        }
        let mut body = vec![];
        while let Ok(Some(piece)) = answer.chunk().await {
            body.extend_from_slice(&piece);
            if body.len() > ANSWER_SIZE {
                break;
            }
        }
        let body: Value = serde_json::from_slice(&body).unwrap_or_default();
        let name = body["error"]["code"].as_str().unwrap_or_default();
        Err(ApiError::with(meaning(status.as_u16(), name), format!("{status} {name}")))
    }
}

/// What a refusal means, by its status and the name that Graph gives it.
fn meaning(status: u16, name: &str) -> ErrorCode {
    match (status, name) {
        (_, "ErrorSendAsDenied") => ErrorCode::SenderRefused,
        (_, "ErrorInvalidRecipients") => ErrorCode::RecipientInvalid,
        // The person has not allowed Parcel to send mail.
        (401, _) | (403, "ErrorAccessDenied") => ErrorCode::SignInFailed,
        (403, _) | (_, "MailboxNotEnabledForRESTAPI") => ErrorCode::SendingDisabled,
        (413, _) | (_, "ErrorMessageSizeExceeded") => ErrorCode::TooLarge,
        (429 | 500 | 503, _) => ErrorCode::ProviderBusy,
        // The server in front of Graph has lost the answer.
        (502 | 504, _) => ErrorCode::SendUnclear,
        _ => ErrorCode::SendRefused,
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;

    use super::*;

    /// Takes one request, answers it and gives back what it read. An empty answer hangs up.
    async fn server(answer: &'static str) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/me/sendMail", listener.local_addr().unwrap());
        let request = tokio::spawn(async move {
            let (mut tcp, _) = listener.accept().await.unwrap();
            let mut request = String::new();
            let mut piece = [0; 1024];
            while !request.ends_with("SGVsbG8=") {
                let length = tcp.read(&mut piece).await.unwrap();
                request += std::str::from_utf8(&piece[..length]).unwrap();
            }
            tcp.write_all(answer.as_bytes()).await.unwrap();
            request
        });
        (address, request)
    }

    async fn send(address: &str) -> Result<(), Refusal> {
        Parting::by_graph(Mail::new(address, "t", b"Hello").unwrap()).finish().await.map(|_| ())
    }

    #[tokio::test]
    async fn a_mail_is_posted_in_the_last_step() {
        let (address, request) = server("HTTP/1.1 202 Accepted\r\ncontent-length: 0\r\n\r\n").await;
        let parting = Parting::by_graph(Mail::new(&address, "t", b"Hello").unwrap());
        assert!(!request.is_finished());
        parting.finish().await.unwrap();
        let request = request.await.unwrap();
        assert!(request.starts_with("POST /me/sendMail HTTP/1.1\r\n"), "{request}");
        assert!(request.contains("authorization: Bearer t\r\n") && request.contains("content-type: text/plain\r\n"), "{request}");
    }

    #[tokio::test]
    async fn a_lost_connection_is_only_unclear_after_connecting() {
        let (address, _) = server("").await;
        assert_eq!(send(&address).await.unwrap_err().error.code, ErrorCode::SendUnclear);

        let nobody = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap();
        assert_eq!(send(&format!("http://{nobody}")).await.unwrap_err().error.code, ErrorCode::Offline);
        assert!(hand_over("a\nb", b"").is_err());
    }

    #[tokio::test]
    async fn a_refusal_says_why() {
        let (address, _) = server(concat!(
            "HTTP/1.1 403 Forbidden\r\ncontent-length: 74\r\n\r\n",
            r#"{"error":{"code":"ErrorSendAsDenied","message":"ana@x.example may not."}}"#,
            "\n"
        ))
        .await;
        let error = send(&address).await.unwrap_err().error;
        assert_eq!(error, ApiError::with(ErrorCode::SenderRefused, "403 Forbidden ErrorSendAsDenied"));

        for (status, name, code) in [
            (401, "InvalidAuthenticationToken", ErrorCode::SignInFailed),
            (403, "ErrorAccessDenied", ErrorCode::SignInFailed),
            (403, "ErrorAccountSuspend", ErrorCode::SendingDisabled),
            (413, "", ErrorCode::TooLarge),
            (429, "ErrorExceededMessageLimit", ErrorCode::ProviderBusy),
            (503, "", ErrorCode::ProviderBusy),
            (504, "", ErrorCode::SendUnclear),
            (400, "ErrorMimeContentInvalidBase64String", ErrorCode::SendRefused),
        ] {
            assert_eq!(meaning(status, name), code, "{status} {name}");
        }
    }
}
