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

test("a resource keyed by a fresh array or object is a break, also across lines", () => {
  const key = (source) => check("ui/src/components/X.tsx", source).filter((b) => /fresh/.test(b));
  assert.equal(key("const [r] = createResource(() => [id(), v()], load).catch(f);").length, 1);
  const breaks = key("const x = 1;\nconst [r] = createResource(\n  () => ({ id: id() }),\n  load,\n);");
  assert.equal(breaks.length, 1);
  assert.match(breaks[0], /^ui\/src\/components\/X\.tsx:2: /);
  assert.deepEqual(key("createResource(() => `${id()}:${v()}`, load)"), []);
});

test("a resource whose errors nothing handles is a break unless allowed", () => {
  const unhandled = "const [r] = createResource(id, load);\nreturn r();";
  const breaks = check("ui/src/components/X.tsx", unhandled);
  assert.equal(breaks.length, 1);
  assert.match(breaks[0], /:1: resource whose errors nothing handles/);
  for (const handled of [
    "createResource(id, (i) => load(i).catch(() => null))",
    "createResource(id, async (i) => { try { return await load(i); } catch { return null; } })",
    "const [r] = createResource(id, load);\nreturn r.error ? msg : r();",
  ]) {
    assert.deepEqual(check("ui/src/components/X.tsx", handled), []);
  }
  assert.deepEqual(check("ui/src/components/StatisticsPage.tsx", unhandled), []);
  assert.deepEqual(check("ui/src/components/X.test.tsx", unhandled), []);
});

test("queueMicrotask is a break outside afterUpdate", () => {
  const line = "queueMicrotask(() => input.focus());";
  assert.match(check("ui/src/components/X.tsx", line)[0], /afterUpdate/);
  assert.deepEqual(check("ui/src/lib/afterUpdate.ts", line), []);
  assert.deepEqual(check("ui/src/components/X.test.tsx", line), []);
});
