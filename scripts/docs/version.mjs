// Checks that a ref may be published (see publishRefusal in lib.mjs) and prints the release its
// pages describe: the ref itself for a release tag, else the newest release tag it contains.
// Run in a checkout of the ref with the tags fetched.
// Usage: node scripts/docs/version.mjs <ref>
import { execFileSync } from "node:child_process";
import { publishRefusal } from "./lib.mjs";

const ref = process.argv[2] ?? "";
const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim();
const refusal = publishRefusal(ref, git("tag", "--list", "v*").split("\n").filter(Boolean));
if (refusal) {
  console.error(refusal);
  process.exit(1);
}
let label = "";
try {
  label = git("describe", "--tags", "--abbrev=0", "--match", "v[0-9]*.[0-9]*.[0-9]*", "HEAD");
} catch {
  // No release tag yet: the top bar shows no version.
}
process.stdout.write(label);
