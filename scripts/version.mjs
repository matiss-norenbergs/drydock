// One version number in four files.
//   node scripts/version.mjs 0.2.0      set it
//   node scripts/version.mjs check      do the files agree?
//   node scripts/version.mjs check v0.2.0   ... and match this tag?
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

// Each pattern captures what comes before the version, then the version.
const files = {
  "package.json": /^(  "version": ")([^"]*)/m,
  "src-tauri/tauri.conf.json": /^(  "version": ")([^"]*)/m,
  "src-tauri/Cargo.toml": /^(\[package\][^[]*?^version = ")([^"]*)/m,
  "src-tauri/Cargo.lock": /^(name = "drydock"\r?\nversion = ")([^"]*)/m,
};

const root = new URL("../", import.meta.url);
const read = (file) => readFileSync(fileURLToPath(new URL(file, root)), "utf8");

function fail(message) {
  console.error(message);
  process.exit(1);
}

function versions() {
  return Object.entries(files).map(([file, pattern]) => {
    const found = read(file).match(pattern);
    if (!found) fail(`No version found in ${file}`);
    return [file, found[2]];
  });
}

const [command, tag] = process.argv.slice(2);

if (command === "check") {
  const found = versions();
  const expected = tag ? tag.replace(/^v/, "") : found[0][1];
  if (tag && !/^v\d+\.\d+\.\d+$/.test(tag)) fail(`Release tags look like v1.2.3, not ${tag}`);
  const wrong = found.filter(([, version]) => version !== expected);
  if (wrong.length > 0) {
    fail(`Expected ${expected}:\n${wrong.map(([f, v]) => `  ${f} has ${v}`).join("\n")}`);
  }
  console.log(`Version ${expected}`);
} else if (/^\d+\.\d+\.\d+$/.test(command ?? "")) {
  versions(); // Fail before writing anything.
  for (const [file, pattern] of Object.entries(files)) {
    writeFileSync(
      fileURLToPath(new URL(file, root)),
      read(file).replace(pattern, (_, before) => before + command),
    );
  }
  console.log(`Set ${command}. To release it, run the Release workflow on GitHub.`);
} else {
  fail("Usage: node scripts/version.mjs <x.y.z> | check [tag]");
}
