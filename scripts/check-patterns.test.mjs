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
