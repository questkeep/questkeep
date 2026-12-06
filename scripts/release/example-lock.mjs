#!/usr/bin/env node
// Sets the workspace crates' version in a lockfile outside the workspace (the example store's).
//
//   node scripts/release/example-lock.mjs <Cargo.lock> <X.Y.Z>
//
// Run by the release workflow after the version bump, so the lockfile is part of the release
// commit instead of being rewritten by the next build. Exits non-zero when nothing matches (a
// renamed crate must not silently leave the lockfile behind).
import fs from "node:fs";
import { bumpOwnCrates } from "./lib.mjs";

const [file, version] = process.argv.slice(2);
if (!file || !/^\d+\.\d+\.\d+/.test(version ?? "")) {
  console.error("usage: example-lock.mjs <Cargo.lock> <X.Y.Z>");
  process.exit(1);
}
const lock = fs.readFileSync(file, "utf8");
const { text, changed } = bumpOwnCrates(lock, version);
if (!/^name = "questkeep-/m.test(lock)) {
  console.error(`error: no questkeep crates in ${file}`);
  process.exit(1);
}
if (text !== lock) fs.writeFileSync(file, text);
console.log(changed.length ? `${file}: ${changed.join(", ")} -> ${version}` : `${file}: up to date`);
