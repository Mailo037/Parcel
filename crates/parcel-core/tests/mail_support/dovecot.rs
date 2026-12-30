//! A private Dovecot, a door that can be closed in front of it, and another mail program that uses it.

use std::collections::BTreeMap;
use std::net::TcpListener as StdListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, copy_bidirectional};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::time::sleep;

use super::mail_support::{PASSWORD, date, letter};

const DOVECOT: &str = "/usr/sbin/dovecot";

/// Lives in a folder of its own, belongs to whoever runs the test and ends with it.
pub struct Dovecot {
    folder: tempfile::TempDir,
    pub port: u16,
}

impl Dovecot {
    /// None when Dovecot is not installed.
    pub async fn start() -> Option<Self> {
        if !Path::new(DOVECOT).exists() {
            eprintln!("SKIPPED: this test needs {DOVECOT}");
            return None;
        }
        let folder = tempfile::tempdir().unwrap();
        let port = StdListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let who = |arguments: &[&str]| {
            let output = Command::new("id").args(arguments).output().unwrap();
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        };
        let (user, group) = (who(&["-un"]), who(&["-gn"]));
        // Dovecot does not sign in root and does not keep mail for it.
        let somebody = if user == "root" { "nobody".to_owned() } else { user.clone() };
        let (uid, gid) = (who(&["-u", &somebody]), who(&["-g", &somebody]));
        for (name, mode) in [("", 0o755), ("mail", 0o777), ("home", 0o777)] {
            let path = folder.path().join(name);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        }
        let path = folder.path().display();
        let config = format!(
            "base_dir = {path}/run
             state_dir = {path}/state
             log_path = {path}/log
             protocols = imap
             listen = 127.0.0.1
             ssl = no
             disable_plaintext_auth = no
             default_internal_user = {user}
             default_internal_group = {group}
             default_login_user = {somebody}
             first_valid_uid = 1
             first_valid_gid = 1
             mail_location = maildir:{path}/mail/%u
             mail_fsync = never
             mail_max_userip_connections = 100
             mailbox_idle_check_interval = 1 s
             passdb {{
               driver = static
               args = password={PASSWORD}
             }}
             userdb {{
               driver = static
               args = uid={uid} gid={gid} home={path}/home/%u
             }}
             namespace inbox {{
               inbox = yes
               separator = /
               mailbox Drafts {{
                 auto = subscribe
                 special_use = \\Drafts
               }}
               mailbox Outbox {{
                 auto = subscribe
                 special_use = \\Sent
               }}
               mailbox Trash {{
                 auto = subscribe
                 special_use = \\Trash
               }}
               mailbox Spam {{
                 auto = subscribe
               }}
             }}
             service imap-login {{
               chroot =
               inet_listener imap {{
                 port = {port}
               }}
               inet_listener imaps {{
                 port = 0
               }}
             }}
             service anvil {{
               chroot =
             }}
             service stats {{
               chroot =
               unix_listener stats-writer {{
                 mode = 0666
               }}
             }}
             "
        );
        std::fs::write(folder.path().join("dovecot.conf"), config).unwrap();
        let dovecot = Self { folder, port };
        // It goes into the background as soon as it is ready, or tells what it does not like.
        let complaints = dovecot.folder.path().join("complaints");
        let output = std::fs::File::create(&complaints).unwrap();
        let started = dovecot.command(&[]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(output).status().unwrap();
        assert!(started.success(), "{}", std::fs::read_to_string(complaints).unwrap());
        for _ in 0..200 {
            if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
                return Some(dovecot);
            }
            sleep(Duration::from_millis(20)).await;
        }
        panic!("dovecot does not answer: {}", std::fs::read_to_string(dovecot.folder.path().join("log")).unwrap_or_default());
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(DOVECOT);
        command.arg("-c").arg(self.folder.path().join("dovecot.conf")).args(arguments);
        command
    }

    /// The files of a mailbox.
    pub fn files(&self, user: &str) -> PathBuf {
        self.folder.path().join("mail").join(user)
    }
}

impl Drop for Dovecot {
    fn drop(&mut self) {
        let _ = self.command(&["stop"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

/// A way to the server that can be interrupted, like a network.
pub struct Door {
    pub port: u16,
    open: watch::Sender<bool>,
}

impl Door {
    pub async fn to(server: u16) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let open = watch::Sender::new(true);
        let watcher = open.subscribe();
        tokio::spawn(async move {
            while let Ok((mut inside, _)) = listener.accept().await {
                let mut open = watcher.clone();
                if !*open.borrow_and_update() {
                    continue;
                }
                tokio::spawn(async move {
                    let Ok(mut outside) = TcpStream::connect(("127.0.0.1", server)).await else { return };
                    tokio::select! {
                        _ = copy_bidirectional(&mut inside, &mut outside) => {}
                        _ = open.wait_for(|open| !open) => {}
                    }
                });
            }
        });
        Self { port, open }
    }

    /// Everybody is thrown out and nobody comes in.
    pub fn close(&self) {
        self.open.send_replace(false);
    }

    pub fn open(&self) {
        self.open.send_replace(true);
    }
}

/// Another mail program of the same person.
pub struct Client {
    stream: BufReader<TcpStream>,
    tag: u32,
}

impl Client {
    pub async fn open(dovecot: &Dovecot, user: &str) -> Self {
        let mut stream = BufReader::new(TcpStream::connect(("127.0.0.1", dovecot.port)).await.unwrap());
        stream.read_line(&mut String::new()).await.unwrap();
        let mut client = Self { stream, tag: 0 };
        client.ask(&format!("LOGIN {user} {PASSWORD}")).await;
        client
    }

    /// Sends a command that has to work, and answers with what the server told.
    pub async fn ask(&mut self, command: &str) -> Vec<String> {
        self.send(command.as_bytes()).await;
        self.answer().await
    }

    async fn send(&mut self, command: &[u8]) {
        self.tag += 1;
        let mut line = format!("t{} ", self.tag).into_bytes();
        line.extend(command);
        line.extend(b"\r\n");
        self.stream.get_mut().write_all(&line).await.unwrap();
    }

    async fn answer(&mut self) -> Vec<String> {
        let end = format!("t{} ", self.tag);
        let mut lines = vec![];
        loop {
            let mut line = String::new();
            assert!(self.stream.read_line(&mut line).await.unwrap() > 0, "the server hung up");
            // The bytes of a literal follow after its size.
            if let Some(size) = line.trim_end().strip_suffix('}').and_then(|line| line.rsplit_once('{')) {
                let mut literal = vec![0; size.1.parse().unwrap()];
                self.stream.read_exact(&mut literal).await.unwrap();
                line.push_str(&String::from_utf8_lossy(&literal));
            }
            if let Some(result) = line.strip_prefix(&end) {
                assert!(result.starts_with("OK"), "{result}");
                return lines;
            }
            lines.push(line);
        }
    }

    /// Puts letters into a folder, all with these flags.
    pub async fn put(&mut self, folder: &str, flags: &str, letters: impl IntoIterator<Item = i64>) {
        for number in letters {
            self.put_mail(folder, flags, number, &letter(number)).await;
        }
    }

    pub async fn put_mail(&mut self, folder: &str, flags: &str, number: i64, mail: &[u8]) {
        let mut command = format!("APPEND {folder} ({flags}) \"{}\" {{{}+}}\r\n", date(number), mail.len()).into_bytes();
        command.extend(mail);
        self.send(&command).await;
        self.answer().await;
    }

    /// The letters in a folder with their numbers at the server and their flags.
    pub async fn look(&mut self, folder: &str) -> BTreeMap<i64, (u32, String)> {
        self.ask(&format!("SELECT {folder}")).await;
        let mut found = BTreeMap::new();
        for line in self.ask("UID FETCH 1:* (UID FLAGS INTERNALDATE)").await {
            let Some((_, line)) = line.split_once(" FETCH (") else { continue };
            let after = |name: &str| line.split_once(name).unwrap().1;
            let uid = after("UID ").split([' ', ')']).next().unwrap().parse().unwrap();
            let flags = after("FLAGS (").split(')').next().unwrap().replace("\\Recent", "").trim().to_owned();
            let day = after("INTERNALDATE \"").split('"').next().unwrap();
            let letter = (0..20_000).find(|letter| date(*letter) == day).unwrap_or(-1);
            found.insert(letter, (uid, flags));
        }
        found
    }

    pub async fn letters(&mut self, folder: &str) -> Vec<i64> {
        self.look(folder).await.into_keys().collect()
    }

    pub async fn flags(&mut self, folder: &str, letter: i64) -> String {
        self.look(folder).await.get(&letter).unwrap_or_else(|| panic!("letter {letter} is not in {folder}")).1.clone()
    }

    pub async fn uid(&mut self, folder: &str, letter: i64) -> u32 {
        self.look(folder).await.get(&letter).unwrap_or_else(|| panic!("letter {letter} is not in {folder}")).0
    }
}
