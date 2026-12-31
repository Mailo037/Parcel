//! What the interface sees of the database.

use parcel_model::{AccountId, ApiError, ApiResult, FolderRole, ListMail, MailId, MailPage, MailRow, Person, View, ViewCount};
use rusqlite::types::Value;
use rusqlite::{OptionalExtension, Result, Row, Transaction, params_from_iter};

pub const COLUMNS: &str = "m.id, m.account, m.role, m.from_name, m.from_address, m.recipients, m.outgoing, m.subject, m.snippet, \
                       m.date, m.unread, m.starred, m.answered, m.has_files, m.code, m.snoozed, m.back";

pub fn read_row(row: &Row<'_>) -> Result<MailRow> {
    let role: String = row.get(2)?;
    let recipients: String = row.get(5)?;
    Ok(MailRow {
        id: row.get(0)?,
        account: row.get(1)?,
        folder: FolderRole::parse(&role).unwrap_or(FolderRole::Archive),
        from: Person { name: row.get(3)?, address: row.get(4)? },
        to: serde_json::from_str(&recipients).unwrap_or_default(),
        outgoing: row.get(6)?,
        subject: row.get(7)?,
        snippet: row.get(8)?,
        date: row.get(9)?,
        unread: row.get(10)?,
        starred: row.get(11)?,
        answered: row.get(12)?,
        has_files: row.get(13)?,
        code: row.get(14)?,
        snoozed: row.get(15)?,
        back: row.get(16)?,
    })
}

/// A mail that shows somewhere.
pub fn mail(tx: &Transaction<'_>, id: MailId) -> Result<Option<MailRow>> {
    tx.query_row(&format!("SELECT {COLUMNS} FROM mails m WHERE m.id = ?1 AND m.role IS NOT NULL"), [id], read_row).optional()
}

/// The conditions for the mails of a view.
pub fn filter(view: View, account: Option<&AccountId>, unread_only: bool) -> (String, Vec<Value>) {
    let (mut sql, values) = with_waiting(view, account, unread_only);
    if hides_waiting(view) {
        sql.push_str(" AND m.snoozed IS NULL");
    }
    (sql, values)
}

/// Whether mail that comes back later is missing in this view.
fn hides_waiting(view: View) -> bool {
    matches!(view, View::Inbox | View::Archive)
}

fn with_waiting(view: View, account: Option<&AccountId>, unread_only: bool) -> (String, Vec<Value>) {
    let mut values = vec![];
    let mut sql = match view {
        View::Starred => "m.starred = 1 AND m.role NOT IN ('bin', 'spam')".to_owned(),
        View::Snoozed => "m.snoozed IS NOT NULL AND m.role IS NOT NULL".to_owned(),
        _ => {
            values.push(Value::from(role(view).as_str().to_owned()));
            "m.role = ?".to_owned()
        }
    };
    if let Some(account) = account {
        sql.push_str(" AND m.account = ?");
        values.push(Value::from(account.clone()));
    }
    if unread_only {
        sql.push_str(" AND m.unread = 1");
    }
    (sql, values)
}

fn role(view: View) -> FolderRole {
    match view {
        View::Inbox | View::Starred | View::Snoozed => FolderRole::Inbox,
        View::Drafts => FolderRole::Drafts,
        View::Sent => FolderRole::Sent,
        View::Archive => FolderRole::Archive,
        View::Spam => FolderRole::Spam,
        View::Bin => FolderRole::Bin,
    }
}

/// A place in a list. Mail that arrives above it does not move it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cursor {
    /// The time that the mail stands at, see [`Walk`].
    time: i64,
    id: MailId,
}

impl Cursor {
    pub fn parse(text: &str) -> ApiResult<Self> {
        text.split_once('.')
            .and_then(|(time, id)| Some(Self { time: time.parse().ok()?, id: id.parse().ok()? }))
            .ok_or_else(|| ApiError::bad_request("not a cursor of mail.list"))
    }
}

/// The table, and for the few mails that wait or came back their own index. SQLite cannot know that they are few.
const MAILS: &str = "mails m";
const WAITING: &str = "mails m INDEXED BY mails_snoozed";
const RETURNED: &str = "mails m INDEXED BY mails_back";

/// A way through the mails of a view along one index, so that no page has to be sorted.
pub struct Walk {
    from: &'static str,
    /// Which mails of the view it meets.
    only: &'static str,
    /// The time that a mail stands at.
    time: &'static str,
    /// Newest first, or what happens next.
    newest_first: bool,
}

/// All mail at its date, newest first.
pub const BY_DATE: &[Walk] = &[Walk { from: MAILS, only: "", time: "date", newest_first: true }];

/// A mail that came back to the inbox stands at that time, all others at their date. No index knows both, so the
/// inbox takes two walks.
fn walks(view: View) -> &'static [Walk] {
    match view {
        View::Inbox => &[
            Walk { from: MAILS, only: " AND m.back IS NULL", time: "date", newest_first: true },
            Walk { from: RETURNED, only: " AND m.back IS NOT NULL", time: "back", newest_first: true },
        ],
        View::Snoozed => &[Walk { from: WAITING, only: "", time: "snoozed", newest_first: false }],
        _ => BY_DATE,
    }
}

impl Walk {
    fn sql(&self, filter: &str, cursor: bool) -> String {
        let Self { from, only, time, newest_first } = self;
        let (beyond, order) = if *newest_first { ("<", "DESC") } else { (">", "ASC") };
        let after = if cursor { format!(" AND (m.{time}, m.id) {beyond} (?, ?)") } else { String::new() };
        format!(
            "SELECT {COLUMNS}, m.peeked, m.uid, m.{time} FROM {from} WHERE {filter}{only}{after}
             ORDER BY m.{time} {order}, m.id {order} LIMIT ?"
        )
    }
}

/// One page, and the mails on it whose first words were never loaded.
pub fn page(tx: &Transaction<'_>, params: &ListMail, cursor: Option<Cursor>) -> Result<(MailPage, Vec<(AccountId, MailId)>)> {
    let (filter, values) = filter(params.view, params.account.as_ref(), params.unread_only);
    rows(tx, walks(params.view), &filter, values, params.limit, cursor)
}

/// One page of the mails that `filter` lets through, in the order of the walks.
pub fn rows(
    tx: &Transaction<'_>,
    walks: &[Walk],
    filter: &str,
    mut values: Vec<Value>,
    limit: Option<u32>,
    cursor: Option<Cursor>,
) -> Result<(MailPage, Vec<(AccountId, MailId)>)> {
    let limit = limit.unwrap_or(60).clamp(1, 200) as usize;
    if let Some(cursor) = cursor {
        values.extend([Value::from(cursor.time), Value::from(cursor.id)]);
    }
    values.push(Value::from(limit as i64 + 1));
    let mut found: Vec<(Cursor, MailRow, bool)> = vec![];
    for walk in walks {
        let mut query = tx.prepare_cached(&walk.sql(filter, cursor.is_some()))?;
        let mut rows = query.query(params_from_iter(&values))?;
        while let Some(row) = rows.next()? {
            let mail = read_row(row)?;
            let bare = !row.get::<_, bool>(17)? && row.get::<_, Option<u32>>(18)?.is_some();
            found.push((Cursor { time: row.get(19)?, id: mail.id }, mail, bare));
        }
    }
    if walks.len() > 1 {
        // Each walk went far enough to fill the page alone, so nothing is missing between its last mail and the others.
        found.sort_by_key(|(place, ..)| std::cmp::Reverse(*place));
    }
    let more = found.len() > limit;
    found.truncate(limit);
    let mut page = MailPage::default();
    if more {
        page.next = found.last().map(|(place, ..)| format!("{}.{}", place.time, place.id));
    }
    let mut bare = vec![];
    for (_, mail, is_bare) in found {
        if is_bare {
            bare.push((mail.account.clone(), mail.id));
        }
        page.mails.push(mail);
    }
    Ok((page, bare))
}

/// How many mails are in every view of every mailbox.
pub fn counts(tx: &Transaction<'_>) -> Result<Vec<ViewCount>> {
    const VIEWS: [View; 8] =
        [View::Inbox, View::Starred, View::Snoozed, View::Drafts, View::Sent, View::Archive, View::Spam, View::Bin];
    let accounts: Vec<AccountId> =
        tx.prepare_cached("SELECT account FROM mail_boxes")?.query_map([], |row| row.get(0))?.collect::<Result<_>>()?;
    let mut counts = vec![];
    for account in accounts {
        for view in VIEWS {
            let (total, unread) = (count(tx, view, &account, false)?, count(tx, view, &account, true)?);
            counts.push(ViewCount { view, account: account.clone(), total, unread });
        }
    }
    Ok(counts)
}

fn count(tx: &Transaction<'_>, view: View, account: &AccountId, unread_only: bool) -> Result<u32> {
    let (filter, values) = with_waiting(view, Some(account), unread_only);
    let count = |from: &str, only: &str| {
        tx.prepare_cached(&format!("SELECT count(*) FROM {from} WHERE {filter}{only}"))?
            .query_row(params_from_iter(&values), |row| row.get::<_, u32>(0))
    };
    match view {
        View::Snoozed => count(WAITING, ""),
        // The index of a folder does not tell what waits, and looking at every mail of it would take long.
        _ if hides_waiting(view) => Ok(count(MAILS, "")? - count(WAITING, " AND m.snoozed IS NOT NULL")?),
        _ => count(MAILS, ""),
    }
}

/// How many unread mails are in the inbox of a mailbox.
pub fn unread(tx: &Transaction<'_>, account: &AccountId) -> Result<u32> {
    count(tx, View::Inbox, account, true)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use rusqlite::Connection;

    use super::super::schema;
    use super::*;

    /// 200,000 mails in three mailboxes, most of them in the inbox and in the archive. Some of these wait, and some came
    /// back, many of them at the very time of another mail.
    fn many() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        for step in schema::STEPS {
            conn.execute_batch(step).unwrap();
        }
        conn.execute_batch(
            "INSERT INTO mail_boxes VALUES ('a'), ('b'), ('c');
             WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 199999)
             INSERT INTO mails (account, role, unread, starred, answered, server, key, refs, date, outgoing, from_name, from_address,
                                recipients, subject, snippet, has_files, peeked, size)
             SELECT CASE WHEN i % 10 = 0 THEN 'b' WHEN i % 10 = 1 THEN 'c' ELSE 'a' END,
                    CASE i % 16 WHEN 0 THEN 'sent' WHEN 1 THEN 'bin' WHEN 2 THEN 'spam' WHEN 3 THEN 'drafts' ELSE
                      CASE WHEN i % 3 = 0 THEN 'archive' ELSE 'inbox' END END,
                    i % 50 = 7, i % 400 = 9, 0, 0, 'key' || i, '', i / 3 * 60000, 0, 'Bea', 'bea@y.example', '[]', 'Letter ' || i,
                    'Words of a letter that is as long as most first lines are in a list.', 0, 1, 5000
             FROM n;
             UPDATE mails SET back = date + id * 7919 % 3000 * 60000 WHERE role IN ('inbox', 'archive') AND id % 100 = 3;
             UPDATE mails SET snoozed = id * 7919 % 3000, waits_in = role WHERE role IN ('inbox', 'archive') AND id % 100 = 14;",
        )
        .unwrap();
        conn
    }

    #[test]
    fn mail_from_before_codes_stays() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(schema::STEPS[0]).unwrap();
        conn.execute_batch(
            "INSERT INTO mails (account, role, unread, starred, answered, server, key, refs, date, outgoing, from_name, from_address,
                                recipients, subject, snippet, has_files, peeked, size)
             VALUES ('a', 'inbox', 1, 0, 0, 0, 'key', '', 1, 0, 'Bea', 'bea@y.example', '[]', 'Hello', 'Words', 0, 1, 5000);",
        )
        .unwrap();
        for step in &schema::STEPS[1..] {
            conn.execute_batch(step).unwrap();
        }
        let row = mail(&conn.transaction().unwrap(), 1).unwrap().unwrap();
        assert_eq!((row.subject.as_str(), row.code), ("Hello", None));
    }

    /// Reads a view page by page and says how many pages there were.
    fn read(tx: &Transaction<'_>, view: View) -> (Vec<MailRow>, usize) {
        let params = ListMail { view, account: None, unread_only: false, cursor: None, limit: None };
        let (mut cursor, mut seen, mut pages) = (None, vec![], 0);
        loop {
            let (page, _) = page(tx, &params, cursor).unwrap();
            seen.extend(page.mails);
            pages += 1;
            let Some(next) = page.next else { return (seen, pages) };
            cursor = Some(Cursor::parse(&next).unwrap());
        }
    }

    #[test]
    fn lists_are_quick_with_many_mails() {
        let mut conn = many();
        let account = "b".to_owned();
        for view in [View::Inbox, View::Starred, View::Snoozed, View::Archive, View::Sent, View::Bin] {
            for (account, walk) in
                [None, Some(&account)].iter().flat_map(|account| walks(view).iter().map(move |walk| (account, walk)))
            {
                for unread_only in [false, true] {
                    let (filter, mut values) = filter(view, *account, unread_only);
                    values.extend([Value::from(1_000_000_000), Value::from(100_000), Value::from(61)]);
                    let plan = format!("EXPLAIN QUERY PLAN {}", walk.sql(&filter, true));
                    let plan: Vec<String> = conn
                        .prepare(&plan)
                        .unwrap()
                        .query_map(params_from_iter(values), |row| row.get(3))
                        .unwrap()
                        .collect::<Result<_>>()
                        .unwrap();
                    let range = format!("{}{}?", walk.time, if walk.newest_first { "<" } else { ">" });
                    let good = plan.len() == 1 && plan[0].starts_with("SEARCH m USING INDEX") && plan[0].contains(&range);
                    assert!(good, "{view:?} {account:?} {unread_only}: {plan:?}");
                    // Much mail that came back is in the archive by now.
                    assert!(view != View::Inbox || plan[0].contains("role=?"), "{account:?} {unread_only}: {plan:?}");
                }
            }
        }
        let start = Instant::now();
        let tx = conn.transaction().unwrap();
        let (seen, pages) = read(&tx, View::Inbox);
        println!("{pages} pages in {:?}", start.elapsed());
        // Slow machines and debug builds included, a page must never take long.
        assert!(start.elapsed().as_millis() < 20 * pages as u128);
        let count = |filter: &str| -> u32 {
            tx.query_row(&format!("SELECT count(*) FROM mails WHERE {filter}"), [], |row| row.get(0)).unwrap()
        };
        let total = count("role = 'inbox' AND snoozed IS NULL");
        assert_eq!(seen.len(), total as usize, "every mail is on exactly one page");
        let places: Vec<(i64, MailId)> = seen.iter().map(|mail| (mail.back.unwrap_or(mail.date), mail.id)).collect();
        assert!(places.windows(2).all(|two| two[0] > two[1]), "a mail that came back stands at that time");
        assert!(seen.iter().filter(|mail| mail.back.is_some()).count() > 500);

        let (waiting, _) = read(&tx, View::Snoozed);
        assert_eq!(waiting.len(), count("snoozed IS NOT NULL") as usize);
        assert!(waiting.len() > 500 && waiting.windows(2).all(|two| (two[0].snoozed, two[0].id) < (two[1].snoozed, two[1].id)));
        let (archive, _) = read(&tx, View::Archive);
        assert_eq!(archive.len(), count("role = 'archive' AND snoozed IS NULL") as usize);
        assert!(
            archive.windows(2).all(|two| (two[0].date, two[0].id) > (two[1].date, two[1].id)),
            "only the inbox knows returns"
        );

        let start = Instant::now();
        let counts = counts(&tx).unwrap();
        println!("counts in {:?}", start.elapsed());
        assert!(start.elapsed().as_millis() < 1500);
        for (view, total) in [(View::Inbox, seen.len()), (View::Snoozed, waiting.len()), (View::Archive, archive.len())] {
            let counted: u32 = counts.iter().filter(|count| count.view == view).map(|count| count.total).sum();
            assert_eq!(counted, total as u32, "{view:?}");
        }
        let unread: u32 = ["a", "b", "c"].iter().map(|account| super::unread(&tx, &account.to_string()).unwrap()).sum();
        assert_eq!(unread, seen.iter().filter(|mail| mail.unread).count() as u32);
        let params = ListMail { view: View::Inbox, account: None, unread_only: false, cursor: None, limit: Some(5000) };
        assert_eq!(page(&tx, &params, None).unwrap().0.mails.len(), 200, "nobody gets everything at once");
    }

    #[test]
    fn a_cursor_is_checked() {
        assert_eq!(Cursor::parse("-5.7").unwrap(), Cursor { time: -5, id: 7 });
        for text in ["", "5", "5.", "a.b", "1.2.3", "1.2 OR 1"] {
            assert!(Cursor::parse(text).is_err(), "{text}");
        }
    }
}
