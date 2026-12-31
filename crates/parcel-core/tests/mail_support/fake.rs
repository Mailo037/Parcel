//! A small IMAP server in memory. It can do what Dovecot does not: be Gmail, be old, and fail on purpose.
#![allow(dead_code, reason = "not every test file needs all of it")]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::time::sleep;

use super::mail_support::{date, letter};

/// What happens to a command.
pub enum Twist {
    Normal,
    Refuse,
    /// Refused in the words of this server.
    No(&'static str),
    /// The connection is gone before the command is carried out.
    Lose,
    /// The command is carried out, but the connection is gone before the answer.
    LoseAnswer,
    /// Only so many bytes of the answer arrive.
    Half(usize),
    /// The answer takes a while.
    Wait(Duration),
    /// The server says this and then OK, and does nothing.
    Say(String),
}

type Script = Box<dyn FnMut(&str) -> Twist + Send>;

pub struct Mail {
    pub uid: u32,
    /// The same in every folder of Gmail.
    pub id: u64,
    pub letter: i64,
    raw: Arc<Vec<u8>>,
}

pub struct Folder {
    pub name: &'static str,
    attributes: &'static str,
    validity: u32,
    next_uid: u32,
    pub mails: Vec<Mail>,
}

pub struct World {
    abilities: &'static str,
    pub folders: Vec<Folder>,
    flags: BTreeMap<u64, BTreeSet<String>>,
    next_id: u64,
    pub password_works: bool,
    /// What the next sign-ins get instead of an honest answer.
    pub welcomes: VecDeque<&'static str>,
    pub sign_ins: usize,
    /// Whoever waits for news loses the connection instead of hearing it.
    pub hangs_up: bool,
    /// Every command that arrived, without its tag.
    pub log: Vec<String>,
    script: Script,
}

impl World {
    fn is_gmail(&self) -> bool {
        self.abilities.contains("X-GM-EXT-1")
    }

    fn at(&self, folder: &str) -> usize {
        self.folders.iter().position(|other| other.name == folder).unwrap_or_else(|| panic!("no folder {folder}"))
    }

    pub fn folder(&mut self, name: &str) -> &mut Folder {
        let index = self.at(name);
        &mut self.folders[index]
    }

    pub fn letters(&self, folder: &str) -> Vec<i64> {
        self.folders[self.at(folder)].mails.iter().map(|mail| mail.letter).collect()
    }

    pub fn flags_of(&self, folder: &str, letter: i64) -> String {
        let mail = self.folders[self.at(folder)].mails.iter().find(|mail| mail.letter == letter).unwrap();
        self.flags[&mail.id].iter().cloned().collect::<Vec<_>>().join(" ")
    }

    /// A new mail in one folder. Gmail also puts it into the folder with everything.
    pub fn put(&mut self, folder: &str, letters: impl IntoIterator<Item = i64>, flags: &str) {
        for number in letters {
            self.put_mail(folder, number, letter(number), flags);
        }
    }

    pub fn put_mail(&mut self, folder: &str, number: i64, raw: Vec<u8>, flags: &str) -> u32 {
        self.next_id += 1;
        let (index, id) = (self.at(folder), self.next_id);
        self.flags.insert(id, flags.split_whitespace().map(str::to_owned).collect());
        self.add(index, id, number, Arc::new(raw))
    }

    fn add(&mut self, index: usize, id: u64, letter: i64, raw: Arc<Vec<u8>>) -> u32 {
        if let Some(there) = self.folders[index].mails.iter().find(|mail| mail.id == id) {
            return there.uid;
        }
        let folder = &mut self.folders[index];
        let uid = folder.next_uid;
        folder.next_uid += 1;
        folder.mails.push(Mail { uid, id, letter, raw: raw.clone() });
        if self.is_gmail() {
            if self.hides(index) {
                for (other, folder) in self.folders.iter_mut().enumerate() {
                    folder.mails.retain(|mail| other == index || mail.id != id);
                }
            } else if let Some(all) = self.folders.iter().position(|folder| folder.attributes.contains("\\All")) {
                self.add(all, id, letter, raw);
            }
        }
        uid
    }

    /// Mail in the bin and in spam of Gmail is nowhere else.
    fn hides(&self, index: usize) -> bool {
        ["\\Trash", "\\Junk"].iter().any(|job| self.folders[index].attributes.contains(job))
    }

    /// Puts a mail into another folder as well.
    pub fn copy(&mut self, from: &str, uid: u32, to: &str) -> u32 {
        let mail = self.folder(from).mails.iter().find(|mail| mail.uid == uid).unwrap();
        let (mut id, letter, raw) = (mail.id, mail.letter, mail.raw.clone());
        if !self.is_gmail() {
            self.next_id += 1;
            let flags = self.flags[&id].iter().filter(|flag| *flag != "\\Deleted").cloned().collect();
            id = self.next_id;
            self.flags.insert(id, flags);
        }
        let to = self.at(to);
        self.add(to, id, letter, raw)
    }

    pub fn remove(&mut self, folder: &str, letter: i64) {
        self.folder(folder).mails.retain(|mail| mail.letter != letter);
    }

    pub fn uid(&mut self, folder: &str, letter: i64) -> u32 {
        self.folder(folder).mails.iter().find(|mail| mail.letter == letter).unwrap().uid
    }

    pub fn set_flags(&mut self, folder: &str, letter: i64, flags: &str) {
        let id = self.folder(folder).mails.iter().find(|mail| mail.letter == letter).unwrap().id;
        self.flags.insert(id, flags.split_whitespace().map(str::to_owned).collect());
    }

    /// The letters in a folder that are not marked as deleted, with their flags.
    pub fn alive(&self, folder: &str) -> Vec<(i64, String)> {
        let mut alive: Vec<_> = self.letters(folder).into_iter().map(|letter| (letter, String::new())).collect();
        for ((_, flags), mail) in alive.iter_mut().zip(&self.folders[self.at(folder)].mails) {
            *flags = self.flags[&mail.id].iter().cloned().collect::<Vec<_>>().join(" ");
        }
        alive.retain(|(_, flags)| !flags.contains("\\Deleted"));
        alive.sort();
        alive
    }

    /// Moves a mail as another program does it. The last one of these letters is taken, older ones may be marked as deleted.
    pub fn shift(&mut self, from: &str, letter: i64, to: &str) {
        let uid = self.folder(from).mails.iter().rev().find(|mail| mail.letter == letter).unwrap().uid;
        self.copy(from, uid, to);
        if !from.contains("All Mail") {
            self.folder(from).mails.retain(|mail| mail.uid != uid);
        }
    }

    /// Writes every mail of a folder anew, as after a move to another kind of server.
    pub fn rewrite(&mut self, folder: &str, change: impl Fn(&[u8]) -> Vec<u8>) {
        for mail in &mut self.folder(folder).mails {
            mail.raw = Arc::new(change(&mail.raw));
        }
    }

    pub fn commands(&self, start: &str) -> usize {
        self.log.iter().filter(|command| command.starts_with(start)).count()
    }
}

pub struct Fake {
    pub port: u16,
    world: Arc<Mutex<World>>,
    changes: watch::Sender<u64>,
    /// Grows when everybody is thrown out.
    doors: watch::Sender<u64>,
}

impl Fake {
    pub async fn start(abilities: &'static str, folders: &[(&'static str, &'static str)]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let folder = |(index, (name, attributes)): (usize, &(&'static str, &'static str))| Folder {
            name,
            attributes,
            validity: 70 + index as u32,
            next_uid: 5,
            mails: vec![],
        };
        let world = World {
            abilities,
            folders: folders.iter().enumerate().map(folder).collect(),
            flags: BTreeMap::new(),
            next_id: 1_000_000_000_000,
            password_works: true,
            welcomes: VecDeque::new(),
            sign_ins: 0,
            hangs_up: false,
            log: vec![],
            script: Box::new(|_| Twist::Normal),
        };
        let fake = Self {
            port: listener.local_addr().unwrap().port(),
            world: Arc::new(Mutex::new(world)),
            changes: watch::Sender::new(0),
            doors: watch::Sender::new(0),
        };
        let (world, changes, doors) = (fake.world.clone(), fake.changes.clone(), fake.doors.clone());
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (world, changes, mut doors) = (world.clone(), changes.clone(), doors.subscribe());
                tokio::spawn(async move {
                    let guest = Guest { stream: BufReader::new(stream), world, changes, folder: None };
                    tokio::select! {
                        biased;
                        _ = doors.changed() => {}
                        _ = guest.serve() => {}
                    }
                });
            }
        });
        fake
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap()
    }

    /// Changes something as another mail program would. Whoever waits hears about it.
    pub fn change(&self, change: impl FnOnce(&mut World)) {
        change(&mut self.world());
        self.changes.send_modify(|number| *number += 1);
    }

    /// Decides what happens to each command from now on.
    pub fn script(&self, script: impl FnMut(&str) -> Twist + Send + 'static) {
        self.world().script = Box::new(script);
    }

    /// All mails of a folder get new numbers, as after a repair of the server.
    pub fn count_anew(&self, folder: &str) {
        let mut world = self.world();
        let folder = world.folder(folder);
        folder.validity += 100;
        folder.next_uid = 1;
        for mail in &mut folder.mails {
            mail.uid = folder.next_uid;
            folder.next_uid += 1;
        }
        drop(world);
        // A connection never sees two numbers for the same mail.
        self.throw_everybody_out();
    }

    pub fn throw_everybody_out(&self) {
        self.doors.send_modify(|number| *number += 1);
    }
}

/// A server with the most common folders and these abilities.
pub async fn plain(abilities: &'static str) -> Fake {
    let folders = [
        ("INBOX", ""),
        ("Drafts", "\\Drafts"),
        ("Sent", "\\Sent"),
        ("Archive", "\\Archive"),
        ("Junk", "\\Junk"),
        ("Trash", "\\Trash"),
    ];
    Fake::start(abilities, &folders).await
}

struct Guest {
    stream: BufReader<TcpStream>,
    world: Arc<Mutex<World>>,
    changes: watch::Sender<u64>,
    folder: Option<&'static str>,
}

/// The keys of a search one by one, without the quotes around a text.
fn keys(command: &str) -> VecDeque<String> {
    let (mut keys, mut letters) = (VecDeque::new(), command.chars().peekable());
    while let Some(letter) = letters.next() {
        match letter {
            ' ' => {}
            '"' => {
                let mut text = String::new();
                while let Some(letter) = letters.next().filter(|letter| *letter != '"') {
                    text.push(if letter == '\\' { letters.next().unwrap() } else { letter });
                }
                keys.push_back(text);
            }
            _ => {
                let mut word = String::from(letter);
                while let Some(letter) = letters.next_if(|letter| *letter != ' ') {
                    word.push(letter);
                }
                keys.push_back(word);
            }
        }
    }
    keys
}

/// Whether the next key is true for a mail. A server only looks for a part of the line.
fn holds(keys: &mut VecDeque<String>, mail: &Mail, flags: &BTreeSet<String>) -> bool {
    let mut next = || keys.pop_front().unwrap();
    match next().as_str() {
        "UNDELETED" => !flags.contains("\\Deleted"),
        "HEADER" => {
            let (start, text) = (format!("{}:", next().to_lowercase()), next().to_lowercase());
            let raw = String::from_utf8_lossy(&mail.raw).to_lowercase();
            let (header, _) = raw.split_once("\r\n\r\n").unwrap();
            header.lines().any(|line| line.strip_prefix(&start).is_some_and(|line| line.contains(&text)))
        }
        "UID" => within(&next(), mail.uid, u32::MAX),
        key => panic!("this server does not know {key}"),
    }
}

impl Guest {
    async fn line(&mut self) -> Option<String> {
        let mut line = String::new();
        (self.stream.read_line(&mut line).await.ok()? > 0).then(|| line.trim_end().to_owned())
    }

    async fn say(&mut self, text: &[u8]) -> Option<()> {
        self.stream.get_mut().write_all(text).await.ok()
    }

    /// Ends when the connection does.
    async fn serve(mut self) -> Option<()> {
        self.say(b"* OK ready\r\n").await?;
        loop {
            let line = self.line().await?;
            let (tag, command) = line.split_once(' ')?;
            if command.starts_with("AUTHENTICATE") {
                self.say(b"+ \r\n").await?;
                self.line().await?;
                let answer = {
                    let mut world = self.world.lock().unwrap();
                    world.sign_ins += 1;
                    let honest = if world.password_works { "OK welcome" } else { "NO [AUTHENTICATIONFAILED] wrong password" };
                    world.welcomes.pop_front().unwrap_or(honest)
                };
                self.say(format!("{tag} {answer}\r\n").as_bytes()).await?;
                continue;
            }
            let mut raw = vec![];
            if let Some((_, size)) = command.strip_suffix('}').and_then(|command| command.rsplit_once('{')) {
                self.say(b"+ go on\r\n").await?;
                raw = vec![0; size.parse().ok()?];
                self.stream.read_exact(&mut raw).await.ok()?;
                self.line().await?;
            }
            let twist = {
                let mut world = self.world.lock().unwrap();
                world.log.push(command.to_owned());
                (world.script)(command)
            };
            match twist {
                Twist::Lose => return None,
                Twist::Refuse => {
                    self.say(format!("{tag} NO not today\r\n").as_bytes()).await?;
                    continue;
                }
                Twist::No(words) => {
                    self.say(format!("{tag} NO {words}\r\n").as_bytes()).await?;
                    continue;
                }
                Twist::Say(answer) => {
                    self.say(format!("{answer}{tag} OK done\r\n").as_bytes()).await?;
                    continue;
                }
                _ => {}
            }
            if command == "IDLE" {
                self.idle(tag).await?;
                continue;
            }
            let answer = self.carry_out(command, raw);
            match twist {
                Twist::LoseAnswer => return None,
                Twist::Wait(time) => sleep(time).await,
                Twist::Half(size) => {
                    self.say(&answer[..size.min(answer.len())]).await?;
                    return None;
                }
                _ => {}
            }
            self.say(&answer).await?;
            let code = self.code(command);
            self.say(format!("{tag} OK {code}done\r\n").as_bytes()).await?;
        }
    }

    /// Where an uploaded mail went. Only some servers tell it.
    fn code(&self, command: &str) -> String {
        let mut world = self.world.lock().unwrap();
        if !command.starts_with("APPEND") || !world.abilities.contains("UIDPLUS") {
            return String::new();
        }
        let folder = world.folder(command.split('"').nth(1).unwrap());
        format!("[APPENDUID {} {}] ", folder.validity, folder.next_uid - 1)
    }

    async fn idle(&mut self, tag: &str) -> Option<()> {
        let mut changes = self.changes.subscribe();
        self.say(b"+ waiting\r\n").await?;
        loop {
            tokio::select! {
                _ = changes.changed() => {
                    let folder = self.folder?;
                    let count = {
                        let mut world = self.world.lock().unwrap();
                        if world.hangs_up {
                            return None;
                        }
                        world.folder(folder).mails.len()
                    };
                    self.say(format!("* {count} EXISTS\r\n").as_bytes()).await?;
                }
                line = self.line() => {
                    assert_eq!(line?, "DONE");
                    return self.say(format!("{tag} OK done\r\n").as_bytes()).await;
                }
            }
        }
    }

    fn carry_out(&mut self, command: &str, raw: Vec<u8>) -> Vec<u8> {
        let mut world = self.world.lock().unwrap();
        let world = &mut *world;
        let mut answer = String::new();
        let quoted = |text: &str| text.split('"').nth(1).unwrap_or_default().to_owned();
        let known = |world: &World, name: &str| world.folders[world.at(name)].name;
        let by_uid = command.starts_with("UID ");
        let words: Vec<&str> = command.trim_start_matches("UID ").splitn(3, ' ').collect();
        let here = self.folder.unwrap_or("INBOX");
        match words[0] {
            "CAPABILITY" => answer = format!("* CAPABILITY IMAP4rev1 {}\r\n", world.abilities),
            "LIST" => {
                for folder in &world.folders {
                    answer += &format!("* LIST ({}) \"/\" \"{}\"\r\n", folder.attributes, folder.name);
                }
            }
            "SELECT" => {
                let name = known(world, &quoted(command));
                self.folder = Some(name);
                let folder = world.folder(name);
                answer = format!(
                    "* FLAGS (\\Seen)\r\n* {} EXISTS\r\n* 0 RECENT\r\n* OK [UIDVALIDITY {}] ok\r\n* OK [UIDNEXT {}] ok\r\n",
                    folder.mails.len(),
                    folder.validity,
                    folder.next_uid
                );
            }
            "FETCH" => return fetch(world, here, words[1], words[2], by_uid),
            "SEARCH" => {
                let wanted = command.split_once("SEARCH ").unwrap().1;
                let found = world.folders[world.at(here)].mails.iter().filter(|mail| {
                    let mut keys = keys(wanted);
                    let mut all = true;
                    while !keys.is_empty() {
                        all &= holds(&mut keys, mail, &world.flags[&mail.id]);
                    }
                    all
                });
                let uids: Vec<String> = found.map(|mail| mail.uid.to_string()).collect();
                answer = format!("* SEARCH {}\r\n", uids.join(" ")).replace("SEARCH \r", "SEARCH\r");
            }
            "STORE" => {
                let names: Vec<String> = words[2].split(['(', ')']).nth(1).unwrap().split(' ').map(str::to_owned).collect();
                let ids: Vec<u64> =
                    world.folder(here).mails.iter().filter(|mail| within(words[1], mail.uid, 0)).map(|mail| mail.id).collect();
                for id in ids {
                    let flags = world.flags.get_mut(&id).unwrap();
                    if words[2].starts_with('+') {
                        flags.extend(names.iter().cloned());
                    } else {
                        flags.retain(|flag| !names.contains(flag));
                    }
                }
            }
            verb @ ("COPY" | "MOVE") => {
                assert!(verb == "COPY" || world.abilities.contains("MOVE"), "this server does not know MOVE");
                let to = known(world, &quoted(command));
                let uids: Vec<u32> =
                    world.folder(here).mails.iter().map(|mail| mail.uid).filter(|uid| within(words[1], *uid, 0)).collect();
                for uid in uids {
                    let new = world.copy(here, uid, to);
                    let validity = world.folder(to).validity;
                    if world.abilities.contains("UIDPLUS") {
                        answer += &format!("* OK [COPYUID {validity} {uid} {new}] there\r\n");
                    }
                    if verb == "MOVE" {
                        world.folder(here).mails.retain(|mail| mail.uid != uid);
                    }
                }
            }
            "EXPUNGE" => {
                let deleted: BTreeSet<u64> =
                    world.flags.iter().filter(|(_, flags)| flags.contains("\\Deleted")).map(|(id, _)| *id).collect();
                assert!(!by_uid || world.abilities.contains("UIDPLUS"), "this server does not know UID EXPUNGE");
                let hit = |mail: &Mail| deleted.contains(&mail.id) && (!by_uid || within(words[1], mail.uid, 0));
                world.folder(here).mails.retain(|mail| !hit(mail));
                for id in deleted {
                    world.flags.get_mut(&id).unwrap().remove("\\Deleted");
                }
            }
            "APPEND" => {
                let name = known(world, &quoted(command));
                let day = command.rsplit('"').nth(1).unwrap();
                let number = (0..20_000).find(|number| date(*number) == day).unwrap_or(-1);
                let flags = command.split(['(', ')']).nth(1).unwrap();
                world.put_mail(name, number, raw, flags);
            }
            "CREATE" => {
                let name: &'static str = quoted(command).leak();
                world.folders.push(Folder { name, attributes: "", validity: 90, next_uid: 1, mails: vec![] });
            }
            _ => {}
        }
        answer.into_bytes()
    }
}

/// Whether a number is in a set like `3:5,9` or `7:*`.
pub fn within(set: &str, number: u32, last: u32) -> bool {
    set.split(',').any(|range| {
        let (from, to) = range.split_once(':').unwrap_or((range, range));
        let read = |text: &str| text.parse().unwrap_or(last);
        let (from, to) = (read(from), read(to));
        (from.min(to)..=from.max(to)).contains(&number)
    })
}

fn fetch(world: &mut World, folder: &'static str, set: &str, wanted: &str, by_uid: bool) -> Vec<u8> {
    let mut answer = vec![];
    let mails = &world.folders[world.at(folder)].mails;
    let last = mails.last().map_or(0, |mail| if by_uid { mail.uid } else { mails.len() as u32 });
    for (index, mail) in mails.iter().enumerate() {
        let position = index as u32 + 1;
        if !within(set, if by_uid { mail.uid } else { position }, last) {
            continue;
        }
        let flags = world.flags[&mail.id].iter().cloned().collect::<Vec<_>>().join(" ");
        answer.extend(format!("* {position} FETCH (UID {}", mail.uid).bytes());
        for (name, value) in [
            ("FLAGS", format!("({flags})")),
            ("INTERNALDATE", format!("\"{}\"", date(mail.letter))),
            ("RFC822.SIZE", mail.raw.len().to_string()),
            ("X-GM-MSGID", mail.id.to_string()),
        ] {
            if wanted.contains(name) {
                answer.extend(format!(" {name} {value}").bytes());
            }
        }
        let end = mail.raw.windows(4).position(|bytes| bytes == b"\r\n\r\n").unwrap() + 4;
        // `BODY.PEEK[TEXT]<0.8192>` only asks for the beginning.
        let start = wanted.split_once("[TEXT]<0.").and_then(|(_, rest)| rest.split_once('>')?.0.parse().ok());
        let start = start.map_or(mail.raw.len(), |start: usize| mail.raw.len().min(end + start));
        for (name, shown, bytes) in [
            ("[HEADER.FIELDS (DATE)]", "BODY.PEEK[HEADER.FIELDS", &mail.raw[..end]),
            ("[TEXT]<0>", "BODY.PEEK[TEXT]", &mail.raw[end..start]),
            ("[]<0>", "BODY.PEEK[]", &mail.raw[..]),
        ] {
            if wanted.contains(shown) {
                answer.extend(format!(" BODY{name} {{{}}}\r\n", bytes.len()).bytes());
                answer.extend(bytes);
            }
        }
        answer.extend(b")\r\n");
    }
    answer
}
