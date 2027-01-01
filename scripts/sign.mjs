// Signs the files of a release, so that the apps only install what comes from here, see "Releases" in BUILD.md.
//   node scripts/sign.mjs key <file>                makes a key: the secret one goes into the file, the public one into keys.pub
//   node scripts/sign.mjs check                     whether the secret key in UPDATE_KEY belongs to one in keys.pub
//   node scripts/sign.mjs sign <version> <folder>   writes the signed SHA256SUMS.txt into the folder
import { createHash, createPrivateKey, createPublicKey, generateKeyPairSync, sign } from "node:crypto";
import { appendFileSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

// Tests name another file.
const keys = process.env.UPDATE_KEYS_FILE || fileURLToPath(new URL("../crates/parcel-core/src/features/updates/keys.pub", import.meta.url));
const LIST = "SHA256SUMS.txt";

/** The 32 bytes of a public key as base64, as keys.pub and the engine have them. */
const open = (key) => Buffer.from(createPublicKey(key).export({ format: "jwk" }).x, "base64url").toString("base64");

function fail(text) {
  console.error(text);
  process.exit(1);
}

/** The secret key from UPDATE_KEY. Stops when the apps do not know it, because they would refuse the release. */
function secret() {
  if (!process.env.UPDATE_KEY) fail("The secret UPDATE_KEY is missing. BUILD.md says how to make it.");
  let key;
  try {
    key = createPrivateKey({ key: Buffer.from(process.env.UPDATE_KEY.trim(), "base64"), format: "der", type: "pkcs8" });
  } catch {
    fail("UPDATE_KEY is not a key that `node scripts/sign.mjs key` made.");
  }
  const known = readFileSync(keys, "utf8").split(/\r?\n/);
  if (!known.includes(open(key))) fail("UPDATE_KEY does not belong to a key in keys.pub, so the apps would refuse the release.");
  return key;
}

const [what, ...rest] = process.argv.slice(2);
if (what === "key" && rest.length === 1) {
  const { privateKey } = generateKeyPairSync("ed25519");
  // Never over an older key.
  writeFileSync(rest[0], privateKey.export({ format: "der", type: "pkcs8" }).toString("base64") + "\n", { mode: 0o600, flag: "wx" });
  appendFileSync(keys, open(privateKey) + "\n");
  console.log(`The secret key is in ${path.resolve(rest[0])}. Put its text into the secret UPDATE_KEY on GitHub, and keep the file safe.`);
  console.log(`The public key is in ${keys}. Commit that file.`);
} else if (what === "check" && !rest.length) {
  secret();
} else if (what === "sign" && rest.length === 2) {
  const [version, folder] = rest;
  const key = secret();
  const files = readdirSync(folder)
    .filter((name) => name !== LIST)
    .sort();
  if (!files.length) fail(`There is no file in ${folder}.`);
  const hash = (name) =>
    createHash("sha256")
      .update(readFileSync(path.join(folder, name)))
      .digest("hex");
  const text = [`# Parcel ${version}`, ...files.map((name) => `${hash(name)}  ${name}`), ""].join("\n");
  writeFileSync(path.join(folder, LIST), `${text}# Signature: ${sign(null, Buffer.from(text), key).toString("base64")}\n`);
} else {
  fail("Usage: node scripts/sign.mjs key <file> | check | sign <version> <folder>");
}
