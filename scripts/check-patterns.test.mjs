import { test } from "node:test";
import assert from "node:assert/strict";
import { findBreaks } from "./check-patterns.mjs";

const check = (file, text) => findBreaks([file], () => text);

test("a chained placeholder replace is a break", () => {
  const breaks = check("src-tauri/src/x.rs", 'let s = SCRIPT.replace("__QUERY__", &q);\n');
  assert.equal(breaks.length, 1);
  assert.match(breaks[0], /^src-tauri\/src\/x\.rs:1: template placeholder/);
  assert.equal(check("ui/src/x.ts", "s.replaceAll('__A__', v)").length, 1);
});

test("translated text templates are not breaks", () => {
  assert.deepEqual(check("src-tauri/src/x.rs", 'texts.update.replace("{version}", v)'), []);
});

test("files of other kinds are not checked", () => {
  assert.deepEqual(check("docs/x.md", 'SCRIPT.replace("__QUERY__", q)'), []);
});

test("innerHTML outside the sanctioned components is a break", () => {
  const line = '<span innerHTML={svg()} />';
  assert.equal(check("ui/src/components/SourceIcon.tsx", line).length, 1);
  assert.equal(check("ui/src/lib/x.ts", "el.insertAdjacentHTML('beforeend', s)").length, 1);
  assert.match(check("ui/src/lib/x.ts", "el.outerHTML = s")[0], /rule 10/);
  for (const allowed of [
    "ui/src/components/SafeSvg.tsx",
    "ui/src/components/Markdown.tsx",
    "ui/src/components/ExtensionIcon.tsx",
  ]) {
    assert.deepEqual(check(allowed, line), []);
  }
  // Rust and other folders have their own rules.
  assert.deepEqual(check("src-tauri/src/websearch.rs", "document.body.innerHTML"), []);
});
