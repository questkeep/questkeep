// Replaces the content of a questkeep.github.io checkout with a built manual. The site's own
// README.md and the Pages files (.nojekyll, CNAME) stay; committing is up to the caller.
// Usage: node scripts/docs/publish.mjs <site checkout> <built manual>
import { cpSync, existsSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";

const keep = new Set([".git", "README.md", ".nojekyll", "CNAME"]);

const [site, dist] = process.argv.slice(2);
if (!site || !dist) {
  console.error("Usage: node scripts/docs/publish.mjs <site checkout> <built manual>");
  process.exit(2);
}
if (!existsSync(path.join(dist, "index.html")) || !existsSync(path.join(site, ".git"))) {
  console.error(`Need a built manual in ${dist} and a git checkout in ${site}`);
  process.exit(1);
}

for (const entry of readdirSync(site)) {
  if (!keep.has(entry)) rmSync(path.join(site, entry), { recursive: true, force: true });
}
for (const entry of readdirSync(dist)) {
  if (keep.has(entry)) continue;
  cpSync(path.join(dist, entry), path.join(site, entry), { recursive: true });
}
writeFileSync(path.join(site, ".nojekyll"), "");
console.log(`Published ${dist} to ${site}`);
