//! Finding mail by its words.
//!
//! `mail_find` holds the names, addresses, subject and first words of every mail and follows `mails` by
//! itself. `mail_find_text` holds the whole text and the file names, as far as they were ever read. Both
//! keep pieces of three letters, so a word is found in its middle too, in every script, with accents or
//! without. Shorter words are looked for in the list fields only.

use parcel_model::{AccountId, MailId, MailPage, SearchMail};
use rusqlite::types::Value;
use rusqlite::{Result, Transaction, params};

use super::content::Content;
use super::lists::{self, Cursor};

/// So much of a text is kept for searching. The beginning of a long mail says what it is about.
const TEXT: usize = 32 * 1024;
/// Pieces shorter than this are not in the index.
const PIECE: usize = 3;

/// The words of a search, each one once, without quotes that would end it early.
pub fn terms(words: &str) -> Vec<String> {
    let mut terms: Vec<String> = vec![];
    for word in words.split_whitespace() {
        let word = word.replace('"', "");
        if !word.is_empty() && !terms.iter().any(|other| other.to_lowercase() == word.to_lowercase()) {
            terms.push(word);
        }
    }
    terms
}

/// One page of the mails that have every word. The bin is left out, and so is mail that shows nowhere.
pub fn page(tx: &Transaction<'_>, params: &SearchMail, cursor: Option<Cursor>) -> Result<(MailPage, Vec<(AccountId, MailId)>)> {
    let terms = terms(&params.words);
    if terms.is_empty() {
        return Ok((MailPage::default(), vec![]));
    }
    let mut sql = "m.role IS NOT NULL AND m.role <> 'bin'".to_owned();
    let mut values: Vec<Value> = vec![];
    for term in terms {
        if term.chars().count() >= PIECE {
            sql.push_str(
                " AND (m.id IN (SELECT rowid FROM mail_find WHERE mail_find MATCH ?)
                       OR m.id IN (SELECT rowid FROM mail_find_text WHERE mail_find_text MATCH ?))",
            );
            let phrase = format!("\"{term}\"");
            values.extend([Value::from(phrase.clone()), Value::from(phrase)]);
        } else {
            // Too short for the index. Capitals count here outside of A to Z, accents always.
            sql.push_str(
                " AND (m.from_name LIKE ? ESCAPE '\\' OR m.from_address LIKE ? ESCAPE '\\' OR m.subject LIKE ? ESCAPE '\\'
                       OR m.snippet LIKE ? ESCAPE '\\' OR m.recipients LIKE ? ESCAPE '\\')",
            );
            let pattern = format!("%{}%", term.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
            values.extend(std::iter::repeat_n(Value::from(pattern), 5));
        }
    }
    if let Some(account) = &params.account {
        sql.push_str(" AND m.account = ?");
        values.push(Value::from(account.clone()));
    }
    if params.unread_only {
        sql.push_str(" AND m.unread = 1");
    }
    if params.starred_only {
        sql.push_str(" AND m.starred = 1");
    }
    if params.with_files {
        sql.push_str(" AND m.has_files = 1");
    }
    lists::rows(tx, lists::BY_DATE, &sql, values, params.limit, cursor)
}

/// What of a read mail can be searched: its text and the names of its files.
pub fn words(content: &Content) -> String {
    let mut words = content.body.text.clone();
    for file in &content.files {
        words.push('\n');
        words.push_str(&file.name);
    }
    if words.len() > TEXT {
        let mut end = TEXT;
        while !words.is_char_boundary(end) {
            end -= 1;
        }
        words.truncate(end);
    }
    words
}

/// Keeps the words of a read mail. They stay when the text itself is let go to save room.
pub fn note(tx: &Transaction<'_>, id: MailId, words: &str) -> Result<()> {
    // The mail may have been deleted while its text was on the way.
    tx.prepare_cached("INSERT OR REPLACE INTO mail_find_text (rowid, body) SELECT id, ?2 FROM mails WHERE id = ?1")?
        .execute(params![id, words])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::super::schema;
    use super::*;

    fn base() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        for step in schema::STEPS {
            conn.execute_batch(step).unwrap();
        }
        conn
    }

    fn add(tx: &Transaction<'_>, account: &str, role: &str, from: &str, subject: &str, snippet: &str, to: &str) -> MailId {
        tx.execute(
            "INSERT INTO mails (account, role, unread, starred, answered, server, key, refs, date, outgoing, from_name, from_address,
                                recipients, subject, snippet, has_files, peeked, size)
             VALUES (?1, ?2, 1, 0, 0, 0, 'key', '', (SELECT count(*) FROM mails), 0, ?3, 'someone@x.example', ?6, ?4, ?5, 0, 1, 100)",
            params![account, role, from, subject, snippet, to],
        )
        .unwrap();
        tx.last_insert_rowid()
    }

    fn find(tx: &Transaction<'_>, words: &str) -> Vec<MailId> {
        let params = SearchMail { words: words.to_owned(), ..SearchMail::default() };
        page(tx, &params, None).unwrap().0.mails.iter().map(|mail| mail.id).collect()
    }

    #[test]
    fn every_word_has_to_be_there() {
        let mut conn = base();
        let tx = conn.transaction().unwrap();
        let bill = add(&tx, "a", "inbox", "Zoë Hart", "Rechnung für März", "Ihre Rechnung liegt bei", "[]");
        let trip = add(
            &tx,
            "a",
            "archive",
            "Bea",
            "Trip to Kyōto",
            "東京から京都へ",
            r#"[{"name":"Ana Belle","address":"ana@y.example"}]"#,
        );
        let gone = add(&tx, "b", "bin", "Bea", "Old trip", "", "[]");
        let hidden = add(&tx, "b", "inbox", "Bea", "Lost trip", "", "not json");
        tx.execute("UPDATE mails SET role = NULL WHERE id = ?1", [hidden]).unwrap();

        assert_eq!(find(&tx, "rechnung MARZ"), [bill], "capitals and accents do not count");
        assert_eq!(find(&tx, "zoe"), [bill]);
        assert_eq!(find(&tx, "echnu"), [bill], "the middle of a word");
        assert_eq!(find(&tx, "kyoto"), [trip]);
        assert_eq!(find(&tx, "京都"), [trip], "two letters are enough");
        assert_eq!(find(&tx, "Belle trip"), [trip], "recipients count");
        assert_eq!(find(&tx, "address"), Vec::<MailId>::new(), "the names of the JSON fields do not");
        assert_eq!(find(&tx, "trip"), [trip], "nothing from the bin, nothing that shows nowhere");
        assert_eq!(find(&tx, "rechnung kyoto"), Vec::<MailId>::new());
        assert_eq!(find(&tx, "  "), Vec::<MailId>::new());
        assert_eq!(find(&tx, r#"tr"ip" OR *"#), Vec::<MailId>::new(), "the words are words, not commands");
        assert_eq!(find(&tx, "100%"), Vec::<MailId>::new());
        let _ = gone;

        tx.execute("UPDATE mails SET subject = 'Paid' WHERE id = ?1", [bill]).unwrap();
        assert_eq!(find(&tx, "März"), Vec::<MailId>::new(), "the index follows a change");
        assert_eq!(find(&tx, "paid"), [bill]);
    }

    #[test]
    fn the_text_is_found_once_it_was_read() {
        let mut conn = base();
        let tx = conn.transaction().unwrap();
        let mail = add(&tx, "a", "inbox", "Bea", "Hello", "", "[]");
        assert_eq!(find(&tx, "submarine"), Vec::<MailId>::new());
        note(&tx, mail, "We take the yellow submarine\nplan.pdf").unwrap();
        note(&tx, mail, "We take the yellow submarine\nticket.pdf").unwrap();
        assert_eq!(find(&tx, "submarine ticket"), [mail]);
        assert_eq!(find(&tx, "plan.pdf"), Vec::<MailId>::new(), "a text that is read again replaces the old one");
        assert_eq!(find(&tx, "hello submarine"), [mail], "the words may be in different places");
        note(&tx, 999, "submarine").unwrap();
        tx.execute("DELETE FROM mails WHERE id = ?1", [mail]).unwrap();
        assert_eq!(find(&tx, "submarine"), Vec::<MailId>::new());
        let left: u32 = tx
            .query_row("SELECT count(*) FROM mail_find_text WHERE mail_find_text MATCH 'submarine'", [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 0, "nothing is left of a deleted mail");
    }

    #[test]
    fn filters_narrow_it_down() {
        let mut conn = base();
        let tx = conn.transaction().unwrap();
        let a = add(&tx, "a", "inbox", "Bea", "Concert", "", "[]");
        let b = add(&tx, "b", "spam", "Bea", "Concert", "", "[]");
        tx.execute("UPDATE mails SET unread = 0, starred = 1, has_files = 1 WHERE id = ?1", [b]).unwrap();
        let run = |change: fn(&mut SearchMail)| {
            let mut params = SearchMail { words: "concert".to_owned(), ..SearchMail::default() };
            change(&mut params);
            page(&tx, &params, None).unwrap().0.mails.iter().map(|mail| mail.id).collect::<Vec<_>>()
        };
        assert_eq!(run(|_| {}), [b, a], "newest first, spam included");
        assert_eq!(run(|p| p.account = Some("a".to_owned())), [a]);
        assert_eq!(run(|p| p.unread_only = true), [a]);
        assert_eq!(run(|p| p.starred_only = true), [b]);
        assert_eq!(run(|p| p.with_files = true), [b]);
    }

    #[test]
    fn older_mail_is_indexed_by_the_migration() {
        let mut conn = Connection::open_in_memory().unwrap();
        let (before, after) = schema::STEPS.split_at(3);
        for step in before {
            conn.execute_batch(step).unwrap();
        }
        conn.execute_batch(
            "INSERT INTO mails (account, role, unread, starred, answered, server, key, refs, date, outgoing, from_name, from_address,
                                recipients, subject, snippet, has_files, peeked, size)
             VALUES ('a', 'inbox', 1, 0, 0, 0, 'key', '', 1, 0, 'Bea', 'bea@y.example', '[]', 'Before', 'Words', 0, 1, 5000);",
        )
        .unwrap();
        for step in after {
            conn.execute_batch(step).unwrap();
        }
        assert_eq!(find(&conn.transaction().unwrap(), "before"), [1]);
    }

    #[test]
    fn words_of_a_long_text_are_cut_between_letters() {
        let mut content = Content::default();
        content.body.text = "ä".repeat(TEXT);
        content.files.push(parcel_model::MailFile {
            part: 2,
            name: "plan.pdf".to_owned(),
            mime: "application/pdf".to_owned(),
            size: 1,
            kind: parcel_model::FileKind::Document,
        });
        let words = words(&content);
        assert!(words.len() <= TEXT && words.chars().all(|letter| letter == 'ä'));
        content.body.text = "Hi".to_owned();
        assert_eq!(super::words(&content), "Hi\nplan.pdf");
    }
}
