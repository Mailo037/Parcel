// Takes pictures of the demo in the sizes and looks that matter. Usage: npm run shots -- [folder] [url] [filter]
// Needs Playwright on the computer: npm install --global playwright && npx playwright install chromium
const { execSync } = require("node:child_process");
const fs = require("node:fs");
const { createRequire } = require("node:module");

const global = createRequire(`${execSync("npm root --global").toString().trim()}/`);
const { chromium } = global("playwright");

const [folder = "shots", url = "http://127.0.0.1:5173/", filter = ""] = process.argv.slice(2);
const desktop = { width: 1280, height: 800 };
const phone = { width: 390, height: 844 };
const row = (n) => async (page) => {
  await page.locator(".row, .prow").nth(n).click();
  await page.waitForTimeout(500);
};

const press =
  (name, role = "button") =>
  async (page) => {
    await page.getByRole(role, { name, exact: true }).filter({ visible: true }).first().click();
    await page.waitForTimeout(500);
  };
const all =
  (...steps) =>
  async (page) => {
    for (const step of steps) await step(page);
  };
const write = async (page) => {
  await press("Write")(page);
  await page.getByLabel("To", { exact: true }).fill("jonas@weber-joinery.example, ");
  await page.getByLabel("Subject", { exact: true }).fill("Oak boards for the shelf");
  await page
    .getByLabel("Message", { exact: true })
    .fill("Hello Jonas,\n\nthe boards can come on Thursday. The drawing is attached.\n\nMara");
  const file = { name: "shelf-drawing.pdf", mimeType: "application/pdf", buffer: Buffer.alloc(420_000) };
  await page.locator('input[type="file"]').setInputFiles(file);
  await page.waitForTimeout(700);
};

/** name, size, language, theme, density, steps */
const shots = [
  ["desktop-light", desktop, "en", "light", "spacious"],
  ["desktop-dark", desktop, "en", "dark", "spacious"],
  ["desktop-compact", desktop, "en", "light", "compact"],
  ["desktop-german", desktop, "de", "light", "spacious"],
  ["desktop-arabic", desktop, "ar", "light", "spacious"],
  ["desktop-narrow", { width: 800, height: 700 }, "en", "light", "spacious"],
  ["phone-light", phone, "en", "light", "spacious"],
  ["phone-dark", phone, "en", "dark", "spacious"],
  ["phone-compact", phone, "en", "light", "compact"],
  ["phone-reader", phone, "en", "light", "spacious", row(1)],
  ["phone-arabic", phone, "ar", "light", "spacious"],
  ["phone-small", { width: 330, height: 640 }, "de", "light", "spacious"],
  ["write-desktop", desktop, "en", "light", "spacious", write],
  ["write-desktop-dark", desktop, "en", "dark", "spacious", write],
  ["write-desktop-sender", desktop, "en", "light", "spacious", all(write, press("Change sender"))],
  ["write-desktop-later", desktop, "en", "light", "spacious", all(write, press("Send later"))],
  ["write-desktop-narrow", { width: 760, height: 640 }, "en", "light", "spacious", write],
  ["write-desktop-reply", desktop, "en", "light", "spacious", press("Reply")],
  ["write-phone", phone, "en", "light", "spacious", write],
  ["write-phone-dark", phone, "en", "dark", "spacious", write],
  ["write-phone-small", { width: 330, height: 640 }, "en", "light", "spacious", write],
  ["write-phone-later", phone, "en", "light", "spacious", all(write, press(/Goes out/))],
  ["write-phone-calendar", phone, "en", "light", "spacious", all(write, press(/Goes out/), press(/Another time/))],
  ["scheduled-desktop", desktop, "en", "light", "spacious", press(/^Scheduled/)],
  ["scheduled-desktop-compact", desktop, "en", "dark", "compact", press(/^Scheduled/)],
  ["scheduled-phone", phone, "en", "light", "spacious", press(/^Scheduled/)],
  ["scheduled-phone-reader", phone, "en", "light", "spacious", all(press(/^Scheduled/), row(0))],
];

(async () => {
  fs.mkdirSync(folder, { recursive: true });
  const browser = await chromium.launch();
  const problems = [];
  await Promise.all(
    shots
      .filter(([name]) => name.includes(filter))
      .map(async ([name, viewport, language, theme, density, steps]) => {
        const touch = viewport.width < 700;
        const context = await browser.newContext({ viewport, locale: language, hasTouch: touch, reducedMotion: "reduce" });
        const page = await context.newPage();
        page.on("console", (m) => ["error", "warning"].includes(m.type()) && problems.push(`${name}: ${m.text()}`));
        page.on("pageerror", (e) => problems.push(`${name}: ${e.message}`));
        await page.addInitScript((prefs) => localStorage.setItem("parcel.view", JSON.stringify(prefs)), { theme, density, language });
        await page.goto(url);
        await page.waitForTimeout(1200);
        if (steps) await steps(page);
        await page.screenshot({ path: `${folder}/${name}.png` });
        const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
        if (wide > 0) problems.push(`${name}: page is ${wide}px wider than the window`);
        await context.close();
      }),
  );
  await browser.close();
  console.log(problems.length ? problems.join("\n") : "No problems.");
  process.exitCode = problems.length ? 1 : 0;
})();
