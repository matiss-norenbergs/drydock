// Fails unless the updater file offers this version to every platform.
//   node scripts/check-latest-json.mjs latest.json v0.2.0
import { readFileSync } from "node:fs";

const [file, tag] = process.argv.slice(2);
const { version, platforms = {} } = JSON.parse(readFileSync(file, "utf8"));

// The longer names are what an installed copy of that format asks for first.
const required = [
  "windows-x86_64",
  "windows-x86_64-nsis",
  "darwin-aarch64",
  "darwin-aarch64-app",
  "darwin-x86_64",
  "darwin-x86_64-app",
  "linux-x86_64",
  "linux-x86_64-appimage",
  "linux-x86_64-deb",
];
const missing = required.filter((key) => !platforms[key]?.url || !platforms[key]?.signature);
const problems = [];
if (version !== tag?.replace(/^v/, "")) problems.push(`version is ${version}, the tag is ${tag}`);
if (missing.length > 0) problems.push(`missing: ${missing.join(", ")}`);
if (problems.length > 0) {
  console.error(`latest.json is incomplete\n  ${problems.join("\n  ")}`);
  process.exit(1);
}
console.log(`latest.json offers ${version} to ${required.length} targets`);
