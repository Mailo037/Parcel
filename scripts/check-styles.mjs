// Keeps the design rules of DESIGN.md: tokens instead of loose colours and radii, no gradients, no shadows,
// and logical directions, so that right-to-left languages work by themselves. Also looks at the names of the files.
import { readFileSync, readdirSync } from "node:fs";

const root = new URL("../ui/src/", import.meta.url);
const all = readdirSync(root, { recursive: true });
const files = all.filter((file) => /\.(css|svelte)$/.test(file) && !file.endsWith("tokens.css"));
const problems = [];

// Windows does not tell capitals from small letters: "./sheets.svelte" would find Sheets.svelte instead of sheets.svelte.ts.
const names = Map.groupBy(all, (file) => file.replace(/\.ts$/, "").toLowerCase());
for (const same of names.values()) if (same.length > 1) problems.push(`${same.join(", ")}: the same name on Windows`);

/** What is forbidden and what to use instead. A line with an "allowed:" comment may stay. */
const rules = [
  [/^(?!.*mask).*#[0-9a-f]{3,8}\b/i, "use a colour token"],
  [/border-radius:(?!.*var\(--radius)[^;]*\d(px|rem)/, "use --radius, --radius-sm, --radius-lg or --radius-bar"],
  [/^(?!.*mask).*-gradient\(/, "no gradients, only the edge fade of a scroll area is allowed"],
  [/(box|text)-shadow:(?!\s*none)/, "no shadows"],
  [/text-transform:\s*uppercase/, "no capitals"],
  [/(^|[\s;{])(margin|padding|border)-(left|right)\b/, "use the logical property (inline-start, inline-end)"],
  [/(^|[\s;{])(left|right):(?!\s*50%)/, "use inset-inline-start or inset-inline-end"],
  [/text-align:\s*(left|right)/, "use start or end"],
];

for (const file of files) {
  const source = readFileSync(new URL(file, root), "utf8");
  // Only the styles count. Markup and scripts may well talk about "left:" or "#each".
  const css = file.endsWith(".css") ? source : [...source.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]).join("\n");
  css.split("\n").forEach((line, index) => {
    if (line.includes("/* allowed:")) return;
    for (const [pattern, advice] of rules) if (pattern.test(line)) problems.push(`${file}:${index + 1}: ${line.trim()}  (${advice})`);
  });
}

if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`${files.length} files keep the design rules.`);
