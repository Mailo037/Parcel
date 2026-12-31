//! Whom the person writes with, for suggestions while typing an address.

use parcel_model::Person;
use rusqlite::{OptionalExtension, Result, Transaction, params, params_from_iter};

use super::words::split;

/// How much a mail counts that the person wrote to somebody.
pub const WRITTEN_TO: i64 = 10;
/// How much it counts to appear in a received mail.
pub const SEEN: i64 = 1;

/// Counts the people of a mail.
pub fn count<'a>(
    tx: &Transaction<'_>,
    account: &str,
    date: i64,
    people: impl Iterator<Item = &'a Person>,
    weight: i64,
) -> Result<()> {
    for person in people {
        let address = person.address.trim();
        if !address.contains('@') {
            continue;
        }
        let known: Option<(i64, String, i64)> = tx
            .prepare_cached("SELECT id, name, last FROM mail_people WHERE account = ?1 AND address = ?2")?
            .query_row(params![account, address], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .optional()?;
        let name = match &known {
            // The newest name counts, old mail is loaded last.
            Some((_, old, last)) if person.name.is_empty() || (*last > date && !old.is_empty()) => old,
            _ => person.name.trim(),
        };
        let (id, renamed) = match &known {
            Some((id, old, _)) => {
                tx.prepare_cached("UPDATE mail_people SET name = ?2, uses = uses + ?3, last = max(last, ?4) WHERE id = ?1")?
                    .execute(params![id, name, weight, date])?;
                (*id, old != name)
            }
            None => {
                tx.prepare_cached("INSERT INTO mail_people (account, address, name, uses, last) VALUES (?1, ?2, ?3, ?4, ?5)")?
                    .execute(params![account, address, name, weight, date])?;
                (tx.last_insert_rowid(), true)
            }
        };
        if renamed {
            tx.prepare_cached("DELETE FROM mail_words WHERE person = ?1")?.execute([id])?;
            for word in split(name).into_iter().chain(split(address)) {
                tx.prepare_cached("INSERT OR IGNORE INTO mail_words (word, person) VALUES (?1, ?2)")?
                    .execute(params![word, id])?;
            }
        }
    }
    Ok(())
}

/// People with words that start like every one of these, most used first. Without any words everybody counts.
pub fn find(tx: &Transaction<'_>, text: &str, limit: u32) -> Result<Vec<Person>> {
    let words = split(text);
    if words.is_empty() && !text.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut sql = String::from("SELECT name, address, max(last) FROM mail_people WHERE 1");
    for _ in &words {
        sql.push_str(" AND id IN (SELECT person FROM mail_words WHERE word >= ? AND word < ?)");
    }
    sql.push_str(" GROUP BY address ORDER BY sum(uses) DESC, max(last) DESC LIMIT ");
    sql.push_str(&limit.to_string());
    let bounds = words.into_iter().flat_map(|word| {
        let end = format!("{word}{}", char::MAX);
        [word, end]
    });
    tx.prepare_cached(&sql)?
        .query_map(params_from_iter(bounds), |row| Ok(Person { name: row.get(0)?, address: row.get(1)? }))?
        .collect()
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::super::schema;
    use super::*;

    fn person(name: &str, address: &str) -> Person {
        Person { name: name.into(), address: address.into() }
    }

    #[test]
    fn the_most_used_people_come_first() {
        let mut conn = Connection::open_in_memory().unwrap();
        schema::STEPS.iter().for_each(|step| conn.execute_batch(step).unwrap());
        let tx = conn.transaction().unwrap();
        let shop = person("Anna's Shop", "news@shop.example");
        let anna = person("Anna Müller-Bär", "a.mueller@y.example");
        for date in 0..8 {
            count(&tx, "one", date, [&shop].into_iter(), SEEN).unwrap();
        }
        count(&tx, "one", 5, [&anna].into_iter(), WRITTEN_TO).unwrap();
        let found = |words: &str| find(&tx, words, 5).unwrap();
        assert_eq!(found("ann"), [anna.clone(), shop.clone()], "one letter to somebody counts more than eight from a shop");
        for words in ["MULLER", "bar an", "a.mu", "mueller y.ex", " müller  "] {
            assert_eq!(found(words), std::slice::from_ref(&anna), "{words}");
        }
        for words in ["nna", "%", "_nna", "anna x"] {
            assert_eq!(found(words), [], "{words}");
        }

        // Another mailbox knows her too, with a newer name. An older one does not come back.
        count(&tx, "two", 9, [&person("Anna Bär", "A.Mueller@y.example")].into_iter(), SEEN).unwrap();
        count(&tx, "two", 3, [&person("A. M.", "a.mueller@y.example"), &person("nobody", "not an address")].into_iter(), SEEN)
            .unwrap();
        assert_eq!(found("anna")[0].name, "Anna Bär");
        assert_eq!(found("").len(), 2, "one person, however many mailboxes");
        assert_eq!(find(&tx, "", 1).unwrap().len(), 1);
    }
}
