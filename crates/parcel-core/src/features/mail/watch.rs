//! The second connection of a mailbox. It does nothing but wait for news in the inbox.

use std::sync::atomic::{AtomicBool, Ordering};

use parcel_model::{AccountId, ApiError, ApiResult};
use tokio::sync::mpsc::UnboundedSender;

use super::keeper::{Ask, Shared};
use super::mailbox::{Pause, sign_in_refused};
use super::wire;
use crate::net::imap;

/// Asks for a look whenever something happens in the inbox. `watching` tells whether that works right now,
/// without it the inbox is looked at from time to time. Only ends when the server cannot do it, or with an
/// error when it refuses the sign-in. Another try could lock the account.
pub async fn watch(shared: &Shared, account: &AccountId, line: &UnboundedSender<Ask>, watching: &AtomicBool) -> ApiResult<()> {
    let mut pause = Pause::to_connect(&shared.pace);
    loop {
        let result = wait_for_news(shared, account, line, watching, &mut pause).await;
        watching.store(false, Ordering::Relaxed);
        match result {
            Ok(()) => return Ok(()),
            Err(error) if sign_in_refused(&error) => return Err(error),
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
    let (access, mut session) = shared.sign_in(account).await?;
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
