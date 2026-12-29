#!/usr/bin/env node
// Source checks that no linter covers: patterns docs/CONVENTIONS.md forbids. Each rule names its
// convention; `allow` lists files where the pattern is the sanctioned use. Runs in `pnpm check`.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/**
 * `pattern` is matched per line, or across lines with `multiline` (the break is reported at the
 * line where the match starts). With `unless`, a file that matches it anywhere has no break.
 * @type {Array<{ name: string, rule: string, files: RegExp, pattern: RegExp, multiline?: boolean, unless?: RegExp, allow?: string[] }>}
 */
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
  {
    name: "resource keyed by a fresh array or object",
    rule: "rule 11: sources of createResource are primitives; a fresh array loads again each run",
    files: /^ui\/src\/.*\.(ts|tsx)$/,
    pattern: /createResource\(\s*(\([^)]*\))?\s*=>\s*(\[|\(\{)/,
    multiline: true,
  },
  {
    name: "queueMicrotask in the UI",
    rule: "rule 11: work on the updated page goes through afterUpdate (lib/afterUpdate.ts)",
    files: /^ui\/src\/(?!.*\.test\.).*\.(ts|tsx)$/,
    pattern: /\bqueueMicrotask\(/,
    allow: ["ui/src/lib/afterUpdate.ts"],
  },
  {
    name: "resource whose errors nothing handles",
    rule: "rule 11: the fetcher catches, the component reads .error, or an error view is around it",
    files: /^ui\/src\/(?!.*\.test\.).*\.(ts|tsx)$/,
    pattern: /createResource\(/,
    unless: /\.catch\(|\btry \{|\.error\b/,
    allow: [
      // Inside the "Statistics couldn't load" view (LoadBoundary in App.tsx).
      "ui/src/components/StatisticsPage.tsx",
      // Inside its dialog's error view (DialogBoundary in App.tsx).
      "ui/src/components/GroupMergeDialog.tsx",
      // Inside the Settings page's error view (LoadBoundary in App.tsx).
      "ui/src/components/settings/TraySettings.tsx",
      // logoFrame never rejects (a picture that can't be measured has no frame).
      "ui/src/components/details/GameLogo.tsx",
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
    const text = read(file);
    const lines = text.split("\n");
    for (const r of matching) {
      if (r.unless?.test(text)) continue;
      const at = r.multiline
        ? [...text.matchAll(new RegExp(r.pattern.source, "g"))].map(
            (match) => text.slice(0, match.index).split("\n").length - 1,
          )
        : lines.flatMap((line, index) => (r.pattern.test(line) ? [index] : []));
      for (const index of at) breaks.push(`${file}:${index + 1}: ${r.name} (${r.rule})`);
    }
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
