//! What the interface sees of the database.

use parcel_model::{AccountId, ApiError, ApiResult, FolderRole, ListMail, MailId, MailPage, MailRow, Person, View, ViewCount};
use rusqlite::types::Value;
use rusqlite::{OptionalExtension, Result, Row, Transaction, params_from_iter};

const COLUMNS: &str = "m.id, m.account, m.role, m.from_name, m.from_address, m.recipients, m.outgoing, m.subject, m.snippet, \
                       m.date, m.unread, m.starred, m.answered, m.has_files";

fn read_row(row: &Row<'_>) -> Result<MailRow> {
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
    let limit = params.limit.unwrap_or(60).clamp(1, 200) as usize;
    let (filter, mut values) = filter(params.view, params.account.as_ref(), params.unread_only);
    if let Some(cursor) = cursor {
        values.extend([Value::from(cursor.date), Value::from(cursor.id)]);
    }
    values.push(Value::from(limit as i64 + 1));
    let mut bare = vec![];
    let mut query = tx.prepare_cached(&page_sql(&filter, cursor.is_some()))?;
    let mut rows = query.query(params_from_iter(values))?;
    let mut page = MailPage::default();
    while let Some(row) = rows.next()? {
        if page.mails.len() == limit {
            let last = &page.mails[limit - 1];
            page.next = Some(format!("{}.{}", last.date, last.id));
            break;
        }
        let mail = read_row(row)?;
        if !row.get::<_, bool>(14)? && row.get::<_, Option<u32>>(15)?.is_some() {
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
