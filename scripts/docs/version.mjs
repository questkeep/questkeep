// Prints the manual's version folder for a git ref (see versionForRef in lib.mjs), or nothing
// when an older patch release must not be published. Run in a checkout with the tags fetched.
// Usage: node scripts/docs/version.mjs <ref>
import { execFileSync } from "node:child_process";
import { versionForRef } from "./lib.mjs";

const ref = process.argv[2] ?? "";
const tags = execFileSync("git", ["tag", "--list", "v*"], { encoding: "utf8" })
  .split("\n")
  .filter(Boolean);
try {
  process.stdout.write(versionForRef(ref, tags) ?? "");
} catch (e) {
  console.error(e instanceof Error ? e.message : String(e));
  process.exit(1);
}
