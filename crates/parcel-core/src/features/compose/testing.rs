//! A pretended mailbox with a mail server on this computer.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use mail_parser::MessageParser;
use parcel_model::{
    Account, AccountId, AccountState, ApiError, ApiResult, Color, Endpoint, FileKind, FolderRole, Mail, MailBody, MailFile,
    MailId, MailRow, Person, Security, ServerSettings, Stamp,
};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

use super::Compose;
use super::desk::Desk;
use crate::features::Feature;
use crate::features::accounts::{Access, Proof};
use crate::{Context, FileContent, OauthClients, Platform};

#[derive(Debug, Clone)]
pub struct Stored {
    pub id: MailId,
    pub account: AccountId,
    pub folder: FolderRole,
    pub raw: Vec<u8>,
}

/// What the mail server does with the next mails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Friendly,
    /// Does not know recipients whose address begins with "no".
    Picky,
    /// Hangs up as soon as it has the whole mail.
    Rude,
    /// Gives every mail another Message-ID, like Outlook.
    Renaming,
}

pub struct FakeDesk {
    pub mails: Mutex<Vec<Stored>>,
    pub accounts: Mutex<Vec<Account>>,
    pub answered: Mutex<Vec<MailId>>,
    pub replies: Mutex<Vec<String>>,
    /// The mails that arrived at the server, with their envelopes.
    pub arrived: Mutex<Vec<(Vec<String>, String)>>,
    pub mood: Mutex<Mood>,
    pub port: Mutex<u16>,
    pub proof: Mutex<Proof>,
}

pub fn account(id: &str, address: &str) -> Account {
    Account {
        id: id.into(),
        name: id.into(),
        address: address.into(),
        sender_name: "Mara Lindholm".into(),
        provider: "other".into(),
        stamp: Stamp::Studio,
        color: Color::Violet,
        state: AccountState::Ready,
        unread: 0,
    }
}

pub fn person(address: &str) -> Person {
    Person { name: String::new(), address: address.into() }
}

impl FakeDesk {
    pub async fn new() -> Arc<Self> {
        let desk = Arc::new(Self {
            mails: Mutex::default(),
            accounts: Mutex::new(vec![account("studio", "mara@studio.example"), account("home", "mara@home.example")]),
            answered: Mutex::default(),
            replies: Mutex::default(),
            arrived: Mutex::default(),
            mood: Mutex::new(Mood::Friendly),
            port: Mutex::new(0),
            proof: Mutex::new(Proof::Password("secret".into())),
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        *desk.port.lock().unwrap() = listener.local_addr().unwrap().port();
        tokio::spawn(serve(listener, desk.clone()));
        desk
    }

    pub fn put(&self, folder: FolderRole, raw: &str) -> MailId {
        self.add("studio", folder, raw.replace('\n', "\r\n").into_bytes())
    }

    fn add(&self, account: &str, folder: FolderRole, raw: Vec<u8>) -> MailId {
        let mut mails = self.mails.lock().unwrap();
        let id = 1 + mails.iter().map(|mail| mail.id).max().unwrap_or(100);
        mails.push(Stored { id, account: account.into(), folder, raw });
        id
    }

    pub fn folder(&self, folder: FolderRole) -> Vec<Stored> {
        self.mails.lock().unwrap().iter().filter(|mail| mail.folder == folder).cloned().collect()
    }

    fn raw(&self, id: MailId) -> ApiResult<Stored> {
        self.mails.lock().unwrap().iter().find(|mail| mail.id == id).cloned().ok_or_else(|| ApiError::not_found("no such mail"))
    }

    /// Nobody listens there.
    pub fn unplug(&self) -> u16 {
        std::mem::replace(&mut self.port.lock().unwrap(), 1)
    }
}

/// A server that understands just enough.
async fn serve(listener: TcpListener, desk: Arc<FakeDesk>) {
    while let Ok((stream, _)) = listener.accept().await {
        let desk = desk.clone();
        tokio::spawn(async move {
            let (read, mut write) = stream.into_split();
            let mut lines = BufReader::new(read).lines();
            let mut to = vec![];
            write.write_all(b"220 hello\r\n").await.unwrap();
            while let Ok(Some(line)) = lines.next_line().await {
                let mood = *desk.mood.lock().unwrap();
                let word = line.split([' ', ':']).next().unwrap_or_default().to_uppercase();
                let answer = match word.as_str() {
                    "EHLO" => "250-hello\r\n250 AUTH PLAIN\r\n",
                    // The sign-in with the token "stale".
                    "AUTH" if line.contains("IHN0YWxl") => "535 5.7.3 no\r\n",
                    "AUTH" => "235 welcome\r\n",
                    "RCPT" => {
                        let address = line.split(['<', '>']).nth(1).unwrap_or_default().to_owned();
                        if mood == Mood::Picky && address.starts_with("no") {
                            "550 5.1.1 unknown\r\n"
                        } else {
                            to.push(address);
                            "250 ok\r\n"
                        }
                    }
                    "DATA" => {
                        write.write_all(b"354 go on\r\n").await.unwrap();
                        let mut raw = String::new();
                        loop {
                            let Ok(Some(line)) = lines.next_line().await else { return };
                            if line == "." {
                                break;
                            }
                            raw.push_str(line.strip_prefix('.').unwrap_or(&line));
                            raw.push('\n');
                        }
                        desk.arrived.lock().unwrap().push((std::mem::take(&mut to), raw));
                        if mood == Mood::Rude {
                            return;
                        }
                        match mood {
                            Mood::Renaming => "250 2.0.0 OK <new@prod.outlook.example> [Hostname=prod.outlook.example]\r\n",
                            _ => "250 ok\r\n",
                        }
                    }
                    "QUIT" => "221 bye\r\n",
                    _ => "250 ok\r\n",
                };
                if write.write_all(answer.as_bytes()).await.is_err() {
                    return;
                }
            }
        });
    }
}

#[async_trait]
impl Desk for FakeDesk {
    async fn accounts(&self) -> ApiResult<Vec<Account>> {
        Ok(self.accounts.lock().unwrap().clone())
    }

    async fn access(&self, id: &AccountId) -> ApiResult<Access> {
        let account =
            self.accounts().await?.into_iter().find(|account| account.id == *id).ok_or_else(|| ApiError::not_found("no"))?;
        let port = *self.port.lock().unwrap();
        let smtp = Endpoint { host: "127.0.0.1".into(), port, security: Security::None };
        let servers = ServerSettings { imap: smtp.clone(), smtp, user_name: account.address.clone(), smtp_user_name: None };
        Ok(Access { account, servers, proof: self.proof.lock().unwrap().clone(), trusted_certificate: None, needs_id: false })
    }

    async fn forget_token(&self, _id: &AccountId) {
        *self.proof.lock().unwrap() = Proof::Token("fresh".into());
    }

    async fn graph_token(&self, _id: &AccountId) -> ApiResult<Option<String>> {
        Ok(None)
    }

    async fn mail(&self, id: MailId) -> ApiResult<Mail> {
        let stored = self.raw(id)?;
        let mail = MessageParser::default().parse(&stored.raw).unwrap();
        let people = |list: Option<mail_parser::AddressList<'_>>| -> Vec<Person> {
            let mailboxes = list.iter().flat_map(|list| list.mailboxes());
            mailboxes
                .map(|one| Person {
                    name: one.name().unwrap_or_default().into(),
                    address: one.address().unwrap_or_default().into(),
                })
                .collect()
        };
        let files = mail.attachments().enumerate().map(|(part, file)| MailFile {
            part: part as u32,
            name: file.attachment_name().unwrap_or_default().into(),
            mime: "application/pdf".into(),
            size: file.decoded().len() as u64,
            kind: FileKind::Document,
        });
        Ok(Mail {
            row: MailRow {
                id,
                account: stored.account,
                folder: stored.folder,
                from: people(mail.from()).pop().unwrap_or_default(),
                to: people(mail.to()),
                outgoing: false,
                subject: mail.subject().unwrap_or_default().into(),
                snippet: String::new(),
                date: 1_798_662_437_000,
                unread: false,
                starred: false,
                answered: false,
                has_files: mail.has_attachments(),
                code: None,
                snoozed: None,
                back: None,
            },
            cc: people(mail.cc()),
            bcc: people(mail.bcc()),
            reply_to: vec![],
            body: MailBody {
                html: None,
                text: mail.body_text(0).unwrap_or_default().replace("\r\n", "\n"),
                remote_images: false,
            },
            files: files.collect(),
        })
    }

    async fn file(&self, id: MailId, part: u32) -> ApiResult<FileContent> {
        let stored = self.raw(id)?;
        let mail = MessageParser::default().parse(&stored.raw).unwrap();
        let file = mail.attachments().nth(part as usize).unwrap();
        Ok(FileContent {
            name: file.attachment_name().unwrap_or_default().into(),
            mime: "application/pdf".into(),
            bytes: file.decoded().to_vec(),
        })
    }

    async fn message_ids(&self, id: MailId) -> ApiResult<(Option<String>, Vec<String>)> {
        let stored = self.raw(id)?;
        let mail = MessageParser::default().parse(&stored.raw).unwrap();
        let references = mail.references().iter().flat_map(|list| list.iter()).map(str::to_owned).collect();
        Ok((mail.message_id().map(str::to_owned), references))
    }

    async fn store(&self, account: &AccountId, folder: FolderRole, raw: Vec<u8>, replaces: Option<MailId>) -> ApiResult<MailId> {
        if let Some(old) = replaces {
            self.erase(old).await?;
        }
        Ok(self.add(account, folder, raw))
    }

    async fn erase(&self, id: MailId) -> ApiResult<()> {
        self.mails.lock().unwrap().retain(|mail| mail.id != id);
        Ok(())
    }

    async fn mark_answered(&self, id: MailId) -> ApiResult<()> {
        self.answered.lock().unwrap().push(id);
        Ok(())
    }

    async fn people(&self, words: &str, _limit: u32) -> ApiResult<Vec<Person>> {
        Ok(vec![person(&format!("{words}@found.example"))])
    }

    async fn has_reply(&self, message_id: &str) -> ApiResult<bool> {
        Ok(self.replies.lock().unwrap().iter().any(|known| known == message_id))
    }
}

pub async fn compose() -> (Context, Arc<FakeDesk>, Arc<Compose>) {
    let context = Context::for_tests(Platform::Desktop, OauthClients::default());
    let desk = FakeDesk::new().await;
    let compose = Compose::new(context.clone(), desk.clone());
    context.db.migrate("compose", compose.migrations()).unwrap();
    (context, desk, compose)
}

pub async fn ask<T: serde::de::DeserializeOwned>(feature: &dyn Feature, method: &str, params: Value) -> ApiResult<T> {
    feature.call(method, params).await.map(|answer| serde_json::from_value(answer).unwrap())
}
