//! What the interface sees of the database.

use parcel_model::{AccountId, ApiError, ApiResult, FolderRole, ListMail, MailId, MailPage, MailRow, Person, View, ViewCount};
use rusqlite::types::Value;
use rusqlite::{OptionalExtension, Result, Row, Transaction, params_from_iter};

pub const COLUMNS: &str = "m.id, m.account, m.role, m.from_name, m.from_address, m.recipients, m.outgoing, m.subject, m.snippet, \
                       m.date, m.unread, m.starred, m.answered, m.has_files, m.code";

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
    })
}

/// A mail that shows somewhere.
pub fn mail(tx: &Transaction<'_>, id: MailId) -> Result<Option<MailRow>> {
    tx.query_row(&format!("SELECT {COLUMNS} FROM mails m WHERE m.id = ?1 AND m.role IS NOT NULL"), [id], read_row).optional()
}

/// The conditions for the mails of a view.
pub fn filter(view: View, account: Option<&AccountId>, unread_only: bool) -> (String, Vec<Value>) {
    let mut values = vec![];
    let mut sql = match view {
        View::Starred => "m.starred = 1 AND m.role NOT IN ('bin', 'spam')".to_owned(),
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
        View::Inbox | View::Starred => FolderRole::Inbox,
        View::Drafts => FolderRole::Drafts,
        View::Sent => FolderRole::Sent,
        View::Archive => FolderRole::Archive,
        View::Spam => FolderRole::Spam,
        View::Bin => FolderRole::Bin,
    }
}

/// A place in a list. Mail that arrives above it does not move it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cursor {
    date: i64,
    id: MailId,
}

impl Cursor {
    pub fn parse(text: &str) -> ApiResult<Self> {
        text.split_once('.')
            .and_then(|(date, id)| Some(Self { date: date.parse().ok()?, id: id.parse().ok()? }))
            .ok_or_else(|| ApiError::bad_request("not a cursor of mail.list"))
    }
}

fn page_sql(filter: &str, cursor: bool) -> String {
    let after = if cursor { " AND (m.date, m.id) < (?, ?)" } else { "" };
    format!("SELECT {COLUMNS}, m.peeked, m.uid FROM mails m WHERE {filter}{after} ORDER BY m.date DESC, m.id DESC LIMIT ?")
}

/// One page, and the mails on it whose first words were never loaded.
pub fn page(tx: &Transaction<'_>, params: &ListMail, cursor: Option<Cursor>) -> Result<(MailPage, Vec<(AccountId, MailId)>)> {
    let (filter, values) = filter(params.view, params.account.as_ref(), params.unread_only);
    rows(tx, &filter, values, params.limit, cursor)
}

/// One page of the mails that `filter` lets through, newest first.
pub fn rows(
    tx: &Transaction<'_>,
    filter: &str,
    mut values: Vec<Value>,
    limit: Option<u32>,
    cursor: Option<Cursor>,
) -> Result<(MailPage, Vec<(AccountId, MailId)>)> {
    let limit = limit.unwrap_or(60).clamp(1, 200) as usize;
    if let Some(cursor) = cursor {
        values.extend([Value::from(cursor.date), Value::from(cursor.id)]);
    }
    values.push(Value::from(limit as i64 + 1));
    let mut bare = vec![];
    let mut query = tx.prepare_cached(&page_sql(filter, cursor.is_some()))?;
    let mut rows = query.query(params_from_iter(values))?;
    let mut page = MailPage::default();
    while let Some(row) = rows.next()? {
        if page.mails.len() == limit {
            let last = &page.mails[limit - 1];
            page.next = Some(format!("{}.{}", last.date, last.id));
            break;
        }
        let mail = read_row(row)?;
        if !row.get::<_, bool>(15)? && row.get::<_, Option<u32>>(16)?.is_some() {
            bare.push((mail.account.clone(), mail.id));
        }
        page.mails.push(mail);
    }
    Ok((page, bare))
}

/// How many mails are in every view of every mailbox.
pub fn counts(tx: &Transaction<'_>) -> Result<Vec<ViewCount>> {
    const VIEWS: [View; 7] = [View::Inbox, View::Starred, View::Drafts, View::Sent, View::Archive, View::Spam, View::Bin];
    let accounts: Vec<AccountId> =
        tx.prepare_cached("SELECT account FROM mail_boxes")?.query_map([], |row| row.get(0))?.collect::<Result<_>>()?;
    let mut counts = vec![];
    for account in accounts {
        for view in VIEWS {
            let count = |unread_only: bool| {
                let (filter, values) = filter(view, Some(&account), unread_only);
                tx.prepare_cached(&format!("SELECT count(*) FROM mails m WHERE {filter}"))?
                    .query_row(params_from_iter(values), |row| row.get::<_, u32>(0))
            };
            counts.push(ViewCount { view, account: account.clone(), total: count(false)?, unread: count(true)? });
        }
    }
    Ok(counts)
}

pub fn unread(tx: &Transaction<'_>, account: &str) -> Result<u32> {
    tx.prepare_cached("SELECT count(*) FROM mails WHERE account = ?1 AND role = 'inbox' AND unread = 1")?
        .query_row([account], |row| row.get(0))
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use rusqlite::Connection;

    use super::super::schema;
    use super::*;

    /// 200,000 mails in three mailboxes, most of them in the inbox and in the archive.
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
             FROM n;",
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

    #[test]
    fn lists_are_quick_with_many_mails() {
        let mut conn = many();
        let account = "b".to_owned();
        for view in [View::Inbox, View::Starred, View::Archive, View::Sent, View::Bin] {
            for account in [None, Some(&account)] {
                for unread_only in [false, true] {
                    let (filter, mut values) = filter(view, account, unread_only);
                    values.extend([Value::from(1_000_000_000), Value::from(100_000), Value::from(61)]);
                    let plan = format!("EXPLAIN QUERY PLAN {}", page_sql(&filter, true));
                    let plan: Vec<String> = conn
                        .prepare(&plan)
                        .unwrap()
                        .query_map(params_from_iter(values), |row| row.get(3))
                        .unwrap()
                        .collect::<Result<_>>()
                        .unwrap();
                    let good = plan.len() == 1 && plan[0].starts_with("SEARCH m USING INDEX") && plan[0].contains("date");
                    assert!(good, "{view:?} {account:?} {unread_only}: {plan:?}");
                }
            }
        }
        let start = Instant::now();
        let tx = conn.transaction().unwrap();
        let mut params = ListMail { view: View::Inbox, account: None, unread_only: false, cursor: None, limit: None };
        let (mut cursor, mut seen) = (None, 0);
        loop {
            let (page, _) = page(&tx, &params, cursor).unwrap();
            seen += page.mails.len();
            let Some(next) = page.next else { break };
            cursor = Some(Cursor::parse(&next).unwrap());
        }
        let pages = seen / 60 + 1;
        println!("{pages} pages in {:?}", start.elapsed());
        let total: u32 = tx.query_row("SELECT count(*) FROM mails WHERE role = 'inbox'", [], |row| row.get(0)).unwrap();
        assert_eq!(seen, total as usize, "every mail is on exactly one page");
        // Slow machines and debug builds included, a page must never take long.
        assert!(start.elapsed().as_millis() < 20 * pages as u128);

        let start = Instant::now();
        let counts = counts(&tx).unwrap();
        println!("counts in {:?}", start.elapsed());
        assert!(start.elapsed().as_millis() < 1500);
        let inbox: u32 = counts.iter().filter(|count| count.view == View::Inbox).map(|count| count.total).sum();
        assert_eq!(inbox, total);
        params.limit = Some(5000);
        assert_eq!(page(&tx, &params, None).unwrap().0.mails.len(), 200, "nobody gets everything at once");
    }

    #[test]
    fn a_cursor_is_checked() {
        assert_eq!(Cursor::parse("-5.7").unwrap(), Cursor { date: -5, id: 7 });
        for text in ["", "5", "5.", "a.b", "1.2.3", "1.2 OR 1"] {
            assert!(Cursor::parse(text).is_err(), "{text}");
        }
    }
}
