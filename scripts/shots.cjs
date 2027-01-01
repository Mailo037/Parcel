// Takes pictures of the demo in the sizes and looks that matter. Usage: npm run shots -- [folder] [url] [filter]
// Needs Playwright on the computer: npm install --global playwright && npx playwright install chromium
const { execSync } = require("node:child_process");
const fs = require("node:fs");
const { createRequire } = require("node:module");

const global = createRequire(`${execSync("npm root --global").toString().trim()}/`);
const { chromium } = global("playwright");

const [folder = "shots", url = "http://127.0.0.1:5173/", filter = ""] = process.argv.slice(2);
const desktop = { width: 1280, height: 800 };
const tablet = { width: 1194, height: 834 };
const upright = { width: 834, height: 1194 };
const narrow = { width: 800, height: 700 };
const phone = { width: 390, height: 844 };
const small = { width: 330, height: 640 };

// Steps find things by class, so that they work in every language.
const click = (what) => (page) => page.locator(what).first().click();
const fill = (label, text) => (page) =>
  page.locator(".conn[data-open=true] .step:not([inert])").getByLabel(label, { exact: true }).fill(text);
const wait = (ms) => (page) => page.waitForTimeout(ms);
const row = (n) => (page) => page.locator(".row, .prow").nth(n).click();
/** Opens the mail with these words in its subject. */
const mail = (words) => (page) => page.locator(".row, .prow").filter({ hasText: words }).first().click();
const inFrame = (what) => (page) => page.frameLocator(".mailframe:not([inert] .mailframe)").locator(what).first().click();
const bottom = (what) => (page) => page.locator(what).evaluate((box) => (box.scrollTop = box.scrollHeight));

/** As far as a finger swiped up on a page of the phone. */
const swiped = (page, by) => (window) =>
  window.locator(`${page} .snaps`).evaluate((box, by) => (document.activeElement.blur(), (box.scrollTop = by)), by);

const add = (page) => page.locator(".navs .nav").last().click();
const tile = (n) => (page) => page.locator(".prov").nth(n).click();
const send = click(".conn[data-open=true] .btn.main");
const [GMAIL, OUTLOOK, , PROTON, GMX, OTHER] = [0, 1, 2, 3, 4, 5];
const settings = click(".side > .nav");
/** On the phone the mailboxes have a tab, and the settings stand below the folders. */
const boxes = (page) => page.locator(".dock button").last().click();
const phoneSettings = [click(".ptitle"), (page) => page.locator(".pfold .mi").last().click()];
const [LOOK, LANGUAGE, BOXES, LOGIN] = [0, 1, 2, 3];
/** The menu behind the three dots of the open mail. */
const more = click("[aria-haspopup=menu]:visible");
/** A page of the settings, by its place in the list. */
const setting = (n) => [settings, (page) => page.locator(".settings nav .mi").nth(n).click()];
/** On the phone "Swiping" stands before the login, which is the last page everywhere. */
const phoneSetting = (n) => [
  ...phoneSettings,
  (page) =>
    page
      .locator(".setlist .boxrow")
      .nth(n === LOGIN ? -1 : n)
      .click(),
  wait(300),
];
const signIn = (n, address, password) => [
  add,
  tile(n),
  fill("Address", address),
  fill(n === GMAIL ? "App password" : "Password", password),
  send,
  wait(900),
];

/** These go by the English names. */
const press = (name) => async (page) => {
  await page.getByRole("button", { name, exact: true }).filter({ visible: true }).first().click();
  await page.waitForTimeout(300);
};
const label = (name, text) => (page) => page.getByLabel(name, { exact: true }).fill(text);
const drawing = { name: "shelf-drawing.pdf", mimeType: "application/pdf", buffer: Buffer.alloc(420_000) };
const write = [
  press("Write"),
  label("To", "jonas@weber-joinery.example, "),
  label("Subject", "Oak boards for the shelf"),
  label("Message", "Hello Jonas,\n\nthe boards can come on Thursday. The drawing is attached.\n\nMara"),
  (page) => page.locator('input[type="file"]').setInputFiles(drawing),
  wait(700),
];
const scheduled = press(/^Scheduled/);
const snoozed = press(/^Snoozed/);
/** The same in every language. */
const snoozedTab = (page) => page.locator(".dock button").nth(2).click();

/** name, size, language, theme, density, steps, address of the demo */
const shots = [
  ["desktop-light", desktop, "en", "light", "spacious"],
  ["desktop-dark", desktop, "en", "dark", "spacious"],
  ["desktop-compact", desktop, "en", "light", "compact"],
  ["desktop-compact-dark", desktop, "de", "dark", "compact"],
  ["desktop-german", desktop, "de", "light", "spacious"],
  ["desktop-arabic", desktop, "ar", "light", "spacious"],
  ["desktop-narrow", narrow, "en", "light", "spacious"],
  ["phone-light", phone, "en", "light", "spacious"],
  ["phone-dark", phone, "en", "dark", "spacious"],
  ["phone-compact", phone, "en", "light", "compact"],
  ["phone-swiped", phone, "en", "light", "spacious", [swiped(".plist", 100)]],
  ["phone-reader", phone, "en", "light", "spacious", [row(1)]],
  ["phone-arabic", phone, "ar", "light", "spacious"],
  ["phone-small", small, "de", "light", "spacious"],

  ["connect-start", desktop, "en", "light", "spacious", [add]],
  ["connect-start-wrong", desktop, "en", "dark", "spacious", [add, fill("Address", "mara"), send]],
  ["connect-gmail", desktop, "en", "light", "spacious", [add, tile(GMAIL)]],
  ["connect-gmail-wrong", desktop, "en", "dark", "spacious", signIn(GMAIL, "mara@gmail.example", "wrong")],
  ["connect-gmx", desktop, "en", "light", "spacious", [add, tile(GMX)]],
  ["connect-gmx-app-password", desktop, "en", "light", "spacious", signIn(GMX, "mara@gmx.example", "apppass")],
  ["connect-outlook", desktop, "en", "light", "spacious", [add, tile(OUTLOOK)]],
  ["connect-outlook-waiting", desktop, "en", "dark", "spacious", [add, tile(OUTLOOK), send, wait(600)]],
  ["connect-outlook-stuck", desktop, "en", "light", "spacious", [add, tile(OUTLOOK)], "?unregistered"],
  ["connect-proton", desktop, "en", "light", "spacious", [add, tile(PROTON)], "?platform=windows"],
  ["connect-proton-narrow", narrow, "en", "light", "spacious", [add, tile(PROTON), click(".conn .more")]],
  ["connect-other", desktop, "en", "light", "spacious", [add, tile(OTHER)]],
  ["connect-servers", desktop, "en", "light", "spacious", signIn(OTHER, "mara@noserver.example", "tea")],
  ["connect-certificate", desktop, "en", "light", "spacious", signIn(OTHER, "mara@cert.example", "tea")],
  ["connect-busy", desktop, "en", "light", "spacious", signIn(OTHER, "mara@slow.example", "tea")],
  ["connect-done", desktop, "en", "light", "spacious", signIn(GMAIL, "mara@gmail.example", "tea")],
  ["connect-done-dark", desktop, "en", "dark", "spacious", signIn(GMAIL, "mara@gmail.example", "tea")],

  ["phone-mailboxes", phone, "en", "light", "spacious", [boxes]],
  ["phone-mailboxes-trouble", phone, "en", "dark", "spacious", [boxes], "?trouble"],
  ["phone-connect-gmail", phone, "en", "light", "spacious", [boxes, click(".pprovs button")]],
  ["phone-connect-gmail-small", small, "en", "dark", "spacious", [boxes, click(".pprovs button")]],
  [
    "phone-connect-proton",
    phone,
    "en",
    "light",
    "spacious",
    [boxes, (page) => page.locator(".pprovs button").nth(PROTON).click()],
    "?platform=android",
  ],
  [
    "phone-connect-servers",
    small,
    "en",
    "light",
    "spacious",
    [boxes, (page) => page.locator(".pprovs button").nth(OTHER).click(), click(".conn .more")],
  ],

  ["edit", desktop, "en", "light", "spacious", [...setting(BOXES), click(".boxes .boxrow")]],
  ["edit-trouble", desktop, "en", "dark", "spacious", [click(".boxnav .trouble")], "?trouble"],
  ["sign-in-again", desktop, "en", "light", "spacious", [(page) => page.locator(".boxnav .trouble").nth(1).click()], "?trouble"],
  ["phone-edit", phone, "en", "light", "spacious", [...phoneSetting(BOXES), click(".boxes .boxrow")]],

  ["settings-look", desktop, "en", "light", "spacious", setting(LOOK)],
  ["settings-look-dark", desktop, "en", "dark", "compact", setting(LOOK)],
  ["settings-look-narrow", { width: 776, height: 560 }, "de", "dark", "spacious", setting(LOOK)],
  ["settings-look-arabic", desktop, "ar", "light", "spacious", setting(LOOK)],
  ["settings-language", desktop, "de", "light", "spacious", setting(LANGUAGE)],
  ["settings-mailboxes", desktop, "en", "light", "spacious", setting(BOXES)],
  ["settings-mailboxes-trouble", desktop, "en", "dark", "spacious", setting(BOXES), "?trouble"],
  ["settings-mailboxes-empty", desktop, "en", "light", "spacious", setting(BOXES), "?empty"],
  ["settings-login", desktop, "en", "light", "spacious", setting(LOGIN)],
  ["phone-settings", phone, "en", "light", "spacious", phoneSettings],
  ["phone-settings-dark", small, "de", "dark", "spacious", phoneSettings],
  ["phone-settings-look", phone, "en", "light", "spacious", phoneSetting(LOOK)],
  ["phone-settings-look-small", small, "de", "dark", "compact", phoneSetting(LOOK)],
  ["phone-settings-language", phone, "en", "light", "spacious", phoneSetting(LANGUAGE)],
  ["phone-settings-mailboxes", phone, "en", "light", "spacious", phoneSetting(BOXES)],
  ["phone-settings-login", phone, "en", "light", "spacious", phoneSetting(LOGIN)],

  ["menu-mail", desktop, "de", "light", "spacious", [mail("Six films for cold evenings"), more]],
  ["menu-mail-dark", { width: 776, height: 640 }, "de", "dark", "spacious", [mail("Six films for cold evenings"), more]],
  ["menu-mail-arabic", desktop, "ar", "light", "compact", [more]],
  ["menu-mailbox", desktop, "en", "light", "spacious", [(page) => page.locator(".boxnav").first().click({ button: "right" })]],
  ["phone-menu-mail", phone, "de", "light", "spacious", [mail("Six films for cold evenings"), more]],

  ["empty", desktop, "en", "light", "spacious", [], "?empty"],
  ["empty-dark", narrow, "en", "dark", "spacious", [], "?empty"],
  ["loading", desktop, "en", "light", "spacious", [], "?loading"],
  ["broken", desktop, "en", "light", "spacious", [], "?broken"],
  ["tablet", tablet, "en", "light", "spacious", [], "?platform=ios"],
  ["tablet-compact", upright, "ar", "dark", "compact", [], "?platform=ios"],
  ["tablet-broken", tablet, "en", "light", "spacious", [], "?platform=ios&broken"],
  ["offline", desktop, "en", "light", "spacious", [], "?offline"],
  ["trouble", desktop, "en", "light", "spacious", [], "?trouble"],
  ["trouble-dark", desktop, "en", "dark", "compact", [], "?trouble"],
  ["phone-empty", phone, "en", "light", "spacious", [], "?empty"],
  ["phone-empty-dark", small, "en", "dark", "spacious", [], "?empty"],
  ["phone-loading", phone, "en", "light", "spacious", [], "?loading"],
  ["phone-broken", phone, "en", "light", "spacious", [], "?broken"],
  ["phone-offline", phone, "en", "dark", "spacious", [], "?offline"],
  ["phone-trouble", phone, "en", "light", "spacious", [], "?trouble"],

  ["code", desktop, "en", "light", "spacious", [wait(1800), mail("Your sign-in code")], "?code"],
  ["code-dark", desktop, "en", "dark", "compact", [wait(1800)], "?code"],
  ["phone-code", phone, "en", "light", "spacious", [wait(1800)], "?code"],
  ["phone-code-arabic", small, "ar", "dark", "spacious", [wait(1800)], "?code"],
  ["phone-code-mail", phone, "en", "light", "spacious", [mail("Your sign-in code")]],
  ["phone-chosen", phone, "en", "light", "spacious", [click(".facehit"), row(3)]],
  ["phone-chosen-compact", small, "en", "dark", "compact", [click(".facehit"), row(3)]],
  ["phone-chosen-small", small, "en", "light", "spacious", [click(".facehit"), row(2)]],

  ["mail-pictures-off", desktop, "en", "light", "spacious", [mail("Six films for cold evenings")]],
  ["mail-pictures-on", desktop, "en", "light", "spacious", [mail("Six films for cold evenings"), click(".pictures button"), wait(500)]],
  ["mail-pictures-dark", desktop, "en", "dark", "spacious", [mail("Six films for cold evenings")]],
  ["mail-own-dark", desktop, "en", "light", "spacious", [mail("The big kiln is free")]],
  ["mail-own-dark-dark", desktop, "en", "dark", "compact", [mail("The big kiln is free")]],
  ["mail-quote-html", desktop, "en", "light", "spacious", [mail("Who rows on Saturday")]],
  ["mail-quote-html-open", desktop, "en", "dark", "spacious", [mail("Who rows on Saturday"), inFrame("summary"), wait(300)]],
  ["mail-quote-plain", desktop, "en", "light", "spacious", [mail("Price for the oak table")]],
  ["mail-quote-plain-open", desktop, "en", "dark", "spacious", [mail("Price for the oak table"), click(".fold"), wait(300)]],
  ["mail-arabic", desktop, "en", "light", "spacious", [mail("بلاطات")]],
  [
    "phone-mail-pictures",
    phone,
    "en",
    "light",
    "spacious",
    [mail("Six films for cold evenings"), wait(500), click(".pictures button"), wait(500)],
  ],
  ["phone-mail-end", phone, "en", "dark", "spacious", [mail("Six films for cold evenings"), wait(500), bottom(".pread .scroll")]],
  ["phone-mail-own-dark", small, "en", "dark", "spacious", [mail("The big kiln is free"), wait(500)]],
  ["phone-mail-quote", phone, "en", "light", "spacious", [mail("Who rows on Saturday"), wait(500), inFrame("summary"), wait(300)]],
  ["phone-mail-arabic", phone, "en", "dark", "spacious", [mail("بلاطات"), wait(500)]],

  ["write-desktop", desktop, "en", "light", "spacious", write],
  ["write-desktop-dark", desktop, "en", "dark", "spacious", write],
  ["write-desktop-sender", desktop, "en", "light", "spacious", [...write, press("Change sender")]],
  ["write-desktop-later", desktop, "en", "light", "spacious", [...write, press("Send later")]],
  ["write-desktop-narrow", { width: 760, height: 640 }, "en", "light", "spacious", write],
  ["write-desktop-reply", desktop, "en", "light", "spacious", [press("Reply")]],
  ["write-phone", phone, "en", "light", "spacious", write],
  ["write-phone-swiped", phone, "en", "light", "spacious", [...write, swiped(".pcomp", 90)]],
  ["write-phone-swiped-away", phone, "en", "light", "spacious", [...write, swiped(".pcomp", 999)]],
  ["write-phone-dark", phone, "en", "dark", "spacious", write],
  ["write-phone-small", small, "en", "light", "spacious", write],
  ["write-phone-later", phone, "en", "light", "spacious", [...write, press(/Goes out/)]],
  ["write-phone-calendar", phone, "en", "light", "spacious", [...write, press(/Goes out/), press(/Another time/)]],
  ["scheduled-desktop", desktop, "en", "light", "spacious", [scheduled]],
  ["scheduled-desktop-compact", desktop, "en", "dark", "compact", [scheduled]],
  ["scheduled-desktop-trouble", desktop, "en", "light", "spacious", [scheduled], "?trouble"],
  ["scheduled-phone", phone, "en", "light", "spacious", [scheduled]],
  ["scheduled-phone-reader", phone, "en", "light", "spacious", [scheduled, row(0)]],

  ["snoozed-desktop", desktop, "en", "light", "spacious", [snoozed]],
  ["snoozed-desktop-dark", desktop, "en", "dark", "spacious", [snoozed]],
  ["snoozed-desktop-compact", desktop, "en", "light", "compact", [snoozed]],
  ["snoozed-desktop-compact-dark", desktop, "en", "dark", "compact", [snoozed]],
  ["snoozed-phone", phone, "en", "light", "spacious", [snoozed]],
  ["snoozed-phone-dark", phone, "en", "dark", "spacious", [snoozed]],
  ["snoozed-phone-compact", phone, "en", "light", "compact", [snoozed]],
  ["snoozed-phone-compact-dark", small, "en", "dark", "compact", [snoozed]],
  ["snoozed-phone-arabic", small, "ar", "light", "spacious", [snoozedTab]],
  ["snoozed-phone-reader", phone, "en", "light", "spacious", [snoozed, row(0)]],
  ["snoozed-phone-reader-arabic", small, "ar", "dark", "spacious", [snoozedTab, row(0)]],
  ["snooze-desktop", desktop, "en", "light", "spacious", [press("Snooze")]],
  ["snooze-desktop-dark", desktop, "en", "dark", "compact", [press("Snooze")]],
  ["snooze-desktop-longer", desktop, "en", "light", "spacious", [snoozed, press("Snooze longer")]],
  ["snooze-phone", phone, "en", "light", "spacious", [row(1), press("Snooze")]],
  ["snooze-phone-dark", small, "en", "dark", "compact", [row(1), press("Snooze")]],
  ["snooze-phone-android", phone, "en", "light", "spacious", [row(1), press("Snooze")], "?platform=android"],
  ["snooze-phone-calendar", phone, "en", "light", "spacious", [row(1), press("Snooze"), press(/Another time/)]],
  [
    "snooze-desktop-arabic",
    desktop,
    "ar",
    "light",
    "spacious",
    [(page) => page.locator(".side .nav").nth(3).click(), wait(700), click(".read .ib")],
  ],
  ["snooze-phone-arabic", small, "ar", "light", "spacious", [row(0), (page) => page.locator(".pread[data-open=true] .pib").nth(1).click()]],
  ["returned-desktop", desktop, "en", "light", "spacious", [wait(1800)], "?back"],
  ["returned-desktop-compact", desktop, "en", "dark", "compact", [wait(1800)], "?back"],
  ["returned-phone", phone, "en", "light", "spacious", [wait(1800)], "?back"],
  ["returned-phone-compact", small, "en", "dark", "compact", [wait(1800)], "?back"],
  ["snoozed-found", desktop, "en", "light", "spacious", [(page) => page.locator(".sfield input").fill("mara"), wait(700)]],
];

/** Stands in for the pictures of the sample newsletters, so that nothing is asked from the web. */
const picture = `<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="560"><rect width="1200" height="560" fill="#b7cbe8"/><circle cx="900" cy="170" r="80" fill="#fff"/><path d="M0 560 380 190l250 240 170-150 400 280z" fill="#4a6fae"/></svg>`;

(async () => {
  fs.mkdirSync(folder, { recursive: true });
  const browser = await chromium.launch();
  const problems = [];
  const left = shots.filter(([name]) => new RegExp(filter).test(name));
  const worker = async () => {
    for (let shot = left.shift(); shot; shot = left.shift()) {
      const [name, viewport, language, theme, density, steps = [], look = ""] = shot;
      const touch = viewport.width < 700;
      const context = await browser.newContext({ viewport, locale: language, hasTouch: touch, reducedMotion: "reduce" });
      const page = await context.newPage();
      page.setDefaultTimeout(5000);
      page.on("console", (m) => ["error", "warning"].includes(m.type()) && problems.push(`${name}: ${m.text()}`));
      page.on("pageerror", (e) => problems.push(`${name}: ${e.message}`));
      await context.route(/^https:\/\/pictures\./, (route) => route.fulfill({ contentType: "image/svg+xml", body: picture }));
      await page.addInitScript(
        (prefs) => {
          if (top === self) localStorage.setItem("parcel.view", JSON.stringify(prefs));
        },
        { theme, density, language },
      );
      await page.goto(url + look);
      await page.waitForTimeout(1200);
      try {
        for (const step of steps) {
          await step(page);
          await page.waitForTimeout(300);
        }
      } catch (e) {
        problems.push(`${name}: ${e.message.split("\n")[0]}`);
      }
      await page.waitForTimeout(300);
      await page.screenshot({ path: `${folder}/${name}.png` });
      const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      if (wide > 0) problems.push(`${name}: page is ${wide}px wider than the window`);
      await context.close();
    }
  };
  await Promise.all(Array.from({ length: 8 }, worker));
  await browser.close();
  console.log(problems.length ? problems.join("\n") : "No problems.");
  process.exitCode = problems.length ? 1 : 0;
})();
