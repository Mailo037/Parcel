//! Checking addresses and finding out who gets an answer.

use parcel_model::{Answer, ApiError, ApiResult, ErrorCode, Mail, Person};

/// The address as it goes over the wire: the domain in ASCII, nothing in it that means something to a mail server.
pub fn clean(address: &str) -> Option<String> {
    let (user, domain) = address.trim().rsplit_once('@')?;
    // Quoted user names are allowed by the standard, but no provider hands them out.
    let odd = |c: char| !c.is_ascii() || c.is_ascii_control() || r#" ()<>[]:;@\,""#.contains(c);
    if user.is_empty() || user.len() > 64 || user.contains(odd) {
        return None;
    }
    let url::Host::Domain(domain) = url::Host::parse(domain).ok()? else { return None };
    let label = |label: &str| {
        !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && !label.starts_with('-')
    };
    domain.split('.').all(label).then(|| format!("{user}@{domain}"))
}

/// The same people with clean addresses, each address once.
pub fn clean_all(people: &[Person]) -> ApiResult<Vec<Person>> {
    let mut clean_people: Vec<Person> = vec![];
    for person in people {
        let address = clean(&person.address).ok_or(ApiError::new(ErrorCode::RecipientInvalid))?;
        if !clean_people.iter().any(|known| known.address.eq_ignore_ascii_case(&address)) {
            clean_people.push(Person { name: person.name.clone(), address });
        }
    }
    Ok(clean_people)
}

/// Whether both reach the same mailbox. Gmail ignores dots and has two domains, and many providers ignore
/// everything after a plus.
fn same_mailbox(a: &str, b: &str) -> bool {
    let plain = |address: &str| {
        let address = address.trim().to_lowercase();
        let Some((user, domain)) = address.rsplit_once('@') else { return address };
        let user = user.split_once('+').map_or(user, |(user, _)| user);
        match domain {
            "gmail.com" | "googlemail.com" => format!("{}@gmail.com", user.replace('.', "")),
            _ => format!("{user}@{domain}"),
        }
    };
    plain(a) == plain(b)
}

/// To and Cc of an answer. `own` are the addresses of the connected mailboxes, they do not write to themselves.
pub fn answer(mail: &Mail, how: Answer, own: &[String]) -> (Vec<Person>, Vec<Person>) {
    let mine = |person: &Person| own.iter().any(|address| same_mailbox(address, &person.address));
    let writer = if mail.row.outgoing {
        mail.row.to.clone()
    } else if mail.reply_to.iter().any(|person| clean(&person.address).is_some()) {
        mail.reply_to.clone()
    } else {
        vec![mail.row.from.clone()]
    };
    match how {
        Answer::Forward => (vec![], vec![]),
        Answer::Reply => (once(writer, &[]), vec![]),
        Answer::ReplyAll => {
            let to = once(writer, &[]);
            let others = mail.row.to.iter().chain(&mail.cc).filter(|person| !mine(person)).cloned().collect();
            let cc = once(others, &to);
            (to, cc)
        }
    }
}

fn once(people: Vec<Person>, known: &[Person]) -> Vec<Person> {
    let mut left: Vec<Person> = vec![];
    for person in people {
        let same = |other: &Person| other.address.eq_ignore_ascii_case(&person.address);
        if !person.address.is_empty() && !known.iter().any(same) && !left.iter().any(same) {
            left.push(person);
        }
    }
    left
}

/// "Re: Lunch" stays as it is, "AW: Lunch" too.
pub fn subject(original: &str, how: Answer) -> String {
    let (prefix, known): (_, &[&str]) = match how {
        Answer::Forward => ("Fwd: ", &["fwd", "fw", "wg", "tr", "rv", "i", "vs", "doorst"]),
        _ => ("Re: ", &["re", "aw", "sv", "antw", "odp", "ynt", "vs", "res"]),
    };
    let first = original.split_once(':').map(|(first, _)| first.trim().to_lowercase()).unwrap_or_default();
    // Some programs count: "Re[2]: Lunch".
    let word = first.split(['[', '(']).next().unwrap_or_default();
    if known.contains(&word) { original.trim().to_owned() } else { format!("{prefix}{}", original.trim()) }
}

#[cfg(test)]
mod tests {
    use parcel_model::{FolderRole, MailBody, MailRow};

    use super::*;

    fn person(address: &str) -> Person {
        Person { name: String::new(), address: address.into() }
    }

    fn mail(from: &str, to: &[&str], cc: &[&str]) -> Mail {
        Mail {
            row: MailRow {
                id: 1,
                account: "a".into(),
                folder: FolderRole::Inbox,
                from: person(from),
                to: to.iter().map(|to| person(to)).collect(),
                outgoing: false,
                subject: String::new(),
                snippet: String::new(),
                date: 0,
                unread: false,
                starred: false,
                answered: false,
                has_files: false,
                code: None,
                snoozed: None,
                back: None,
            },
            cc: cc.iter().map(|cc| person(cc)).collect(),
            bcc: vec![],
            reply_to: vec![],
            body: MailBody::default(),
            files: vec![],
        }
    }

    fn addresses(people: &[Person]) -> Vec<&str> {
        people.iter().map(|person| person.address.as_str()).collect()
    }

    #[test]
    fn addresses_are_checked() {
        for (address, result) in [
            (" jonas@Example.com ", Some("jonas@example.com")),
            ("o'neil+tag@mail.example", Some("o'neil+tag@mail.example")),
            ("post@bücher.example", Some("post@xn--bcher-kva.example")),
            ("ana@localhost", Some("ana@localhost")),
            ("no-at.example", None),
            ("@example.com", None),
            ("a@", None),
            ("a b@example.com", None),
            ("a@exa mple.com", None),
            ("a@b..example", None),
            ("a@[127.0.0.1]", None),
            ("a>\r\nRCPT TO:<b@example.com", None),
            ("jürgen@example.com", None),
        ] {
            assert_eq!(clean(address).as_deref(), result, "{address}");
        }
    }

    #[test]
    fn an_answer_reaches_the_right_people() {
        let own = ["me@x.example".to_owned(), "Work@x.example".to_owned()];
        let mut mail =
            mail("ann@y.example", &["ME@x.example", "bob@y.example"], &["work@x.example", "ann@y.example", "cy@y.example"]);
        let (to, cc) = answer(&mail, Answer::Reply, &own);
        assert_eq!((addresses(&to), addresses(&cc)), (vec!["ann@y.example"], vec![]));
        let (to, cc) = answer(&mail, Answer::ReplyAll, &own);
        assert_eq!((addresses(&to), addresses(&cc)), (vec!["ann@y.example"], vec!["bob@y.example", "cy@y.example"]));

        mail.reply_to = vec![person("list@y.example")];
        assert_eq!(addresses(&answer(&mail, Answer::Reply, &own).0), ["list@y.example"]);

        // Some shops write only a name there.
        mail.reply_to = vec![person(""), person("Support")];
        assert_eq!(addresses(&answer(&mail, Answer::Reply, &own).0), ["ann@y.example"]);

        mail.row.outgoing = true;
        mail.row.to = vec![person("bob@y.example")];
        assert_eq!(addresses(&answer(&mail, Answer::Reply, &own).0), ["bob@y.example"], "a follow-up goes to the same people");
        assert_eq!(answer(&mail, Answer::Forward, &own), (vec![], vec![]));
    }

    #[test]
    fn nobody_answers_to_their_own_mailbox_in_another_spelling() {
        let own = ["ana.bell@gmail.com".to_owned(), "me@x.example".to_owned()];
        let mail = mail("ann@y.example", &["AnaBell@googlemail.com", "me+club@x.example"], &["m.e@x.example"]);
        assert_eq!(addresses(&answer(&mail, Answer::ReplyAll, &own).1), ["m.e@x.example"]);
    }

    #[test]
    fn a_subject_gets_one_prefix() {
        for (original, how, result) in [
            ("Lunch", Answer::Reply, "Re: Lunch"),
            ("RE: Lunch", Answer::ReplyAll, "RE: Lunch"),
            ("AW: Lunch", Answer::Reply, "AW: Lunch"),
            ("Re[2]: Lunch", Answer::Reply, "Re[2]: Lunch"),
            ("Note: Lunch", Answer::Reply, "Re: Note: Lunch"),
            ("Re: Lunch", Answer::Forward, "Fwd: Re: Lunch"),
            ("Fw: Lunch", Answer::Forward, "Fw: Lunch"),
        ] {
            assert_eq!(subject(original, how), result);
        }
    }
}
