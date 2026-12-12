#!/usr/bin/env node
// Source checks that no linter covers: patterns docs/CONVENTIONS.md forbids. Each rule names its
// convention; `allow` lists files where the pattern is the sanctioned use. Runs in `pnpm check`.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/** @type {Array<{ name: string, rule: string, files: RegExp, pattern: RegExp, allow?: string[] }>} */
export const rules = [
  {
    name: "template placeholder filled by replace",
    rule: "rule 2: fill placeholders in one pass, never by chained replace",
    files: /\.(rs|ts|tsx|mjs|js)$/,
    pattern: /\.replace(All)?\(\s*["'`]__/,
  },
  {
    name: "markup put into the page with innerHTML",
    rule: "rule 10: outside markup goes through SafeSvg (SVG) or the markdown path (DOMPurify)",
    files: /^ui\/src\/.*\.(ts|tsx)$/,
    pattern: /\b(innerHTML|outerHTML|insertAdjacentHTML)\b/,
    allow: [
      // Sanitizes plugin SVG (DOMPurify, SVG profile): the one place for outside markup.
      "ui/src/components/SafeSvg.tsx",
      // Release notes, sanitized by lib/markdown.ts.
      "ui/src/components/Markdown.tsx",
      // Icons of extensions: extension code runs with the app's rights anyway (trusted).
      "ui/src/components/ExtensionIcon.tsx",
    ],
  },
];

/** Tracked source files, without generated or vendored ones. */
function sourceFiles() {
  return execFileSync("git", ["ls-files", "-z"], { cwd: root, encoding: "utf8" })
    .split("\0")
    .filter(
      (file) =>
        file && !file.startsWith("ui/src/bindings/") && !file.startsWith("scripts/check-patterns."),
    );
}

/** Every rule break in `files` as `file:line: name (rule)`. */
export function findBreaks(files, read = (file) => readFileSync(path.join(root, file), "utf8")) {
  const breaks = [];
  for (const file of files) {
    const matching = rules.filter((r) => r.files.test(file) && !r.allow?.includes(file));
    if (matching.length === 0) continue;
    const lines = read(file).split("\n");
    lines.forEach((line, index) => {
      for (const r of matching) {
        if (r.pattern.test(line)) breaks.push(`${file}:${index + 1}: ${r.name} (${r.rule})`);
      }
    });
  }
  return breaks;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const breaks = findBreaks(sourceFiles());
  if (breaks.length > 0) {
    console.error(breaks.join("\n"));
    console.error(`\n${breaks.length} break(s) of docs/CONVENTIONS.md`);
    process.exit(1);
  }
  console.log("No breaks of the checked conventions.");
}
