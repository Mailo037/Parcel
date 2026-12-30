// Tries the debug app on the phone or emulator that is connected through adb, and takes pictures on the way.
// Usage: node scripts/phone.mjs <apk> [folder for pictures]
// It removes an installed Parcel with all its data first.
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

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
  if (!right) problems.push(what);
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

/** A real touch, so that the keyboard opens as it does for a person. */
async function tap(selector) {
  const spot = await page(`(() => {
    const el = [...document.querySelectorAll(${JSON.stringify(selector)})].find((el) => el.checkVisibility({ visibilityProperty: true }));
    const box = el?.getBoundingClientRect();
    return box && [(box.x + box.width / 2) * devicePixelRatio, (box.y + box.height / 2) * devicePixelRatio];
  })()`);
  if (!spot) throw new Error(`nothing to tap: ${selector}`);
  shell(`input tap ${spot.map(Math.round).join(" ")}`);
  await sleep(700);
}

const back = async () => {
  shell("input keyevent KEYCODE_BACK");
  await sleep(900);
};
const inFront = () => /ResumedActivity.*app\.parcel\.mail/.test(shell("dumpsys activity activities"));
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

/** Buttons and fields that lie under a bar or outside of the window. What scrolls may do that. */
const covered = () =>
  page(`(() => {
    const safe = (side) => parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--safe-" + side)) || 0;
    return [...document.querySelectorAll("button, input, textarea")].filter((el) => {
      const box = el.getBoundingClientRect();
      if (!box.width || el.closest(".scroll, [inert], [aria-hidden='true']") || !el.checkVisibility({ visibilityProperty: true, opacityProperty: true })) return false;
      return box.top < safe("top") - 1 || box.left < safe("left") - 1 || box.right > innerWidth - safe("right") + 1 ||
        box.bottom > innerHeight - safe("bottom") + 1;
    }).map((el) => (el.className + " " + (el.ariaLabel ?? el.textContent)).trim());
  })()`);
async function reachable(where) {
  const bad = await covered();
  check(`nothing lies under the bars: ${where}`, bad.length === 0, bad.length ? bad : undefined);
}

// Whatever happens, the phone gets its settings back, and the log tells what went wrong.
const settings = ["secure show_ime_with_hard_keyboard", "system accelerometer_rotation", "system user_rotation"];
const before = settings.map((name) => shell(`settings get ${name}`));
const night = /: (\w+)/.exec(quiet(() => shell("cmd uimode night")))?.[1] ?? "auto";
const log = () => quiet(() => adb("logcat", "-d"));
process.on("exit", () => {
  writeFileSync(`${folder}/log.txt`, log());
  quiet(() => shell(`cmd uimode night ${night}`));
  for (const [at, name] of settings.entries())
    quiet(() => shell(before[at] === "null" ? `settings delete ${name}` : `settings put ${name} ${before[at]}`));
});

quiet(() => adb("uninstall", APP));
run(["install", "-r", apk], { timeout: 180_000 });
quiet(() => adb("logcat", "-G", "16M"));
adb("logcat", "-c");
shell("settings put secure show_ime_with_hard_keyboard 1");
shell("settings put system accelerometer_rotation 0");
shell("settings put system user_rotation 0");
shell("cmd uimode night no");
console.log(shell("dumpsys webviewupdate | grep 'Current WebView' || true"));
console.log(start());
await attach();
await sleep(1500);
picture("start");
let now = await state();
check("starts with the phone layout", now.layout === "phone", now);
check("knows the bars", parseFloat(now.top) > 10 && parseFloat(now.bottom) > 5);
check("says when it is ready", log().includes("the interface is ready"));
check("the start screen went away", !shell("dumpsys window").includes("Splash Screen app.parcel.mail"));
await reachable("inbox");

// The passwords
const key = () => quiet(() => shell(`run-as ${APP} od -An -tx1 no_backup/vault.key`));
const first = key();
check("the Keystore protects the key of the vault", first.startsWith("01"));

// Back
await tap(".dock button:nth-of-type(3)");
now = await state();
check("shows the mailboxes", now.page === "Mailboxes", now.page);
picture("mailboxes");
await reachable("mailboxes");
await tap('.plist[data-shown="true"] .btn');
await sleep(500);
now = await state();
check("opens a sheet", now.layers === 1, now.layers);
picture("sheet");
await reachable("sheet");
const height = now.height;
await page(`document.querySelector(".sheet[data-open='true']").insertAdjacentHTML("beforeend", '<input id="probe" aria-label="Probe">')`);
await tap("#probe");
await sleep(1500);
now = await state();
picture("keyboard");
check("the page ends above the keyboard", now.height < height - 100 && parseFloat(now.bottom) === 0, now);
await back();
now = await state();
check("back closes the keyboard first", now.height === height && now.layers === 1, now);
await back();
now = await state();
check("back closes the sheet", now.layers === 0 && now.page === "Mailboxes", now);
await back();
now = await state();
check("back goes to the inbox", now.page === "Inbox", now.page);
check("still in front", inFront());

// Looks
shell("cmd uimode night yes");
await sleep(1500);
now = await state();
check("follows the dark theme", now.theme === "dark", now.theme);
picture("dark");
shell("settings put system user_rotation 1");
await sleep(2500);
now = await state();
check("turns without starting again", now.layout === "desktop" && now.width > now.height, now);
picture("landscape");
await reachable("landscape");
shell("settings put system user_rotation 0");
shell("cmd uimode night no");
await sleep(2000);

await back();
await sleep(1000);
check("back leaves the app", !inFront());

// A new process opens the same vault.
const again = async (extra) => {
  shell(`am force-stop ${APP}`);
  start(extra);
  await attach();
};
await again();
check("the key of the vault stays the same", key() === first && first !== "");

// A tapped notification starts the app with its mail. There is none with this number, so the interface says that.
const toast = () => page("document.querySelector('.toast span').textContent.trim()");
const stamp = />([^<]+)</.exec(quiet(() => shell(`run-as ${APP} cat shared_prefs/phone.xml`)).split('name="stamp"')[1])?.[1];
const tapped = (stamp) => `-a android.intent.action.VIEW -d parcel:mail/987654321 --es stamp ${stamp}`;
await again(tapped(stamp));
check("a tapped notification reaches the interface", Boolean(await until(toast, 10)), await toast());
await again(tapped("made-up"));
await sleep(3000);
check("another app can not open a mail", (await toast()) === "", await toast());
start(tapped(stamp));
check("a tapped notification reaches an open Parcel", Boolean(await until(toast, 10)), await toast());

// Without a window
const root = quiet(() => adb("root"));
await sleep(3000);
adb("wait-for-device");
if (/root/.test(root) && !/cannot/.test(root)) {
  shell("input keyevent KEYCODE_HOME");
  await sleep(500);
  shell(`am kill ${APP}`);
  await until(() => !running(), 5);
  check("Android ended the process", !running());
  const results = () => log().match(/Worker result [A-Z]+ for Work.*app\.parcel\.mail\.CatchUp.*/g) ?? [];
  const old = results().length;
  shell(`am broadcast -n ${APP}/.Alarm`);
  await until(() => results().length > old, 40);
  const done = results().slice(old).at(-1);
  check("the background run works without a window", Boolean(done?.includes("SUCCESS")), done ?? "no result");
  check("the background run opened the engine", !log().includes("the engine did not start in the background"));
} else console.log("skip the background run, this phone has no root");

const crashes = [
  /FATAL EXCEPTION.*\n.*Process: app\.parcel\.mail[\s\S]{0,1500}/,
  />>> app\.parcel\.mail <<<[\s\S]{0,1500}/,
  /panicked at[\s\S]{0,300}/,
];
const crash = crashes.map((kind) => kind.exec(log())?.[0]).find(Boolean);
check("nothing crashed", !crash, crash);

console.log(problems.length ? `\n${problems.length} problems` : "\nNo problems.");
process.exit(problems.length ? 1 : 0);
