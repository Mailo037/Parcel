//! The table of the connected mailboxes. Passwords and tokens are not in here, they are in the secret store.

use parcel_model::{Account, AccountId, AccountState, Color, ServerSettings, Stamp, UpdateAccount};
use rusqlite::types::Type;
use rusqlite::{OptionalExtension, Row, Transaction, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub(super) const MIGRATIONS: &[&str] = &[
    "CREATE TABLE accounts (
    -- Grows with every mailbox, so it is also the order of the list.
    place       INTEGER PRIMARY KEY AUTOINCREMENT,
    id          TEXT NOT NULL UNIQUE,
    -- The address in the form that is the same however it is written.
    mailbox     TEXT NOT NULL UNIQUE,
    address     TEXT NOT NULL,
    name        TEXT NOT NULL,
    sender_name TEXT NOT NULL,
    provider    TEXT NOT NULL,
    stamp       TEXT NOT NULL,
    state       TEXT NOT NULL,
    unread      INTEGER NOT NULL,
    servers     TEXT NOT NULL,
    certificate TEXT,
    oauth       INTEGER NOT NULL,
    -- Grows when the servers or the sign-in change.
    version     INTEGER NOT NULL
) STRICT;",
    // Every mailbox gets its own colour. Mailboxes that were there take the one that their stamp had.
    r#"ALTER TABLE accounts ADD COLUMN color TEXT NOT NULL DEFAULT '"blue"';
    UPDATE accounts SET color = CASE stamp
        WHEN '"private"' THEN '"teal"'
        WHEN '"studio"' THEN '"violet"'
        WHEN '"club"' THEN '"slate"'
        WHEN '"work"' THEN '"green"'
        WHEN '"family"' THEN '"plum"'
        WHEN '"travel"' THEN '"sky"'
        ELSE '"blue"' END;"#,
];

pub(super) struct Mailbox {
    pub account: Account,
    pub servers: ServerSettings,
    /// Fingerprint of a certificate that the person agreed to.
    pub certificate: Option<String>,
    /// Signs in with a token instead of a password.
    pub oauth: bool,
}

/// A sign-in that worked and is about to be saved.
pub(super) struct SignIn {
    pub servers: ServerSettings,
    pub certificate: Option<String>,
    pub oauth: bool,
}

pub(super) struct NewMailbox {
    pub id: AccountId,
    pub mailbox: String,
    pub address: String,
    /// The first name. It gets a number when it is taken.
    pub name: String,
    pub provider: String,
    pub sign_in: SignIn,
}

type Result<T> = rusqlite::Result<T>;

fn json<T: DeserializeOwned>(row: &Row<'_>, column: &str) -> Result<T> {
    let text: String = row.get(column)?;
    serde_json::from_str(&text).map_err(|error| rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error)))
}

fn text(value: &impl Serialize) -> Result<String> {
    serde_json::to_string(value).map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
}

fn account(row: &Row<'_>) -> Result<Account> {
    Ok(Account {
        id: row.get("id")?,
        name: row.get("name")?,
        address: row.get("address")?,
        sender_name: row.get("sender_name")?,
        provider: row.get("provider")?,
        stamp: json(row, "stamp")?,
        color: json(row, "color")?,
        state: json(row, "state")?,
        unread: row.get("unread")?,
    })
}

pub(super) fn list(tx: &Transaction<'_>) -> Result<Vec<Account>> {
    tx.prepare("SELECT * FROM accounts ORDER BY place")?.query_map([], account)?.collect()
}

pub(super) fn versions(tx: &Transaction<'_>) -> Result<Vec<(AccountId, u64)>> {
    let mut query = tx.prepare("SELECT id, version FROM accounts ORDER BY place")?;
    query.query_map([], |row| Ok((row.get(0)?, row.get::<_, i64>(1)? as u64)))?.collect()
}

pub(super) fn get(tx: &Transaction<'_>, id: &str) -> Result<Option<Mailbox>> {
    tx.query_row("SELECT * FROM accounts WHERE id = ?1", [id], |row| {
        Ok(Mailbox {
            account: account(row)?,
            servers: json(row, "servers")?,
            certificate: row.get("certificate")?,
            oauth: row.get("oauth")?,
        })
    })
    .optional()
}

pub(super) fn is_connected(tx: &Transaction<'_>, mailbox: &str) -> Result<bool> {
    tx.query_row("SELECT EXISTS (SELECT 1 FROM accounts WHERE mailbox = ?1)", [mailbox], |row| row.get(0))
}

/// Gives the new mailbox a free name and the stamp and colour that are used least. Nothing when it is connected already.
pub(super) fn insert(tx: &Transaction<'_>, new: &NewMailbox) -> Result<Option<Account>> {
    if is_connected(tx, &new.mailbox)? {
        return Ok(None);
    }
    let others = list(tx)?;
    let taken = |name: &str| others.iter().any(|other| other.name.to_lowercase() == name.to_lowercase());
    let name = std::iter::once(new.name.clone())
        .chain((2..).map(|number| format!("{} {number}", new.name)))
        .find(|name| !taken(name))
        .unwrap_or_default();
    let used = |stamp: Stamp| others.iter().filter(|other| other.stamp == stamp).count();
    let stamp = Stamp::PICTURES.into_iter().min_by_key(|stamp| used(*stamp)).unwrap_or(Stamp::Other);
    let painted = |color: Color| others.iter().filter(|other| other.color == color).count();
    let color = Color::ALL.into_iter().min_by_key(|color| painted(*color)).unwrap_or(Color::Blue);
    tx.execute(
        "INSERT INTO accounts
         (id, mailbox, address, name, sender_name, provider, stamp, color, state, unread, servers, certificate, oauth, version)
         VALUES (?1, ?2, ?3, ?4, '', ?5, ?6, ?7, ?8, 0, ?9, ?10, ?11, 1)",
        params![
            new.id,
            new.mailbox,
            new.address,
            name,
            new.provider,
            text(&stamp)?,
            text(&color)?,
            text(&AccountState::Syncing)?,
            text(&new.sign_in.servers)?,
            new.sign_in.certificate,
            new.sign_in.oauth,
        ],
    )?;
    Ok(get(tx, &new.id)?.map(|mailbox| mailbox.account))
}

/// Saves another sign-in of a mailbox. Nothing when the mailbox is gone.
pub(super) fn set_sign_in(tx: &Transaction<'_>, id: &str, sign_in: &SignIn) -> Result<Option<Account>> {
    tx.execute(
        "UPDATE accounts SET servers = ?2, certificate = ?3, oauth = ?4, state = ?5, version = version + 1 WHERE id = ?1",
        params![id, text(&sign_in.servers)?, sign_in.certificate, sign_in.oauth, text(&AccountState::Syncing)?],
    )?;
    Ok(get(tx, id)?.map(|mailbox| mailbox.account))
}

pub(super) fn update(tx: &Transaction<'_>, change: &UpdateAccount) -> Result<Option<Account>> {
    let stamp = change.stamp.as_ref().map(text).transpose()?;
    let color = change.color.as_ref().map(text).transpose()?;
    tx.execute(
        "UPDATE accounts SET name = coalesce(?2, name), sender_name = coalesce(?3, sender_name), stamp = coalesce(?4, stamp),
         color = coalesce(?5, color)
         WHERE id = ?1",
        params![change.id, change.name, change.sender_name, stamp, color],
    )?;
    Ok(get(tx, &change.id)?.map(|mailbox| mailbox.account))
}

pub(super) fn remove(tx: &Transaction<'_>, id: &str) -> Result<bool> {
    Ok(tx.execute("DELETE FROM accounts WHERE id = ?1", [id])? > 0)
}

/// Answers whether something changed.
pub(super) fn set_state(tx: &Transaction<'_>, id: &str, state: &AccountState) -> Result<bool> {
    Ok(tx.execute("UPDATE accounts SET state = ?2 WHERE id = ?1 AND state <> ?2", params![id, text(state)?])? > 0)
}

/// Answers whether something changed.
pub(super) fn set_unread(tx: &Transaction<'_>, id: &str, unread: u32) -> Result<bool> {
    Ok(tx.execute("UPDATE accounts SET unread = ?2 WHERE id = ?1 AND unread <> ?2", params![id, unread])? > 0)
}

/// After a start nothing is known about the connections. Only a refused sign-in stays refused.
pub(super) fn forget_states(tx: &Transaction<'_>) -> Result<()> {
    tx.execute(
        "UPDATE accounts SET state = ?1 WHERE state <> ?2",
        params![text(&AccountState::Syncing)?, text(&AccountState::SignInNeeded)?],
    )?;
    Ok(())
}
