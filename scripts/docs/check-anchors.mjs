// Checks the #anchor of every link between manual pages against the heading ids of the built
// pages (VitePress checks that linked pages exist, not their anchors).
// Usage: node scripts/docs/check-anchors.mjs [manual dir], after `vitepress build`.
import { readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";

const manual = process.argv[2] ?? "docs/manual";
const dist = path.join(manual, ".vitepress", "dist");

/** Built page ("user/Stores") → its element ids. */
const ids = new Map();
function collect(dir) {
  for (const entry of readdirSync(dir)) {
    const file = path.join(dir, entry);
    if (statSync(file).isDirectory()) collect(file);
    else if (file.endsWith(".html")) {
      const page = path.relative(dist, file).replaceAll("\\", "/").replace(/\.html$/, "");
      const html = readFileSync(file, "utf8");
      ids.set(page, new Set([...html.matchAll(/ id="([^"]+)"/g)].map((m) => m[1])));
    }
  }
}
collect(dist);

const broken = [];
function check(dir) {
  for (const entry of readdirSync(path.join(manual, dir))) {
    const rel = path.posix.join(dir, entry);
    if (statSync(path.join(manual, rel)).isDirectory()) {
      if (!entry.startsWith(".") && entry !== "public" && entry !== "images") check(rel);
      continue;
    }
    if (!entry.endsWith(".md")) continue;
    const page = rel.replace(/\.md$/, "");
    let inFence = false;
    readFileSync(path.join(manual, rel), "utf8")
      .split("\n")
      .forEach((line, i) => {
        if (/^\s*(```|~~~)/.test(line)) inFence = !inFence;
        if (inFence) return;
        for (const m of line.replace(/`[^`]*`/g, "").matchAll(/\]\(([^)\s]*?)#([^)\s]+)\)/g)) {
          if (/^[a-z]+:/i.test(m[1])) continue;
          const target = m[1]
            ? path.posix.normalize(path.posix.join(dir, m[1])).replace(/\.md$/, "")
            : page;
          if (!ids.get(target)?.has(decodeURIComponent(m[2]))) {
            broken.push(`${rel}:${i + 1}: ${m[0]}`);
          }
        }
      });
  }
}
check("");

if (broken.length > 0) {
  console.error(`Links to missing anchors:\n${broken.join("\n")}`);
  process.exit(1);
}
console.log(`Anchors OK (${ids.size} pages).`);
