//! The second connection of a mailbox. It does nothing but wait for news in the inbox.

use std::sync::atomic::{AtomicBool, Ordering};

use parcel_model::{AccountId, ApiError, ApiResult};
use tokio::sync::mpsc::UnboundedSender;

use super::keeper::{Ask, Shared};
use super::mailbox::Pause;
use super::wire;
use crate::net::imap;

/// Asks for a look whenever something happens in the inbox. `watching` tells whether that works right now,
/// without it the inbox is looked at from time to time. Never ends while the server can do it.
pub async fn watch(shared: &Shared, account: &AccountId, line: &UnboundedSender<Ask>, watching: &AtomicBool) {
    let mut pause = Pause::new(&shared.pace);
    loop {
        let result = wait_for_news(shared, account, line, watching, &mut pause).await;
        watching.store(false, Ordering::Relaxed);
        match result {
            Ok(()) => return,
            Err(error) => {
                tracing::debug!(%account, %error, "the connection that waits for new mail ended");
                // Mail may have come before the next one is ready.
                let _ = line.send(Ask::Look(None));
                tokio::time::sleep(pause.next()).await;
            }
        }
    }
}

/// Returns when the server cannot tell about news.
async fn wait_for_news(
    shared: &Shared,
    account: &AccountId,
    line: &UnboundedSender<Ask>,
    watching: &AtomicBool,
    pause: &mut Pause,
) -> ApiResult<()> {
    let access = shared.mailboxes.access(account).await?;
    let mut session = imap::sign_in(&access.servers, &access.proof, access.trusted_certificate.as_deref()).await?;
    let can = wire::greet(&mut session, access.needs_id).await?;
    if !can.idle {
        return Ok(());
    }
    wire::open(&mut session, "INBOX", can).await?.map_err(|refusal| refusal.error)?;
    let started = tokio::time::Instant::now();
    let look = || {
        let _ = line.send(Ask::Look(None));
    };
    look();
    loop {
        watching.store(true, Ordering::Relaxed);
        let result: Result<(), ApiError> = imap::idle(&mut session, shared.pace.idle, look).await;
        if started.elapsed() > shared.pace.steady {
            pause.reset();
        }
        result?;
    }
}
