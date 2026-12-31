// Tries the debug app on the phone or emulator that is connected through adb, and takes pictures on the way.
// Usage: node scripts/phone.mjs <apk> [folder for pictures]
// It removes an installed Parcel with all its data first. With Dovecot on this computer it also tries real mail.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { setTimeout as sleep } from "node:timers/promises";
import { PASSWORD, mailServer, plain } from "./mail-server.cjs";

const APP = "app.parcel.mail";
const PORT = 9333;
const [apk, folder = "shots/phone"] = process.argv.slice(2);
if (!apk) throw new Error("which apk?");
mkdirSync(folder, { recursive: true });

const run = (args, options) => execFileSync("adb", args, { maxBuffer: 256e6, timeout: 60_000, ...options });
const adb = (...args) => run(args, { encoding: "utf8" }).trim();
const shell = (command) => adb("shell", command);
const quiet = (act) => {
  try {
    return act();
  } catch {
    return "";
  }
};
const problems = [];
function check(what, right, seen) {
  console.log(`${right ? "ok  " : "FAIL"} ${what}${seen === undefined ? "" : ` (${JSON.stringify(seen)})`}`);
  if (right) return;
  problems.push(what);
  console.log(quiet(() => shell("dumpsys window | grep -E 'mCurrentFocus|mFocusedApp'")));
  // What Android did with the window and the notifications of Parcel, and when.
  const events = quiet(() => adb("logcat", "-b", "events", "-d")).split("\n");
  console.log(
    events
      .filter((line) => /(wm_|notification_)\w+ *:.*app\.parcel/.test(line))
      .slice(-15)
      .join("\n"),
  );
}

/** Asks until the answer is good or the time is over. Returns the last answer. */
async function until(ask, seconds = 20) {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const answer = await Promise.resolve()
      .then(ask)
      .catch(() => undefined);
    if (answer || Date.now() > end) return answer;
    await sleep(250);
  }
}

const picture = (name) => writeFileSync(`${folder}/${name}.png`, run(["exec-out", "screencap", "-p"]));
const running = () => quiet(() => shell(`pidof ${APP}`));

/** The page inside the app, through the developer tools that every debug version has. */
let page;
async function attach() {
  const target = await until(async () => {
    adb("forward", `tcp:${PORT}`, `localabstract:webview_devtools_remote_${shell(`pidof ${APP}`)}`);
    const pages = await (await fetch(`http://127.0.0.1:${PORT}/json`, { signal: AbortSignal.timeout(5000) })).json();
    return pages.find((entry) => entry.type === "page");
  }, 60);
  if (!target) throw new Error("the app shows no page");
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done, fail) => ((socket.onopen = done), (socket.onerror = fail)));
  const waiting = new Map();
  let next = 0;
  socket.onmessage = ({ data }) => {
    const answer = JSON.parse(data);
    waiting.get(answer.id)?.(answer);
    waiting.delete(answer.id);
  };
  socket.onclose = () => {
    for (const answer of waiting.values()) answer({ error: "the page is gone" });
    waiting.clear();
  };
  page = (expression) =>
    new Promise((done, fail) => {
      const id = ++next;
      const timer = setTimeout(() => fail(new Error(`the page does not answer: ${expression}`)), 15_000);
      waiting.set(id, ({ result, error }) => {
        clearTimeout(timer);
        if (error || result.exceptionDetails) fail(new Error(JSON.stringify(error ?? result.exceptionDetails)));
        else done(result.result.value);
      });
      socket.send(JSON.stringify({ id, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } }));
    });
  if (!(await until(() => page("!!document.querySelector('.app .ph, .app .body')")))) throw new Error("the interface is empty");
}

/** The middle of something on the page and its width, in the pixels of the phone. With words, the first one that has them. */
async function spot(selector, words = "") {
  const found = await page(`(() => {
    const el = [...document.querySelectorAll(${JSON.stringify(selector)})].find(
      (el) => el.checkVisibility({ visibilityProperty: true }) && el.textContent.includes(${JSON.stringify(words)}),
    );
    el?.scrollIntoView({ block: "center" });
    const box = el?.getBoundingClientRect();
    return box && [box.x + box.width / 2, box.y + box.height / 2, box.width].map((value) => Math.round(value * devicePixelRatio));
  })()`);
  if (!found) throw new Error(`nothing to touch: ${selector} ${words}`);
  return found;
}

/** A real touch, so that the keyboard opens as it does for a person. */
async function tap(selector, words) {
  const [x, y] = await spot(selector, words);
  shell(`input tap ${x} ${y}`);
}
async function hold(selector, words) {
  const [x, y] = await spot(selector, words);
  shell(`input swipe ${x} ${y} ${x} ${y} 900`);
}
/** What the page got of the last finger. On a busy emulator the browser can take a finger away, and this shows it. */
const followFinger = () =>
  page(`(() => {
    for (const kind of ["pointerdown", "pointermove", "pointerup", "pointercancel"])
      addEventListener(kind, (event) => {
        if (kind === "pointerdown") window.trail = [];
        window.trail?.push([kind.slice(7), Math.round(event.timeStamp), Math.round(event.clientX), Math.round(event.clientY)].join(" "));
      }, true);
  })()`);
const trail = () => page("window.trail");

/** Pulls something aside by a part of its width. */
async function pull(selector, words, part) {
  const [x, y, width] = await spot(selector, words);
  const way = Math.round((width * part) / 2);
  shell(`input swipe ${x - way} ${y} ${x + way} ${y} 400`);
}

/** Drags something by this many pixels of the page. */
async function drag(selector, across, down, time = 400) {
  const [x, y] = await spot(selector);
  const ratio = await page("devicePixelRatio");
  shell(`input swipe ${x} ${y} ${Math.round(x + across * ratio)} ${Math.round(y + down * ratio)} ${time}`);
}

/** Where something with these words is, also outside of Parcel. */
function onScreen(words) {
  const seen = shell("uiautomator dump /sdcard/screen.xml > /dev/null; cat /sdcard/screen.xml; rm /sdcard/screen.xml");
  const node = seen.split("<node ").find((node) => node.includes(words));
  const [x1, y1, x2, y2] = /bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/.exec(node).slice(1).map(Number);
  return `${(x1 + x2) / 2} ${(y1 + y2) / 2}`;
}
async function press(words) {
  const place = await until(() => onScreen(words), 30);
  if (!place) throw new Error(`not on the screen: ${words}`);
  shell(`input tap ${place}`);
}

/** A fresh emulator is busy for a while, and "System UI isn't responding" would catch every touch. */
async function calm() {
  const load = () => parseFloat(shell("cat /proc/loadavg"));
  console.log(`load ${load()}`);
  await until(() => load() < 6, 90);
  const blocked = () => /mCurrentFocus=.*Not Responding/.test(shell("dumpsys window"));
  await until(() => {
    if (!blocked()) return true;
    shell(`input tap ${onScreen("aerr_wait")}`);
    return false;
  }, 60);
  shell("settings put global hide_error_dialogs 1");
  console.log(`load ${load()}, ${blocked() ? "a dialog is in the way" : "nothing is in the way"}`);
}

const back = () => shell("input keyevent KEYCODE_BACK");
const inFront = () => /ResumedActivity.*app\.parcel\.mail/.test(shell("dumpsys activity activities"));
const focused = () => /mCurrentFocus.*app\.parcel\.mail/.test(shell("dumpsys window"));
const start = (extra = "") => shell(`am start -W -n ${APP}/.MainActivity ${extra}`);
const state = () =>
  page(`(() => {
    const app = document.querySelector(".app");
    const css = (name) => getComputedStyle(document.documentElement).getPropertyValue(name);
    return { theme: app.dataset.theme, layout: app.dataset.layout,
      top: css("--safe-top"), bottom: css("--safe-bottom"), left: css("--safe-left"), right: css("--safe-right"),
      width: innerWidth, height: innerHeight, page: document.querySelector('.plist[data-shown="true"]')?.getAttribute("aria-label"),
      layers: document.querySelectorAll('.sheet[data-open="true"], .pfold[data-open="true"], .menu[data-open="true"]').length };
  })()`);

/** An emulator can be slow, so this waits for what should happen. Then the movement on the page gets time to end. */
async function expect(what, right) {
  let now;
  const good = await until(async () => right((now = await state())), 15);
  check(what, Boolean(good), now);
  await sleep(600);
  return now;
}

/** Buttons and fields that lie under a bar or outside of the window. What scrolls may do that. */
const covered = () =>
  page(`(() => {
    const safe = (side) => parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--safe-" + side)) || 0;
    return [...document.querySelectorAll("button, input, textarea")].filter((el) => {
      const box = el.getBoundingClientRect();
      if (!box.width || el.closest(".scroll, .snaps, [inert], [aria-hidden='true']") || !el.checkVisibility({ visibilityProperty: true, opacityProperty: true })) return false;
      return box.top < safe("top") - 1 || box.left < safe("left") - 1 || box.right > innerWidth - safe("right") + 1 ||
        box.bottom > innerHeight - safe("bottom") + 1;
    }).map((el) => (el.className + " " + (el.ariaLabel ?? el.textContent)).trim());
  })()`);
async function reachable(where) {
  const bad = await covered();
  check(`nothing lies under the bars: ${where}`, bad.length === 0, bad.length ? bad : undefined);
}

// Whatever happens, the phone gets its settings back, and the log tells what went wrong.
const settings = [
  "secure show_ime_with_hard_keyboard",
  "system accelerometer_rotation",
  "system user_rotation",
  "global hide_error_dialogs",
];
const before = settings.map((name) => shell(`settings get ${name}`));
const night = /: (\w+)/.exec(quiet(() => shell("cmd uimode night")))?.[1] ?? "auto";
const log = () => quiet(() => adb("logcat", "-d"));
process.on("exit", (code) => {
  const all = log();
  writeFileSync(`${folder}/log.txt`, all);
  // Whoever only sees the output of this script needs the lines that matter.
  if (process.exitCode !== 0)
    console.log(
      all
        .match(/^.*( Parcel +:|Tauri|chromium|ANR in|Input dispatching timed out).*$/gm)
        ?.slice(-60)
        .join("\n"),
    );
  quiet(() => shell(`cmd uimode night ${night}`));
  for (const [at, name] of settings.entries())
    quiet(() => shell(before[at] === "null" ? `settings delete ${name}` : `settings put ${name} ${before[at]}`));
});
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => process.exit(130));

// An emulator allows more than a phone that somebody uses.
const rights = await until(async () => {
  const answer = quiet(() => adb("root"));
  if (answer.includes("cannot")) return answer;
  await sleep(3000);
  adb("wait-for-device");
  return shell("id -u") === "0" && "root";
}, 60);
const root = rights === "root";
// On GitHub nothing may be left out without a word.
if (process.env.CI) check("the emulator gives root", root);
/** Runs a command in the folder of Parcel. Only a debug version lets others in without root. */
const inside = (command) => quiet(() => shell(root ? `cd /data/data/${APP} && ${command}` : `run-as ${APP} ${command}`));
quiet(() => adb("uninstall", APP));
run(["install", "-r", apk], { timeout: 180_000 });
quiet(() => adb("logcat", "-G", "16M"));
adb("logcat", "-c");
shell("settings put secure show_ime_with_hard_keyboard 1");
shell("settings put system accelerometer_rotation 0");
shell("settings put system user_rotation 0");
shell("cmd uimode night no");
await calm();
console.log(shell("dumpsys webviewupdate | grep 'Current WebView' || true"));
console.log(start());
await attach();
// The words that this script looks for are English.
if (!(await page("document.documentElement.lang")).startsWith("en")) {
  await page(`localStorage.setItem("parcel.language", "en"); location.reload()`);
  await sleep(3000);
  await attach();
}
const now = await expect("starts with the phone layout", (now) => now.layout === "phone" && now.page === "Inbox");
await expect("knows the bars", (now) => parseFloat(now.top) > 10 && parseFloat(now.bottom) > 5);
check("says when it is ready", Boolean(await until(() => log().includes("the interface is ready"))));
check("the start screen went away", Boolean(await until(() => !shell("dumpsys window").includes("Splash Screen app.parcel.mail"))));
picture("start");
await reachable("inbox");

// The passwords
const key = () => inside("od -An -tx1 no_backup/vault.key");
const first = await until(key);
check("the Keystore protects the key of the vault", Boolean(first?.startsWith("01")));

// Back
await tap(".dock button:nth-of-type(3)");
await expect("shows the mailboxes", (now) => now.page === "Mailboxes");
picture("mailboxes");
await reachable("mailboxes");
const { height } = now;
await tap('.plist[data-shown="true"] .pprovs button:last-child');
await expect("opens a sheet", (now) => now.layers === 1);
picture("sheet");
await reachable("sheet");
await tap(".sheet[data-open='true'] input");
await expect("the page ends above the keyboard", (now) => now.height < height - 100 && parseFloat(now.bottom) === 0);
picture("keyboard");
await reachable("keyboard");
back();
await expect("back closes the keyboard first", (now) => now.height === height && now.layers === 1);
back();
await expect("back closes the sheet", (now) => now.layers === 0 && now.page === "Mailboxes");
back();
await expect("back goes to the inbox", (now) => now.page === "Inbox");
check("still in front", inFront());

// Dragging
const apart = await page(`(() => {
  const [first, , last] = [...document.querySelectorAll(".dock button")].map((tab) => tab.offsetLeft + tab.offsetWidth / 2);
  return last - first;
})()`);
await drag(".dock button:nth-of-type(1)", apart, 0, 600);
await expect("the mark in the tab bar can be dragged to another tab", (now) => now.page === "Mailboxes");
await tap('.plist[data-shown="true"] .pprovs button:last-child');
await expect("the sheet opens again", (now) => now.layers === 1);
await sleep(600);
await drag(".sheet[data-open='true'] > .grip", 0, 40, 600);
await sleep(600);
check("a sheet that is pulled a little stays", (await state()).layers === 1);
await drag(".sheet[data-open='true'] > .grip", 0, 260);
await expect("a sheet can be pulled down", (now) => now.layers === 0 && now.page === "Mailboxes");
await drag(".dock button:nth-of-type(3)", -apart, 0, 600);
await expect("the mark goes back with the finger", (now) => now.page === "Inbox");

// The title is a wheel
await drag("button.ptitle", 0, -40, 500);
await expect("the title turns to the next folder", (now) => now.page === "Starred" && now.layers === 0);
await drag("button.ptitle", 0, 40, 500);
await expect("and back to the one before", (now) => now.page === "Inbox" && now.layers === 0);

// Looks
shell("cmd uimode night yes");
await expect("follows the dark theme", (now) => now.theme === "dark");
picture("dark");
shell("settings put system user_rotation 1");
const sides = (now) => parseFloat(now.left) + parseFloat(now.right);
await expect("turns without starting again", (now) => now.layout === "desktop" && now.width > now.height && sides(now) > 10);
picture("landscape");
await reachable("landscape");
shell("settings put system user_rotation 0");
shell("cmd uimode night no");
await expect("turns back", (now) => now.layout === "phone" && now.theme === "light" && sides(now) === 0);
back();
check("back leaves the app", Boolean(await until(() => !inFront())));

// A new process opens the same vault.
const again = async (extra) => {
  shell(`am force-stop ${APP}`);
  start(extra);
  await attach();
  await sleep(1000);
};
await again();
check("the key of the vault stays the same", key() === first && first !== "");

// A tapped notification starts the app with its mail. There is none with this number, so the interface says that.
const toast = () => page("document.querySelector('.toast span').textContent.trim()");
const stamp = />([^<]+)</.exec(inside("cat shared_prefs/phone.xml").split('name="stamp"')[1])?.[1];
const tapped = (stamp) => `-a android.intent.action.VIEW -d parcel:mail/987654321 --es stamp ${stamp}`;
await again(tapped(stamp));
check("a tapped notification reaches the interface", Boolean(await until(toast, 10)), await toast());
await again(tapped("made-up"));
await sleep(3000);
check("another app can not open a mail", (await toast()) === "", await toast());
start(tapped(stamp));
check("a tapped notification reaches an open Parcel", Boolean(await until(toast, 10)), await toast());

// Android would close a window that a notification has started, and the process with it.
await again(tapped(stamp));
const same = running();
back();
await until(() => !inFront());
start();
await sleep(3000);
check("back behaves like Home", running() === same && (await state()).page === "Inbox", [same, running()]);

/** Leaves Parcel, and then Android needs the memory. */
async function leaveAndEnd() {
  shell("input keyevent KEYCODE_HOME");
  await sleep(1000);
  await until(() => {
    shell(`am kill ${APP}`);
    return !running();
  }, 15);
  check("Android ended the process", !running());
  if (running()) console.log(quiet(() => shell(`dumpsys activity processes ${APP} | grep -iE 'adj|state|reason' | head -20`)));
}

// Without a window
if (root) {
  await leaveAndEnd();
  const results = () => log().match(/Worker result [A-Z]+ for Work.*app\.parcel\.mail\.CatchUp.*/g) ?? [];
  const old = results().length;
  shell(`am broadcast -n ${APP}/.Alarm`);
  await until(() => results().length > old, 40);
  const done = results().slice(old).at(-1);
  check("the background run works without a window", Boolean(done?.includes("SUCCESS")), done ?? "no result");
  check("the background run opened the engine", !log().includes("the engine did not start in the background"));
} else console.log("skip the background runs, this phone has no root");

// With a real mailbox
if (existsSync("/usr/sbin/dovecot")) await realMail();
else if (process.env.CI) check("there is a mail server for the test", false);
else console.log("skip real mail, this computer has no Dovecot");

async function realMail() {
  const work = mkdtempSync(`${tmpdir()}/parcel-phone-`);
  const mail = await mailServer(work);
  process.on("exit", () => {
    quiet(mail.stop);
    rmSync(work, { recursive: true, force: true });
  });
  const me = "ana@x.example";
  const arrive = (from, subject, { minutesAgo = 0, text = "The words inside." } = {}) =>
    mail.deliver(me, plain(from, subject, text, minutesAgo));
  arrive("Priya Raman <priya@rowing.example>", "Boathouse key on Saturday", { minutesAgo: 30 });
  arrive("Harbour News <news@harbour.example>", "Winter timetable", { minutesAgo: 45 });
  // The phone finds the server of this computer on itself.
  adb("reverse", `tcp:${mail.port}`, `tcp:${mail.port}`);

  await again();
  await tap(".dock button:nth-of-type(3)");
  await expect("the mailboxes are there again", (now) => now.page === "Mailboxes");
  await tap('.plist[data-shown="true"] .pprovs button:last-child');
  await expect("the sheet for a mailbox opens", (now) => now.layers === 1);
  const sheet = `document.querySelector(".conn[data-open='true']")`;
  // The step before may still be on its way out.
  const parts = (what) => `[...${sheet}.querySelectorAll(${JSON.stringify(`${what}:not([inert] *)`)})]`;
  const type = (label, value, at = 0) =>
    page(`(() => {
      const field = ${parts("label")}.filter((el) => el.textContent.trim() === ${JSON.stringify(label)})[${at}].control;
      field.value = ${JSON.stringify(value)};
      field.dispatchEvent(new Event("input", { bubbles: true }));
    })()`);
  const click = (name) => page(`${parts("button")}.find((el) => el.textContent.trim() === ${JSON.stringify(name)}).click()`);
  const says = async (words) => {
    const text = () => page(`${sheet}?.textContent ?? ""`);
    const good = await until(async () => (await text()).includes(words), 40);
    check(`the sheet says: ${words}`, Boolean(good), good ? undefined : await text());
  };
  await type("Address", me);
  await type("Password", PASSWORD);
  await click("Server settings");
  await type("Server", "127.0.0.1", 0);
  await type("Port", String(mail.port), 0);
  await type("Server", "127.0.0.1", 1);
  await type("Port", "465", 1);
  await click("Connect");
  await says("Do you know this server?");
  await click("Trust and connect");
  await says("is connected");
  picture("connected");
  await click("Done");
  if (Number(shell("getprop ro.build.version.sdk")) >= 33) {
    await press("permission_allow_button");
    const granted = () => /POST_NOTIFICATIONS: granted=true/.test(shell(`dumpsys package ${APP}`));
    check("Android asks about notifications", Boolean(await until(granted)));
  }
  await tap(".dock button:nth-of-type(1)");
  const listed = (subject) => page(`document.querySelector(".prows").textContent.includes(${JSON.stringify(subject)})`);
  check("the mail is in the inbox", Boolean(await until(() => listed("Boathouse key on Saturday"), 40)));
  picture("inbox");

  await fingers(mail, me, listed);

  const code = (digits) => ({ text: `Your code to sign in is ${digits}. It works for 10 minutes.` });
  arrive("Slipway Tickets <no-reply@slipway.example>", "Your sign-in code", code(482913));
  const card = () => page(`document.querySelector(".codecard[data-open='true']")?.textContent.replace(/\\s+/g, " ").trim()`);
  check("a card brings the code that arrives", Boolean(await until(async () => (await card())?.includes("482913"), 40)), await card());
  await sleep(600);
  picture("code");
  await reachable("the card with the code");
  await tap(".codecard .codecopy");
  check("one tap copies the code", (await pasted()) === "482913");
  check("then the card goes away", Boolean(await until(async () => !(await card()))));

  const notified = (subject) => shell("dumpsys notification --noredact").includes(`(${subject})`);
  // The mail comes at once, while Android still moves the window away.
  const ways = [
    ["Home", () => shell("input keyevent KEYCODE_HOME"), "Your tiles are ready"],
    ["back", back, "The kiln is free on Friday"],
  ];
  for (const [way, leave, subject] of ways) {
    await until(focused);
    leave();
    // A key can get lost while a busy Android still brings the window to the front.
    if (!(await until(() => !inFront(), 8))) {
      console.log(`     ${way} was pressed a second time`);
      leave();
      await until(() => !inFront());
    }
    arrive("Kiln Works <hello@kiln.example>", subject);
    check(`new mail makes a notification after ${way}`, Boolean(await until(() => notified(subject), 40)));
    start();
    await until(inFront);
    check("opening Parcel takes the notification away", Boolean(await until(() => !notified(subject))));
  }

  shell("input keyevent KEYCODE_HOME");
  await until(() => !inFront());
  arrive("Millrace Bank <security@millrace.example>", "Confirm your new device", code(730164));
  const button = "Copy 730164";
  const offered = () => shell("dumpsys notification --noredact").includes(button);
  check("the notification has a button for the code", Boolean(await until(offered, 40)));
  shell("cmd statusbar expand-notifications");
  // Android shows the buttons only when the notification is unfolded.
  if (!(await until(() => onScreen(button), 6))) await press("expand_button");
  await sleep(1000);
  picture("code-notification");
  await press(button);
  check("the notification goes away with its code", Boolean(await until(() => !offered() && !notified("Confirm your new device"))));
  shell("cmd statusbar collapse");
  check("the button does not open Parcel", !inFront());
  start();
  await until(inFront);
  check("no card offers the same code again", !(await until(card, 3)), await card());
  check("the button copies the code", (await pasted()) === "730164");

  if (root) {
    await leaveAndEnd();
    arrive("Tomás Oliveira <tomas@lake.example>", "Photos from the lake");
    shell(`am broadcast -n ${APP}/.Alarm`);
    check("new mail makes a notification while Parcel is closed", Boolean(await until(() => notified("Photos from the lake"), 60)));
    shell("cmd statusbar expand-notifications");
    await sleep(1500);
    picture("notification");
    await press("Photos from the lake");
    await until(inFront);
    await attach();
    const opened = () => page(`document.querySelector(".pread[data-open='true'] h1")?.textContent`);
    check("a tap on it opens the mail", Boolean(await until(async () => (await opened()) === "Photos from the lake", 40)), await opened());
    picture("mail");
    const read = () => mail.files(me).filter((flags) => flags.includes("S")).length;
    check("the mail is read on the server too", Boolean(await until(() => read() === 1, 40)), read());
  }

  // The address shows that the search finds something at all.
  const holds = (words) => inside(`grep -rlF ${words} . || true`);
  check("no file of Parcel holds the password", holds(PASSWORD) === "" && holds(me) !== "", [holds(PASSWORD), holds(me)]);
  const all = log();
  // Six digits can be in the log of a whole phone by chance, so only the lines of Parcel count for them.
  const own = all.match(/^.*( Parcel +:|Tauri|chromium|RustStdoutStderr).*$/gm)?.join("\n") ?? "";
  const secret = [PASSWORD, "The words inside.", "Your code to sign in"].filter((words) => all.includes(words));
  check("the log holds no password and no mail", secret.length === 0 && !/482913|730164/.test(own), secret);
}

/** What a person gets who pastes now. A page may not look into the clipboard by itself. */
async function pasted() {
  await sleep(500);
  await page(
    `document.body.insertAdjacentHTML("beforeend", '<input id="paste" style="position: fixed; inset: 150px 0 auto; z-index: 99">')`,
  );
  await tap("#paste");
  const value = () => page(`document.querySelector("#paste").value`);
  const text = await until(async () => {
    shell("input keyevent KEYCODE_PASTE");
    await sleep(500);
    return value();
  }, 10);
  console.log(`pasted ${JSON.stringify(text)}`);
  await page(`document.querySelector("#paste").remove()`);
  await until(async () => parseFloat((await state()).bottom) > 5);
  return text;
}

/** Pulling a mail aside, and holding it. */
async function fingers(mail, me, listed) {
  await followFinger();
  // The sign can be gone before this script is back.
  await page(`(() => {
    const look = () => document.querySelector(".fresh .spin") && (window.looked = true);
    new MutationObserver(look).observe(document.querySelector(".fresh"), { childList: true, subtree: true });
  })()`);
  await drag(".prow", 0, 260, 250);
  check("pulling the list down looks for new mail", Boolean(await until(() => page("window.looked"), 5)));
  check("and it comes to an end", Boolean(await until(() => page(`!document.querySelector(".fresh .spin")`), 40)));
  check("no menu opens after a pull", (await state()).layers === 0);

  const archived = () => mail.files(me, "Archive").length;
  const timetable = "Winter timetable";
  await pull(".prow", timetable, 0.2);
  await sleep(1000);
  check("a short pull does nothing", (await listed(timetable)) && archived() === 0);
  await pull(".prow", timetable, 0.7);
  const gone = await until(async () => !(await listed(timetable)));
  check("a long pull to the right archives", Boolean(gone), gone ? undefined : [await toast(), await trail()]);
  check("the mail is in the archive of the server", Boolean(await until(() => archived() === 1, 40)), archived());

  const subject = "Boathouse key on Saturday";
  await pull(".prow", subject, -0.7);
  const left = await until(async () => !(await listed(subject)));
  check("a long pull to the left deletes", Boolean(left), left ? undefined : [await toast(), await trail()]);
  // Undo goes away after six seconds.
  const deleted = () => mail.files(me, "Trash").length;
  check("the mail is in the bin of the server", Boolean(await until(() => deleted() === 1 && archived() === 1, 3)), [
    deleted(),
    archived(),
  ]);
  await tap(".toast button");
  check("Undo brings it back", Boolean(await until(() => listed(subject))));
  check("on the server too", Boolean(await until(() => deleted() === 0 && archived() === 1 && mail.files(me).length === 1, 40)));

  await hold(".prow", subject);
  await expect("a long press opens the menu, and it stays", (now) => now.layers === 1);
  picture("menu");
  await drag(".menu .mi", 0, 300);
  await expect("the menu can be pulled down, and nothing in it happens", (now) => now.layers === 0);
  check("the mail is still there", await listed(subject));
  await hold(".prow", subject);
  await expect("the menu opens again", (now) => now.layers === 1);
  await tap(".menu .mi", "Select");
  const bar = () => page(`document.querySelector(".picks[data-away='false'] b")?.textContent`);
  check("the bar for chosen mails is there", (await until(bar)) === "1");
  await sleep(600);
  picture("chosen");
  await reachable("chosen mails");
  back();
  check("back ends the choosing", Boolean(await until(async () => !(await bar()))) && inFront());
}

const crashes = [
  /FATAL EXCEPTION.*\n.*Process: app\.parcel\.mail[\s\S]{0,1500}/,
  />>> app\.parcel\.mail <<<[\s\S]{0,1500}/,
  /panicked at[\s\S]{0,300}/,
];
const crash = crashes.map((kind) => kind.exec(log())?.[0]).find(Boolean);
check("nothing crashed", !crash, crash);

console.log(problems.length ? `\n${problems.length} problems` : "\nNo problems.");
process.exit(problems.length ? 1 : 0);
