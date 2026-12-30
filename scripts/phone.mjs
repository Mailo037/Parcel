// Tries the debug app on the phone or emulator that is connected through adb, and takes pictures on the way.
// Usage: node scripts/phone.mjs <apk> [folder for pictures]. The app is installed fresh, so its mail is gone afterwards.
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

const APP = "app.parcel.mail";
const PORT = 9333;
const [apk, folder = "shots/phone"] = process.argv.slice(2);
if (!apk) throw new Error("which apk?");
mkdirSync(folder, { recursive: true });

const adb = (...args) => execFileSync("adb", args, { encoding: "utf8", maxBuffer: 64e6 }).trim();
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

function picture(name) {
  writeFileSync(`${folder}/${name}.png`, execFileSync("adb", ["exec-out", "screencap", "-p"], { maxBuffer: 64e6 }));
}

/** The page inside the app, through the developer tools that every debug version has. */
let page;
async function attach() {
  const pid = await until(() => shell(`pidof ${APP}`));
  await until(() => shell("cat /proc/net/unix").includes(`webview_devtools_remote_${pid}`));
  adb("forward", `tcp:${PORT}`, `localabstract:webview_devtools_remote_${pid}`);
  const target = await until(async () =>
    (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).find((entry) => entry.type === "page"),
  );
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done, fail) => ((socket.onopen = done), (socket.onerror = fail)));
  const waiting = new Map();
  let next = 0;
  socket.onmessage = ({ data }) => {
    const answer = JSON.parse(data);
    waiting.get(answer.id)?.(answer);
    waiting.delete(answer.id);
  };
  page = (expression) =>
    new Promise((done, fail) => {
      const id = ++next;
      waiting.set(id, ({ result, error }) => {
        if (error || result.exceptionDetails) fail(new Error(JSON.stringify(error ?? result.exceptionDetails)));
        else done(result.result.value);
      });
      socket.send(JSON.stringify({ id, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } }));
    });
  await until(() => page("!!document.querySelector('.app .ph, .app .body')"));
}

/** A real touch, so that the keyboard opens as it does for a person. */
async function tap(selector) {
  const spot = await page(`(() => {
    const box = [...document.querySelectorAll(${JSON.stringify(selector)})].find((el) => el.checkVisibility({ visibilityProperty: true })).getBoundingClientRect();
    return [(box.x + box.width / 2) * devicePixelRatio, (box.y + box.height / 2) * devicePixelRatio];
  })()`);
  shell(`input tap ${spot.map(Math.round).join(" ")}`);
  await sleep(700);
}

const back = async () => {
  shell("input keyevent KEYCODE_BACK");
  await sleep(900);
};
const inFront = () => /ResumedActivity.*app\.parcel\.mail/.test(shell("dumpsys activity activities"));
const start = () => shell(`am start -W -n ${APP}/.MainActivity`);
const state = () =>
  page(`(() => {
    const css = (name) => getComputedStyle(document.documentElement).getPropertyValue(name);
    return { theme: document.querySelector(".app").dataset.theme, layout: document.querySelector(".app").dataset.layout,
      top: css("--safe-top"), bottom: css("--safe-bottom"), left: css("--safe-left"), right: css("--safe-right"),
      width: innerWidth, height: innerHeight, page: document.querySelector('.plist[data-shown="true"]')?.getAttribute("aria-label"),
      layers: document.querySelectorAll('[role="dialog"][data-open="true"], [role="menu"][data-open="true"]').length };
  })()`);

quiet(() => adb("uninstall", APP));
adb("install", "-r", apk);
adb("logcat", "-c");
shell("settings put secure show_ime_with_hard_keyboard 1");
console.log(shell("dumpsys webviewupdate | grep 'Current WebView' || true"));
console.log(start());
await attach();
await sleep(1500);
picture("start");
let now = await state();
check("starts with the phone layout", now.layout === "phone", now);
check("knows the bars", parseFloat(now.top) > 10 && parseFloat(now.bottom) > 5);
check("the start screen went away", !shell("dumpsys window").includes("Splash Screen app.parcel.mail"));

// The passwords
const key = () => quiet(() => shell(`run-as ${APP} od -An -tx1 no_backup/vault.key`));
const first = key();
check("the Keystore protects the key of the vault", first.startsWith("01"));

// Back
await tap(".dock button:nth-of-type(3)");
now = await state();
check("shows the mailboxes", now.page === "Mailboxes", now.page);
picture("mailboxes");
await tap('.plist[data-shown="true"] .btn, .plist[data-shown="true"] .pprovs button');
await sleep(500);
now = await state();
check("opens a sheet", now.layers === 1, now.layers);
const height = now.height;
await tap(".sheet[data-open='true'] input, .conn[data-open='true'] input");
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
shell("settings put system accelerometer_rotation 0");
shell("settings put system user_rotation 1");
await sleep(2500);
now = await state();
check("turns without starting again", now.layout === "desktop" && now.width > now.height, now);
picture("landscape");
shell("settings put system user_rotation 0");
shell("cmd uimode night no");
await sleep(2000);

await back();
await sleep(1000);
check("back leaves the app", !inFront());

// A new process opens the same vault.
shell(`am force-stop ${APP}`);
start();
await attach();
check("the key of the vault stays the same", key() === first && first !== "");

// Without a window
const root = quiet(() => adb("root"));
await sleep(3000);
adb("wait-for-device");
if (/root/.test(root) && !/cannot/.test(root)) {
  shell("input keyevent KEYCODE_HOME");
  await sleep(500);
  shell(`am kill ${APP}`);
  await until(() => !quiet(() => shell(`pidof ${APP}`)), 5);
  check("Android ended the process", !quiet(() => shell(`pidof ${APP}`)));
  adb("logcat", "-c");
  shell(`am broadcast -n ${APP}/.Alarm`);
  const done = await until(() => /Worker result (SUCCESS|FAILURE|RETRY)[^\n]*/.exec(adb("logcat", "-d"))?.[0], 40);
  check("the background run works without a window", done?.includes("SUCCESS"), done);
} else console.log("skip the background run, this phone has no root");

const log = adb("logcat", "-d");
writeFileSync(`${folder}/log.txt`, log);
const crash = /(FATAL EXCEPTION|Fatal signal|panicked at)[\s\S]{0,600}/.exec(log)?.[0];
check("nothing crashed", !crash, crash);

console.log(problems.length ? `\n${problems.length} problems` : "\nNo problems.");
process.exit(problems.length ? 1 : 0);
