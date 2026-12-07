// Keeps the app version in step across package.json, Cargo.toml and tauri.conf.json.
//
//   node scripts/version.mjs 0.2.0           set the version everywhere
//   node scripts/version.mjs --check 0.2.0   fail unless every file says 0.2.0
import { readFileSync, writeFileSync } from "node:fs";

const files = {
  "package.json": [/("version":\s*")([^"]+)(")/],
  "src-tauri/tauri.conf.json": [/("version":\s*")([^"]+)(")/],
  "Cargo.toml": [/(\[workspace\.package\][^[]*?\nversion\s*=\s*")([^"]+)(")/],
};

const args = process.argv.slice(2);
const check = args[0] === "--check";
const version = check ? args[1] : args[0];
if (!/^\d+\.\d+\.\d+(-[\w.]+)?$/.test(version ?? "")) {
  console.error("usage: node scripts/version.mjs [--check] <major.minor.patch>");
  process.exit(2);
}

let bad = false;
for (const [file, [re]] of Object.entries(files)) {
  const text = readFileSync(file, "utf8");
  const m = re.exec(text);
  if (!m) {
    console.error(`${file}: version not found`);
    process.exit(1);
  }
  if (check) {
    if (m[2] !== version) {
      console.error(`${file} has ${m[2]}, tag says ${version}`);
      bad = true;
    }
  } else if (m[2] !== version) {
    writeFileSync(file, text.replace(re, `$1${version}$3`));
    console.log(`${file}: ${m[2]} → ${version}`);
  }
}
if (bad) process.exit(1);
if (check) console.log(`all versions are ${version}`);
