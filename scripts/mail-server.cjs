// A real mail server (Dovecot 2.3) for the tests that use Parcel as a person does. Needs Linux with dovecot-imapd.
const { execFileSync } = require("node:child_process");
const crypto = require("node:crypto");
const fs = require("node:fs");
const net = require("node:net");
const path = require("node:path");

const PASSWORD = "s3cret";

const freePort = () =>
  new Promise((resolve) => {
    const server = net.createServer().listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });

/**
 * A mail server with a certificate that nobody vouches for, like the one at home of many people. Every address with
 * PASSWORD has a mailbox. `work` is an empty folder. The caller ends the server with `stop`.
 */
async function mailServer(work) {
  const port = await freePort();
  const id = (...args) => execFileSync("id", args).toString().trim();
  const [user, group] = [id("-un"), id("-gn")];
  // Dovecot does not sign in root and does not keep mail for it.
  const somebody = user === "root" ? "nobody" : user;
  fs.chmodSync(work, 0o755);
  for (const name of ["mail", "home"]) {
    fs.mkdirSync(path.join(work, name));
    fs.chmodSync(path.join(work, name), 0o777);
  }
  const quiet = { stdio: "ignore" };
  const certificate = ["-subj", "/CN=mail.x.example", "-days", "2", "-keyout", `${work}/key.pem`, "-out", `${work}/cert.pem`];
  execFileSync("openssl", ["req", "-x509", "-newkey", "rsa:2048", "-nodes", ...certificate], quiet);
  const config = path.join(work, "dovecot.conf");
  fs.writeFileSync(
    config,
    `base_dir = ${work}/run
state_dir = ${work}/state
log_path = ${work}/dovecot.log
protocols = imap
listen = 127.0.0.1
ssl = required
ssl_cert = <${work}/cert.pem
ssl_key = <${work}/key.pem
default_internal_user = ${user}
default_internal_group = ${group}
default_login_user = ${somebody}
first_valid_uid = 1
first_valid_gid = 1
mail_location = maildir:${work}/mail/%u
mail_max_userip_connections = 100
mailbox_idle_check_interval = 1 s
passdb {
  driver = static
  args = password=${PASSWORD}
}
userdb {
  driver = static
  args = uid=${id("-u", somebody)} gid=${id("-g", somebody)} home=${work}/home/%u
}
namespace inbox {
  inbox = yes
  separator = /
  mailbox Drafts {
    auto = subscribe
    special_use = \\Drafts
  }
  mailbox Sent {
    auto = subscribe
    special_use = \\Sent
  }
  mailbox Archive {
    auto = subscribe
    special_use = \\Archive
  }
  mailbox Trash {
    auto = subscribe
    special_use = \\Trash
  }
  mailbox Junk {
    auto = subscribe
    special_use = \\Junk
  }
}
service imap-login {
  chroot =
  inet_listener imap {
    port = 0
  }
  inet_listener imaps {
    port = ${port}
    ssl = yes
  }
}
service anvil {
  chroot =
}
service stats {
  chroot =
  unix_listener stats-writer {
    mode = 0666
  }
}
`,
  );
  execFileSync("/usr/sbin/dovecot", ["-c", config], { stdio: ["ignore", "ignore", "inherit"] });
  const stop = () => execFileSync("/usr/sbin/dovecot", ["-c", config, "stop"], quiet);

  let number = 0;
  /** Puts a mail into a mailbox, as another mail server would. */
  const deliver = (address, raw, seen = false) => {
    const box = path.join(work, "mail", address);
    for (const name of ["", "cur", "new", "tmp"]) {
      const folder = path.join(box, name);
      if (fs.existsSync(folder)) continue;
      fs.mkdirSync(folder, { recursive: true });
      fs.chmodSync(folder, 0o777);
    }
    const name = `${Math.floor(Date.now() / 1000)}.${++number}.parcel`;
    const file = path.join(box, seen ? "cur" : "new", seen ? `${name}:2,S` : name);
    fs.writeFileSync(path.join(box, "tmp", name), raw);
    fs.chmodSync(path.join(box, "tmp", name), 0o666);
    fs.renameSync(path.join(box, "tmp", name), file);
  };
  /** The flags of the mails in a folder as the server knows them. The inbox is "". */
  const files = (address, folder = "") => {
    const place = path.join(work, "mail", address, folder && `.${folder}`);
    return ["cur", "new"].flatMap((name) => {
      const list = path.join(place, name);
      return fs.existsSync(list) ? fs.readdirSync(list).map((file) => file.split(":2,")[1] ?? "") : [];
    });
  };
  return { port, deliver, files, stop };
}

/** The source of a mail without anything special. */
const plain = (from, subject, text, minutesAgo) =>
  [
    `From: ${from}`,
    "To: ana@x.example",
    `Subject: ${subject}`,
    `Date: ${new Date(Date.now() - minutesAgo * 60_000).toUTCString()}`,
    `Message-ID: <${crypto.randomUUID()}@x.example>`,
    "Content-Type: text/plain; charset=utf-8",
    "",
    text,
    "",
  ].join("\r\n");

module.exports = { PASSWORD, freePort, mailServer, plain };
