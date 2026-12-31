// Runs the real website against a real mail server (Dovecot) and uses it in a browser, from the first visit to reading,
// starring, archiving, new mail, writing and sending later. Usage: npm run e2e -- [folder for pictures]
// Needs Linux with dovecot-imapd, the built interface and server (npm run build, cargo build -p parcel-server), and
// Playwright: npm install --global playwright && npx playwright install chromium
const { execFileSync, execSync, spawn } = require("node:child_process");
const crypto = require("node:crypto");
const fs = require("node:fs");
const { createRequire } = require("node:module");
const net = require("node:net");
const os = require("node:os");
const path = require("node:path");
const tls = require("node:tls");

const global = createRequire(`${execSync("npm root --global").toString().trim()}/`);
const { chromium, devices } = global("playwright");

const root = path.join(__dirname, "..");
const samples = path.join(root, "crates/parcel-core/tests/mails");
const pictures = process.argv[2] ?? path.join(root, "shots", "e2e");
const work = fs.mkdtempSync(path.join(os.tmpdir(), "parcel-e2e-"));
const PASSWORD = "s3cret";
const end = [];

const freePort = () =>
  new Promise((resolve) => {
    const server = net.createServer().listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function until(what, test, seconds = 20) {
  for (const limit = Date.now() + seconds * 1000; Date.now() < limit; await pause(100)) if (await test()) return;
  throw new Error(`waited ${seconds} s for: ${what}`);
}
function equal(found, wanted, what) {
  if (JSON.stringify(found) !== JSON.stringify(wanted)) {
    throw new Error(`${what}: found ${JSON.stringify(found)}, wanted ${JSON.stringify(wanted)}`);
  }
  console.log(`ok  ${what}`);
}

/** A mail server with a certificate that nobody vouches for, like the one at home of many people. */
async function mailServer() {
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
  end.push(() => execFileSync("/usr/sbin/dovecot", ["-c", config, "stop"], quiet));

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
  return { port, deliver, files };
}

/** Takes mail as a provider does and hands it to whoever has a mailbox here. */
async function postOffice(mail) {
  const port = await freePort();
  const arrived = [];
  const secure = { key: fs.readFileSync(`${work}/key.pem`), cert: fs.readFileSync(`${work}/cert.pem`) };
  const server = tls.createServer(secure, (socket) => {
    const say = (line) => socket.write(`${line}\r\n`);
    let [rest, to, reading] = ["", [], false];
    const answer = (line) => {
      const verb = line.slice(0, 4).toUpperCase();
      if (verb === "EHLO") say("250-post.x.example\r\n250-8BITMIME\r\n250 AUTH PLAIN");
      else if (verb === "AUTH") {
        const [, password] = Buffer.from(line.split(" ")[2] ?? "", "base64")
          .toString()
          .split("\0")
          .slice(1);
        say(password === PASSWORD ? "235 Welcome" : "535 5.7.8 Wrong password");
      } else if (verb === "RCPT") {
        to.push(/<(.*?)>/.exec(line)[1]);
        say("250 OK");
      } else if (verb === "DATA") {
        reading = true;
        say("354 Go on");
      } else if (verb === "QUIT") socket.end("221 Bye\r\n");
      else say("250 OK");
    };
    socket.setEncoding("utf8");
    say("220 post.x.example");
    socket.on("error", () => {});
    socket.on("data", (data) => {
      rest += data;
      for (;;) {
        const end = rest.indexOf(reading ? "\r\n.\r\n" : "\r\n");
        if (end < 0) return;
        const piece = rest.slice(0, end);
        rest = rest.slice(end + (reading ? 5 : 2));
        if (!reading) {
          answer(piece);
          continue;
        }
        const raw = `${piece.replace(/^\.\./gm, ".")}\r\n`;
        arrived.push({ to, raw });
        for (const address of to) if (/@[xy]\.example$/.test(address)) mail.deliver(address, raw);
        [to, reading] = [[], false];
        say("250 2.0.0 Taken");
      }
    });
  });
  await new Promise((resolve) => server.listen(port, "127.0.0.1", resolve));
  end.push(() => server.close());
  return { port, arrived };
}

/** Writes, sends, answers and plans. Returns what has to be true after the next start of the server. */
async function writing(page, mail, post, picture) {
  const row = (words) => page.locator(".row").filter({ hasText: words });
  const letter = page.getByRole("dialog", { name: "Write a mail" });
  const folder = (name) =>
    page
      .locator(".side")
      .getByRole("button", { name: new RegExp(`^${name}`) })
      .click();
  const press = (name) => letter.getByRole("button", { name, exact: true }).click();
  const field = (name) => letter.getByLabel(name, { exact: true });
  const people = async (name, text) => {
    await field(name).fill(text);
    await field(name).press("Enter");
  };
  const start = async (to, subject) => {
    await page.locator(".side").getByRole("button", { name: "Write" }).click();
    await people("To", to);
    await field("Subject").fill(subject);
  };
  const [ana, ben] = ["ana@x.example", "ben@y.example"];

  // From the second mailbox, with somebody whom nobody else may see.
  await start(`Ana <${ana}>`, "Grüße 🚣 aus dem Bootshaus");
  await letter.getByRole("button", { name: "Change sender" }).click();
  await page.getByRole("menuitemradio", { name: ben }).click();
  await press("Cc, Bcc");
  await people("Bcc", "secret@z.example");
  await field("Message").fill("Hello Ana,\n\n.the key hangs at the door.\n\nBen");
  const drawing = crypto.randomBytes(2_000_000);
  await letter.locator('input[type="file"]').setInputFiles({ name: "Zeichnung.pdf", mimeType: "application/pdf", buffer: drawing });
  await press("Send");
  await page.getByText(/^Sent from/).waitFor();
  equal(post.arrived.length, 0, "a sent mail waits, so that it can be taken back");
  await until("the mail leaves", () => post.arrived.length === 1);
  const [first] = post.arrived;
  equal(first.to, [ana, "secret@z.example"], "it goes to everybody");
  equal([/secret/.test(first.raw), /^From:.*ben@y\.example/m.test(first.raw)], [false, true], "and shows nobody the hidden one");
  equal(first.raw.replace(/\r\n/g, "").includes(drawing.toString("base64")), true, "the file arrives as it was");
  await until("the own copy on the server", () => mail.files(ben, "Sent").length === 1);
  await row("Grüße 🚣").waitFor({ timeout: 15_000 });
  console.log("ok  the own copy lies on the server, and the mail in the other mailbox");

  // A draft keeps everything, also on the server, and there is only ever one of it.
  await start("jonas@z.example", "Half a thought");
  await press("Cc, Bcc");
  await people("Bcc", "secret@z.example");
  await page.keyboard.press("Escape");
  await until("the draft on the server", () => mail.files(ana, "Drafts").length + mail.files(ben, "Drafts").length === 1);
  await folder("Drafts");
  await row("Half a thought").click();
  await letter.getByRole("button", { name: "Change secret@z.example" }).waitFor();
  await field("Subject").fill("A whole thought");
  await pause(500);
  await picture("9-draft");
  await page.keyboard.press("Escape");
  await row("A whole thought").waitFor();
  const drafts = () => [ana, ben].map((address) => mail.files(address, "Drafts").length).reduce((a, b) => a + b);
  await until("one draft on the server", async () => (await pause(1500), drafts() === 1));
  console.log("ok  a changed draft replaces the old one on the server");
  await row("A whole thought").click();
  await field("Message").fill("Now it is.");
  await press("Send");
  await until("the draft leaves", () => post.arrived.length === 2);
  equal(/Subject: A whole thought/.test(post.arrived[1].raw), true, "a draft leaves with its last changes");
  await until("no draft on the server", () => drafts() === 0);
  console.log("ok  and takes its draft with it");

  // An answer belongs to the mail that it answers.
  await folder("Inbox");
  await row("The kiln is hot").click();
  await page.locator(".read").getByRole("button", { name: "Reply", exact: true }).click();
  await field("Message").fill("I am on my way.");
  await press("Send");
  await until("the answer leaves", () => post.arrived.length === 3);
  equal(
    [post.arrived[2].to, /^In-Reply-To: </m.test(post.arrived[2].raw), /Come and see/.test(post.arrived[2].raw)],
    [["hello@kiln.example"], true, true],
    "an answer goes back to the sender and names the mail",
  );
  await until("the mail is answered on the server", () => mail.files(ben).some((flags) => flags.includes("R")));
  console.log("ok  the answered mail says so on the server");

  // Planned for tomorrow. The rest comes after the next start.
  await start("jonas@z.example", "See you on Monday");
  await press("Send later");
  await page
    .getByRole("dialog", { name: "Send later" })
    .getByRole("button", { name: /^Tomorrow morning/ })
    .click();
  await press("Schedule");
  await page.getByText(/^Leaves tomorrow/).waitFor();
  await folder("Scheduled");
  await row("See you on Monday").waitFor();
  await picture("10-scheduled");
  await folder("Inbox");
  return async () => {
    await folder("Scheduled");
    await row("See you on Monday").click();
    await page.locator(".read").getByRole("button", { name: "Send now" }).click();
    await until("the planned mail leaves", () => post.arrived.length === 4);
    equal(post.arrived[3].to, ["jonas@z.example"], "a planned mail is still there after a restart and leaves when asked to");
    await folder("Inbox");
  };
}

async function website() {
  const port = await freePort();
  const program = ["release", "debug"].map((kind) => path.join(root, "target", kind, "parcel-server")).filter(fs.existsSync);
  program.sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs);
  if (program.length === 0) throw new Error("build the server first: cargo build -p parcel-server");
  const env = {
    ...process.env,
    PARCEL_DATA: `${work}/data`,
    PARCEL_UI: `${root}/ui/dist`,
    PARCEL_LISTEN: `127.0.0.1:${port}`,
    RUST_LOG: "debug",
  };
  let running;
  const start = async () => {
    const child = spawn(program[0], { env, stdio: ["ignore", "pipe", "pipe"] });
    running = child;
    let said = "";
    child.stdout.on("data", (data) => (said += data));
    child.stderr.pipe(fs.createWriteStream(`${work}/server.log`, { flags: "a" }));
    child.stdout.on("data", (data) => fs.appendFileSync(`${work}/server.log`, data));
    const url = `http://localhost:${port}/`;
    await until("the website", () =>
      fetch(`${url}health`).then(
        (answer) => answer.ok,
        () => false,
      ),
    );
    // Printed right after the start, but the answer to the question above can be faster.
    await pause(200);
    return { url, code: /Code: (\S+)/.exec(said)?.[1] };
  };
  const stop = () =>
    new Promise((resolve) => {
      if (!running || running.exitCode !== null) return resolve();
      running.once("exit", resolve);
      running.kill("SIGTERM");
    });
  end.push(stop);
  return { start, stop };
}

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

async function run() {
  fs.mkdirSync(pictures, { recursive: true });
  const mail = await mailServer();
  for (const file of fs.readdirSync(samples).filter((name) => name.endsWith(".eml"))) {
    mail.deliver("ana@x.example", fs.readFileSync(path.join(samples, file)), true);
  }
  mail.deliver(
    "ana@x.example",
    plain("Priya Raman <priya@rowing.example>", "Boathouse key on Saturday", "You have the second key, right?", 30),
  );
  mail.deliver("ben@y.example", plain("Kiln Works <hello@kiln.example>", "Your tiles are ready", "Pick them up any day until 17:00.", 10));

  const post = await postOffice(mail);
  const site = await website();
  let { url, code } = await site.start();
  const browser = await chromium.launch();
  end.push(() => browser.close());
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, locale: "en-US" });
  const problems = [];
  page.on("pageerror", (error) => problems.push(error.message));
  // The browser writes down every refused call, but not which one it was. Some are meant to be refused: the unknown
  // certificate of each mailbox, and the question about an open draft that was changed or sent and so has gone.
  const meant = ["422 accounts.add", "404 mail.get"];
  page.on("response", (response) => {
    if (![404, 422].includes(response.status())) return;
    const call = `${response.status()} ${response.request().postDataJSON()?.method ?? response.url()}`;
    if (!meant.includes(call)) problems.push(call);
  });
  page.on("console", (message) => {
    if (message.type() === "error" && !/status of (404|422)/.test(message.text())) problems.push(message.text());
  });
  const outside = [];
  page.on("request", (request) => /^(https?|wss?):/.test(request.url()) && !request.url().startsWith(url) && outside.push(request.url()));
  const picture = (name, target = page) => target.screenshot({ path: path.join(pictures, `${name}.png`) });
  const row = (words) => page.locator(".row").filter({ hasText: words });

  // The first visit.
  await page.goto(url);
  await page.getByLabel("Code").fill(code);
  await page.getByLabel("New password").fill("correct horse battery");
  await page.getByRole("button", { name: "Open Parcel" }).click();
  await page.getByText("Welcome to Parcel").waitFor();
  await picture("1-welcome");

  // Letter by letter, as a person does it. That shows whether the keyboard stays in the field.
  const write = async (field, text) => {
    await field.click();
    await page.keyboard.press("ControlOrMeta+a");
    await page.keyboard.type(text);
    if ((await field.inputValue()) !== text) throw new Error(`typed ${text}, but the field has ${await field.inputValue()}`);
  };
  // Two mailboxes on a server that Parcel cannot find by itself.
  const connect = async (address, first) => {
    if (first) await page.locator(".stage, main").getByRole("button", { name: "Add mailbox" }).first().click();
    else await page.locator(".navs").getByRole("button", { name: "Add mailbox" }).click();
    const sheet = page.locator(".conn[data-open=true]");
    await sheet.getByRole("button", { name: "Other mailbox" }).click();
    await write(sheet.getByLabel("Address", { exact: true }), address);
    await write(sheet.getByLabel("Password", { exact: true }), PASSWORD);
    await sheet.getByRole("button", { name: "Server settings" }).click();
    for (const [index, port] of [mail.port, post.port].entries()) {
      await write(sheet.getByLabel("Server", { exact: true }).nth(index), "127.0.0.1");
      await write(sheet.getByLabel("Port", { exact: true }).nth(index), String(port));
      await sheet
        .getByRole("group", { name: "Encryption" })
        .or(sheet.getByRole("radiogroup", { name: "Encryption" }))
        .nth(index)
        .getByText("TLS", { exact: true })
        .click();
    }
    await sheet.getByRole("button", { name: "Connect", exact: true }).click();
    await sheet.getByText("Do you know this server?").waitFor();
    if (first) await picture("2-certificate");
    await sheet.getByRole("button", { name: "Trust and connect" }).click();
    await sheet.getByText("is connected").waitFor();
    if (first) await picture("3-connected");
    await sheet.getByRole("button", { name: "Done" }).click();
  };
  await connect("ana@x.example", true);
  await row("Boathouse key").waitFor();
  await connect("ben@y.example", false);
  await row("Your tiles are ready").waitFor();
  await pause(400); // The sheet fades away.
  await picture("4-inbox");
  equal((await row("").count()) > 10, true, "both mailboxes in one inbox");
  const order = await row("").allInnerTexts();
  equal(
    order.findIndex((text) => text.includes("tiles")) < order.findIndex((text) => text.includes("Boathouse")),
    true,
    "the newest mail stands first",
  );

  // Reading and the changes on the server.
  await row("Boathouse key").click();
  await page.getByRole("region", { name: "Content of the mail" }).getByText("You have the second key, right?").waitFor();
  await until("read on the server", () => mail.files("ana@x.example").every((flags) => flags.includes("S")));
  console.log("ok  an opened mail is read on the server too");
  await page.keyboard.press("s");
  await until("the star on the server", () => mail.files("ana@x.example").some((flags) => flags.includes("F")));
  console.log("ok  a star reaches the server");
  const before = mail.files("ana@x.example").length;
  await page.keyboard.press("e");
  // For a moment the server has a moved mail in both folders: it copies first and then takes it out of the old one.
  const moved = () => mail.files("ana@x.example", "Archive").length === 1 && mail.files("ana@x.example").length === before - 1;
  await until("the archived mail to move on the server", moved);
  console.log("ok  an archived mail moved on the server");

  // HTML mail stays in its box and asks nobody.
  await row("Neue Bücher").click();
  await page.frameLocator(".mailframe").locator("h1, h2").first().waitFor();
  await page.getByText("Pictures from the web are not loaded").waitFor();
  await picture("5-newsletter");
  equal(outside, [], "nothing was loaded from other servers");

  // New mail comes by itself.
  mail.deliver("ben@y.example", plain("Kiln Works <hello@kiln.example>", "The kiln is hot", "Come and see.", 0));
  await row("The kiln is hot").waitFor({ timeout: 15_000 });
  console.log("ok  new mail shows up by itself");
  await picture("6-new-mail");

  const after = await writing(page, mail, post, picture);

  // Another start of the server keeps the login, the mailboxes and the mail.
  const open = fs.statSync(`${work}/data/parcel.db`).size;
  await site.stop();
  ({ url, code } = await site.start());
  equal(code, undefined, "no code for a second visit");
  mail.deliver("ana@x.example", plain("Tomás Oliveira <tomas@lake.example>", "Photos from the lake", "Here they are.", 0));
  await row("Photos from the lake").waitFor({ timeout: 40_000 });
  console.log("ok  an open page finds its way back after a restart");
  await after();
  equal(open > 0, true, "there is a database");
  for (const file of fs.readdirSync(`${work}/data`)) {
    const bytes = fs.readFileSync(`${work}/data/${file}`);
    if (bytes.includes(PASSWORD) || bytes.includes("correct horse battery")) throw new Error(`${file} holds a password`);
  }
  console.log("ok  no password lies in the data folder");
  const log = fs.readFileSync(`${work}/server.log`, "utf8");
  for (const secret of [PASSWORD, "correct horse battery", "Liebe Leserin", "second key", "Boathouse"]) {
    if (log.includes(secret)) throw new Error(`the log holds "${secret}"`);
  }
  console.log("ok  no password and no mail lies in the log, not even with every detail");

  // Folding the sidebar and switching the view: icons and mails stay visible in every single picture on the way.
  for (const name of ["Hide sidebar", "Show sidebar", "Compact view", "Spacious view"]) {
    const seen = await page.getByRole("button", { name, exact: true }).evaluate(async (button) => {
      const strength = (el) => (el ? getComputedStyle(el).opacity * strength(el.parentElement) : 1);
      const parts = [...document.querySelectorAll(".side .nic, .row .st, .row .l1, .read .tools, .read .text")];
      const seen = { least: 1, moved: 0, parts: parts.length };
      const end = performance.now() + 400;
      button.click();
      while (performance.now() < end) {
        seen.least = Math.min(seen.least, ...parts.map(strength));
        seen.moved = Math.max(seen.moved, document.getAnimations().length);
        await new Promise(requestAnimationFrame);
      }
      return seen;
    });
    equal(seen.least === 1 && seen.moved > 0 && seen.parts > 10, true, `nothing flickers: ${name}`);
    const hidden = await page.locator(".navs").evaluate((list) => list.scrollWidth - list.clientWidth);
    equal(hidden, 0, `the sidebar has nothing beside itself: ${name}`);
  }

  // The settings: one size for all pages, and a new name for a mailbox is still there after a reload.
  await page.locator(".side").getByRole("button", { name: "Settings" }).click();
  const settings = page.getByRole("dialog", { name: "Settings" });
  const sizes = new Set();
  const measure = async () => {
    await pause(300);
    const { width, height } = await settings.boundingBox();
    sizes.add(`${width} x ${height}`);
  };
  for (const name of ["Appearance", "Language", "Security", "Mailboxes"]) {
    await settings.getByRole("navigation").getByRole("button", { name }).click();
    await settings.getByRole("heading", { name }).waitFor();
    await measure();
  }
  await picture("9-settings");
  await settings.getByRole("button", { name: /ben@y\.example/ }).click();
  await measure();
  equal(sizes.size, 1, "the window of the settings has one size");
  await write(settings.getByLabel("Name", { exact: true }), "Ben's desk");
  await settings.getByRole("button", { name: "Save", exact: true }).click();
  await settings.getByRole("button", { name: /Ben's desk/ }).waitFor();
  await page.keyboard.press("Escape");
  await page.reload();
  await page
    .locator(".navs")
    .getByRole("button", { name: /Ben's desk/ })
    .waitFor();
  console.log("ok  a mailbox keeps its new name");

  // The same on a phone, after logging in.
  const phone = await browser.newContext({ ...devices["Pixel 7"], locale: "en-US" });
  const small = await phone.newPage();
  small.on("pageerror", (error) => problems.push(error.message));
  await small.goto(url);
  await small.getByLabel("Password", { exact: true }).fill("wrong wrong wrong");
  await small.getByRole("button", { name: "Log in" }).click();
  await small.getByText("This password is wrong").waitFor();
  await small.getByLabel("Password", { exact: true }).fill("correct horse battery");
  await small.getByRole("button", { name: "Log in" }).click();
  await small.locator(".prow").first().waitFor();
  equal(await small.locator(".app").evaluate((app) => ((app.scrollTop = 99), app.scrollTop)), 0, "nothing moves the whole screen away");
  await picture("7-phone", small);

  // Swiping up puts away what stands above the sheet, one step after the other.
  const touch = await phone.newCDPSession(small);
  const swipe = async (by) => {
    const send = (type, y) => touch.send("Input.dispatchTouchEvent", { type, touchPoints: y === undefined ? [] : [{ x: 200, y }] });
    await send("touchStart", 600);
    for (let step = 1; step <= 10; step += 1) await pause(16).then(() => send("touchMove", 600 - (by * step) / 10));
    await send("touchEnd");
  };
  /** How far the sheet of this page still is from the title. */
  const below = (page) => small.locator(`${page} .snaps`).evaluate((box) => box.querySelector(".sheetbox").offsetTop - box.scrollTop);
  await swipe(90);
  await until("the mailboxes to go away", async () => (await below(".plist")) === 0);
  mail.deliver("ana@x.example", plain("Ferry Line <info@ferry.example>", "The last boat", "It leaves at nine.", 0));
  await small.locator(".prow").filter({ hasText: "The last boat" }).waitFor({ timeout: 20_000 });
  await pause(300);
  equal(await below(".plist"), 0, "new mail comes into sight while the mailboxes are away");
  await small.locator(".dock button").first().click();
  await until("the mailboxes to come back", async () => (await below(".plist")) > 40);
  await small.getByRole("button", { name: "Write" }).click();
  await pause(500);
  const [all, fields] = [await below(".pcomp"), await small.locator(".pcomp .cflds").evaluate((el) => el.offsetHeight)];
  await swipe(70);
  await until("the senders to go away", async () => (await below(".pcomp")) === fields);
  await swipe(130);
  await until("the fields to go away", async () => (await below(".pcomp")) === 0);
  await small.locator('.ctitle[data-from="true"]').getByText("ana@x.example").waitFor();
  equal(all > fields, true, "swiping up leaves only the title and the sender above a new mail");
  await small.goBack();
  await pause(500);

  await small.locator(".prow").filter({ hasText: "Neue Bücher" }).click();
  await small.frameLocator(".mailframe").locator("h1, h2").first().waitFor();
  await pause(400);
  await picture("8-phone-mail", small);
  await small.goBack();
  await small.locator('.pread:not(.outbox)[data-open="false"]').waitFor({ state: "attached" });
  equal(await small.locator(".prow").first().isVisible(), true, "the back button of the phone leads from the mail to the list");

  // Removing a mailbox takes its mail out of Parcel and leaves it on the server.
  const left = mail.files("ben@y.example").length;
  await page
    .locator(".navs")
    .getByRole("button", { name: /Ben's desk/ })
    .click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove mailbox" }).click();
  await page.getByRole("button", { name: "Remove", exact: true }).click();
  await until("the mail of the removed mailbox is gone", async () => (await row("The kiln is hot").count()) === 0);
  equal(mail.files("ben@y.example").length, left, "a removed mailbox keeps its mail at the provider");

  equal(
    problems.filter((text) => !/ERR_CONNECTION_REFUSED|ERR_INCOMPLETE|Failed to fetch|401/.test(text)),
    [],
    "no errors in the console",
  );
}

run()
  .then(() => console.log(`\nEverything works. Pictures: ${pictures}`))
  .catch((error) => {
    console.error(`\n${error.stack}\n`);
    for (const log of ["server.log", "dovecot.log"]) {
      const file = path.join(work, log);
      if (fs.existsSync(file)) console.error(`--- ${log}\n${fs.readFileSync(file, "utf8").slice(-3000)}`);
    }
    process.exitCode = 1;
  })
  .finally(async () => {
    for (const act of end.reverse()) await Promise.resolve().then(act).catch(console.error);
    fs.rmSync(work, { recursive: true, force: true });
  });
