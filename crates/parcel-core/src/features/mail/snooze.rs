//! Mail that waits for its time.
//!
//! A snoozed mail is out of sight and comes back on top of the inbox, unread, as if it had just arrived. IMAP knows
//! nothing like that. So only this Parcel knows it: the server is not told, and other mail programs still show the
//! mail where it is. Coming back is a change like every other one, and the server hears about that.
//!
//! Whoever moves the mail meanwhile ends the waiting, see the trigger in `schema`.

use std::collections::BTreeMap;
use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use parcel_model::{AccountId, ApiResult, Event, MailId};
use rusqlite::{Result, Transaction, params};
use tokio::time::{sleep, timeout};

use super::changes::Touched;
use super::keeper::{Shared, now};
use super::queue::settle;

/// Rests this long after something went wrong here, for example because the disk is full.
const TROUBLE: Duration = Duration::from_secs(5);
/// How long late mail waits for a look at the mailboxes.
const LOOK: Duration = Duration::from_secs(10);

/// Mail from the inbox and received mail from the archive waits until this time, all other mail is left alone. Without
/// a time the mail is where it was before.
pub fn set(tx: &Transaction<'_>, ids: &[MailId], until: Option<i64>) -> Result<Touched> {
    let change = if until.is_some() {
        "UPDATE mails SET snoozed = ?2, waits_in = role
         WHERE id = ?1 AND (role = 'inbox' OR role = 'archive' AND outgoing = 0) RETURNING account"
    } else {
        "UPDATE mails SET snoozed = ?2 WHERE id = ?1 AND snoozed IS NOT NULL RETURNING account"
    };
    let mut touched = Touched::new();
    for id in ids {
        for account in tx.prepare_cached(change)?.query_map(params![id, until], |row| row.get(0))? {
            touched.insert(account?);
        }
    }
    Ok(touched)
}

/// Puts everything whose time has come back into the inbox. Answers with these mails of every mailbox. The last one stands
/// on top: the one that was due last, and of several with the same time the newest.
fn bring_back(tx: &Transaction<'_>, now: i64) -> Result<BTreeMap<AccountId, Vec<MailId>>> {
    let due: Vec<(AccountId, MailId)> = tx
        .prepare_cached("SELECT account, id FROM mails WHERE snoozed <= ?1 AND role IS NOT NULL ORDER BY snoozed, date, id")?
        .query_map([now], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_>>()?;
    // The inbox goes by the time, so each one gets its own.
    let first = now - due.len() as i64 + 1;
    // The clock was wrong when these came back. They would stay on top until the time that it showed.
    tx.prepare_cached("UPDATE mails INDEXED BY mails_back SET back = ?2 WHERE role = 'inbox' AND back > ?1")?
        .execute([now, first - 1])?;
    let mut back = BTreeMap::<AccountId, Vec<MailId>>::new();
    for ((account, id), time) in due.into_iter().zip(first..) {
        tx.prepare_cached("UPDATE mails SET role = 'inbox', unread = 1, snoozed = NULL, back = ?2 WHERE id = ?1")?
            .execute(params![id, time])?;
        settle(tx, id)?;
        back.entry(account).or_default().push(id);
    }
    Ok(back)
}

/// What still waits.
#[derive(Debug, PartialEq)]
struct Waiting {
    /// When the next mail comes back.
    next: Option<i64>,
    /// Lost mail may turn up again at any time, and it may be late by then.
    lost: bool,
}

fn waiting(tx: &Transaction<'_>) -> Result<Waiting> {
    tx.query_row(
        "SELECT min(iif(role IS NULL, NULL, snoozed)), coalesce(max(role IS NULL), 0) FROM mails WHERE snoozed IS NOT NULL",
        [],
        |row| Ok(Waiting { next: row.get(0)?, lost: row.get(1)? }),
    )
}

impl Waiting {
    /// How long there is nothing to do. None when nothing waits, and at most `glance`, because a computer may sleep
    /// or change its time.
    fn pause(&self, now: i64, glance: Duration) -> Option<Duration> {
        let next = self.next.map(|next| Duration::from_millis(next.saturating_sub(now).max(0) as u64).min(glance));
        next.or(self.lost.then_some(glance))
    }
}

impl Shared {
    /// Brings back everything whose time has come, and tells about it.
    pub async fn bring_back(&self) -> ApiResult<()> {
        self.bring_back_unless_late(None).await.map(drop)
    }

    /// Does nothing and answers false when something is late by more than this.
    async fn bring_back_unless_late(&self, late: Option<Duration>) -> ApiResult<bool> {
        // Whoever comes second goes on after everybody has heard about the mails of the first one.
        let _one = self.returning.lock().await;
        let back = self.db(move |tx| {
            let now = now();
            if let (Some(late), Some(next)) = (late, waiting(tx)?.next)
                && next < now - late.as_millis() as i64
            {
                return Ok(None);
            }
            bring_back(tx, now).map(Some)
        });
        let Some(back) = back.await? else { return Ok(false) };
        for (account, ids) in back {
            self.sent_later([account.clone()]).await;
            self.context.emit(Event::MailArrived { account, ids });
        }
        Ok(true)
    }

    /// Mail is only late when Parcel was closed or the computer slept. Somebody may have moved it with another device in that
    /// time, and then it is done with waiting and no news. That is known for mail in the inbox after a look. For mail in
    /// the archive it would take a look at every folder, and nobody should wait that long.
    async fn look_and_bring_back(&self) -> ApiResult<()> {
        if !self.bring_back_unless_late(Some(self.pace.glance)).await? {
            // Without a connection it comes back all the same.
            let _ = timeout(LOOK, self.look(None)).await;
            self.bring_back().await?;
        }
        Ok(())
    }

    /// When the next mail comes back, in milliseconds since 1970.
    pub async fn next_back(&self) -> ApiResult<Option<i64>> {
        Ok(self.db(waiting).await?.next)
    }

    /// Brings mail back at its time, as long as Parcel runs.
    pub async fn bring_back_in_time(self: Arc<Self>) {
        // What came back while Parcel was closed is news as well, and whoever starts Parcel listens only afterwards.
        sleep(self.pace.greeting).await;
        loop {
            let waiting = match self.look_and_bring_back().await {
                Ok(()) => self.db(waiting).await,
                Err(error) => Err(error),
            };
            let pause = waiting.map(|waiting| waiting.pause(now(), self.pace.glance)).unwrap_or_else(|error| {
                tracing::warn!(%error, "snoozed mail could not be brought back");
                Some(TROUBLE)
            });
            let time = async {
                match pause {
                    Some(pause) => sleep(pause).await,
                    None => pending().await,
                }
            };
            tokio::select! {
                () = time => {}
                () = self.snoozed.notified() => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::super::{load, schema};
    use super::*;

    /// Mail 1 to `count` in the inbox, the newest last. The server has all of them.
    fn inbox(count: i64) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        for step in schema::STEPS {
            conn.execute_batch(step).unwrap();
        }
        conn.execute_batch(&format!(
            "INSERT INTO mail_folders (id, account, role, name, everything) VALUES (1, 'a', 'inbox', 'INBOX', 0), (2, 'a', 'archive', 'Old', 0);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {count})
             INSERT INTO mails (account, role, unread, starred, answered, folder, uid, server, key, refs, date, outgoing, from_name,
                                from_address, recipients, subject, snippet, has_files, peeked, size)
             SELECT 'a', 'inbox', 0, 0, 0, 1, i, 0, 'key' || i, '', i, 0, 'Bea', 'bea@y.example', '[]', 'Hello', 'Words', 0, 1, 500 FROM n;"
        ))
        .unwrap();
        conn
    }

    #[test]
    fn nobody_looks_at_the_clock_when_nothing_waits() {
        let glance = Duration::from_secs(30);
        let pause = |next, lost| Waiting { next, lost }.pause(1_000_000, glance);
        assert_eq!(pause(None, false), None);
        assert_eq!(pause(Some(1_010_000), false), Some(Duration::from_secs(10)));
        assert_eq!(pause(Some(i64::MAX), false), Some(glance), "the computer may sleep until then");
        assert_eq!(pause(Some(5), false), Some(Duration::ZERO));
        assert_eq!(pause(None, true), Some(glance));
        assert_eq!(pause(Some(1_010_000), true), Some(Duration::from_secs(10)));

        let mut conn = inbox(3);
        let tx = conn.transaction().unwrap();
        assert_eq!(waiting(&tx).unwrap(), Waiting { next: None, lost: false });
        set(&tx, &[1, 2], Some(70)).unwrap();
        set(&tx, &[2], Some(50)).unwrap();
        assert_eq!(waiting(&tx).unwrap(), Waiting { next: Some(50), lost: false });
    }

    #[test]
    fn a_lost_mail_comes_back_when_it_turns_up() {
        let mut conn = inbox(3);
        let tx = conn.transaction().unwrap();
        set(&tx, &[1, 2, 3], Some(50)).unwrap();
        tx.execute("UPDATE mails SET role = NULL, folder = NULL, uid = NULL, lost = 40 WHERE id < 3", []).unwrap();
        assert_eq!(bring_back(&tx, 60).unwrap(), [("a".to_owned(), vec![3])].into());
        assert_eq!(waiting(&tx).unwrap(), Waiting { next: None, lost: true });

        // One is in the same folder again, the other one was archived elsewhere.
        tx.execute("UPDATE mails SET role = 'inbox', folder = 1, uid = 9, lost = NULL WHERE id = 1", []).unwrap();
        tx.execute("UPDATE mails SET role = 'archive', folder = 2, uid = 9, lost = NULL WHERE id = 2", []).unwrap();
        assert_eq!(bring_back(&tx, 70).unwrap(), [("a".to_owned(), vec![1])].into());
        assert_eq!(waiting(&tx).unwrap(), Waiting { next: None, lost: false });
        let back = |id: i64| tx.query_row("SELECT role, unread, back FROM mails WHERE id = ?1", [id], |row| row.try_into());
        let rows: Vec<(String, bool, Option<i64>)> = [1, 2, 3].map(|id| back(id).unwrap()).into();
        assert_eq!(rows, [("inbox".into(), true, Some(70)), ("archive".into(), false, None), ("inbox".into(), true, Some(60))]);
        let queue: i64 = tx.query_row("SELECT count(*) FROM mail_queue", [], |row| row.get(0)).unwrap();
        assert_eq!(queue, 2, "the server hears that both are unread");
    }

    #[test]
    fn mails_come_back_in_their_order() {
        let mut conn = inbox(6);
        let tx = conn.transaction().unwrap();
        // The first download is not in the order of the time.
        tx.execute("UPDATE mails SET date = 100 - id", []).unwrap();
        set(&tx, &[1, 2, 3], Some(5000)).unwrap();
        set(&tx, &[4], Some(4000)).unwrap();
        set(&tx, &[5], Some(6000)).unwrap();
        let on_top = |tx: &Transaction<'_>| -> Vec<MailId> {
            let mut query = tx
                .prepare("SELECT id FROM mails WHERE back IS NOT NULL AND snoozed IS NULL ORDER BY back DESC, id DESC")
                .unwrap();
            query.query_map([], |row| row.get(0)).unwrap().collect::<Result<_>>().unwrap()
        };
        assert_eq!(bring_back(&tx, 5000).unwrap(), [("a".to_owned(), vec![4, 3, 2, 1])].into());
        assert_eq!(on_top(&tx), [1, 2, 3, 4], "the newest is the first of those with the same time");
        bring_back(&tx, 6000).unwrap();
        assert_eq!(on_top(&tx), [5, 1, 2, 3, 4]);
    }

    #[test]
    fn a_wrong_clock_does_no_harm_for_long() {
        let mut conn = inbox(4);
        let tx = conn.transaction().unwrap();
        set(&tx, &[1, 2], Some(1000)).unwrap();
        set(&tx, &[3], Some(2000)).unwrap();
        let back =
            |id: i64| -> Option<i64> { tx.query_row("SELECT back FROM mails WHERE id = ?1", [id], |row| row.get(0)).unwrap() };
        bring_back(&tx, 900_000).unwrap();
        assert_eq!([1, 2, 3, 4].map(back), [Some(899_998), Some(899_999), Some(900_000), None]);
        // Now the clock is right again.
        bring_back(&tx, 1500).unwrap();
        assert_eq!([1, 2, 3, 4].map(back), [Some(1500), Some(1500), Some(1500), None]);
        set(&tx, &[4], Some(1600)).unwrap();
        bring_back(&tx, 1600).unwrap();
        assert_eq!([1, 2, 3, 4].map(back), [Some(1500), Some(1500), Some(1500), Some(1600)]);
    }

    #[test]
    fn texts_are_there_when_a_mail_comes_back() {
        let mut conn = inbox(100);
        let tx = conn.transaction().unwrap();
        let ahead = || load::missing_ahead(&tx, "a").unwrap().into_iter().map(|(id, ..)| id).collect::<Vec<_>>();
        assert_eq!(ahead(), (41..=100).rev().collect::<Vec<_>>());
        set(&tx, &[7], Some(50)).unwrap();
        set(&tx, &[8], Some(500)).unwrap();
        bring_back(&tx, 60).unwrap();
        let ids = ahead();
        assert_eq!((ids[0], ids.last()), (7, Some(&8)), "it stands on top of the inbox");
    }
}
