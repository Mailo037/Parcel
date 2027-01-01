// Writes the licenses of every library that Parcel ships into ui/public/licenses.txt, so that they are part of the app
// and of the website. Usage: npm run licenses, or with --check to see whether the file still fits the lock files.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const target = path.join(root, "ui/public/licenses.txt");
const read = (file) => readFileSync(file, "utf8").replaceAll("\r\n", "\n");

// The version of Parcel itself does not matter, only its libraries do.
const locks = read(path.join(root, "Cargo.lock")).replace(/name = "parcel-[^[]*/g, "") + read(path.join(root, "package-lock.json"));
const stamp = `Lock files: ${createHash("sha256").update(locks).digest("hex")}`;

if (process.argv.includes("--check")) {
  if (existsSync(target) && read(target).includes(stamp)) process.exit(0);
  console.error("The libraries changed. Run `npm run licenses` and commit ui/public/licenses.txt.");
  process.exit(1);
}

/** Everything that ends up in the app or the server on one of the systems. Tools for building and testing stay out. */
function crates() {
  const found = new Map();
  for (const system of ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-linux-android", "aarch64-apple-ios"]) {
    const args = ["metadata", "--format-version", "1", "--locked", "--filter-platform", system];
    const data = JSON.parse(execFileSync("cargo", args, { cwd: root, maxBuffer: 1 << 28 }));
    const nodes = new Map(data.resolve.nodes.map((node) => [node.id, node]));
    const packages = new Map(data.packages.map((one) => [one.id, one]));
    const open = [...data.workspace_members];
    const seen = new Set(open);
    while (open.length) {
      for (const { pkg, dep_kinds } of nodes.get(open.pop()).deps) {
        if (seen.has(pkg) || !dep_kinds.some(({ kind }) => kind === null)) continue;
        seen.add(pkg);
        open.push(pkg);
        const { name, version, license, authors, repository, manifest_path } = packages.get(pkg);
        found.set(`${name} ${version}`, { license, authors, repository, folder: path.dirname(manifest_path) });
      }
    }
  }
  return found;
}

/** The interface is one bundle, so only the packages under "dependencies" and what they need count, and Svelte. */
function packages() {
  const found = new Map();
  const names = [...Object.keys(JSON.parse(read(path.join(root, "package.json"))).dependencies), "svelte"];
  for (const name of names) {
    const folder = path.join(root, "node_modules", name);
    const { version, license, author, repository, dependencies = {} } = JSON.parse(read(path.join(folder, "package.json")));
    found.set(`${name} ${version}`, { license, authors: [author?.name ?? author].filter(Boolean), repository: repository?.url, folder });
    if (name !== "svelte") names.push(...Object.keys(dependencies).filter((other) => !names.includes(other)));
  }
  return found;
}

const LICENSE = /^(licen[sc]e|copying|unlicense|notice|copyright)/i;
function texts({ license, folder }) {
  let files = readdirSync(folder, { withFileTypes: true })
    .filter((file) => file.isFile() && LICENSE.test(file.name) && !/\.(rs|toml|json|html)$/.test(file.name))
    .map((file) => file.name)
    .sort();
  // Where the choice is free, the short text of MIT is enough. A notice always stays.
  const mit = files.filter((name) => /mit/i.test(name));
  if (/\bMIT\b/.test(license) && /\bOR\b|\//.test(license) && !/\bAND\b/.test(license) && mit.length) {
    files = files.filter((name) => mit.includes(name) || /^notice/i.test(name));
  }
  return files.map((name) => read(path.join(folder, name)).trim()).filter(Boolean);
}

const groups = new Map();
const without = [];
for (const [name, one] of [...packages(), ...[...crates()].sort(([a], [b]) => a.localeCompare(b, "en"))]) {
  const found = texts(one);
  if (!found.length) {
    const authors = one.authors.map((author) => author.replace(/ *<.*>/, "")).join(", ");
    without.push([`${name} (${one.license})`, authors, one.repository].filter(Boolean).join(", "));
  }
  for (const text of found) groups.set(text, [...(groups.get(text) ?? []), `${name} (${one.license})`]);
}

const line = "-".repeat(100);
const parts = [
  `Parcel is built with the work of many people. These are the libraries in it and their licenses.\n\n${stamp}`,
  ...[...groups].map(([text, names]) => `${names.join("\n")}\n\n${text}`),
];
if (without.length)
  parts.push(`These come without a file of their own. Their authors name the license, whose text stands above:\n\n${without.join("\n")}`);
writeFileSync(target, `${parts.join(`\n\n${line}\n\n`)}\n`);
console.log(`${groups.size} texts, ${without.length} libraries without one`);
