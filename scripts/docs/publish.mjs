// Puts a built manual into its version folder of a questkeep.github.io checkout and updates
// versions.json, the root redirect and the 404 page. Committing is up to the caller.
// Usage: node scripts/docs/publish.mjs <site checkout> <built manual> <version>
import { cpSync, existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { addVersion, isVersionName, notFoundHtml, rootIndexHtml } from "./lib.mjs";

const [site, dist, version] = process.argv.slice(2);
if (!site || !dist || !isVersionName(version ?? "")) {
  console.error("Usage: node scripts/docs/publish.mjs <site checkout> <built manual> <main|vX.Y>");
  process.exit(2);
}
if (!existsSync(path.join(dist, "index.html"))) {
  console.error(`No built manual in ${dist}`);
  process.exit(1);
}

const target = path.join(site, version);
rmSync(target, { recursive: true, force: true });
cpSync(dist, target, { recursive: true });

const versionsPath = path.join(site, "versions.json");
const before = existsSync(versionsPath) ? JSON.parse(readFileSync(versionsPath, "utf8")) : null;
const file = addVersion(before, version);
writeFileSync(versionsPath, `${JSON.stringify(file, null, 2)}\n`);
writeFileSync(path.join(site, "index.html"), rootIndexHtml(file));
writeFileSync(path.join(site, "404.html"), notFoundHtml(file));
writeFileSync(path.join(site, ".nojekyll"), "");
console.log(`Published ${version}; latest release: ${file.latest ?? "none"}`);
