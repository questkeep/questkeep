import assert from "node:assert/strict";
import { test } from "node:test";
import { addVersion, defaultPath, isVersionName, notFoundHtml, versionForRef } from "./lib.mjs";

test("versionForRef: main, the newest patch of a minor, older patches", () => {
  const tags = ["v0.9.0", "v0.9.1", "v0.10.0"];
  assert.equal(versionForRef("refs/heads/main", tags), "main");
  assert.equal(versionForRef("main", tags), "main");
  assert.equal(versionForRef("refs/tags/v0.10.0", tags), "v0.10");
  assert.equal(versionForRef("v0.9.1", tags), "v0.9");
  assert.equal(versionForRef("refs/tags/v0.9.0", tags), null);
  assert.throws(() => versionForRef("refs/heads/feature", tags));
  assert.throws(() => versionForRef("refs/tags/v1.0.0-rc.1", tags));
});

test("isVersionName allows main and vX.Y only", () => {
  assert.ok(isVersionName("main"));
  assert.ok(isVersionName("v0.10"));
  assert.ok(!isVersionName("v0.10.1"));
  assert.ok(!isVersionName("../x"));
  assert.ok(!isVersionName(""));
});

test("addVersion orders releases newest first, main last, and picks the latest", () => {
  let file = addVersion(null, "main");
  assert.deepEqual(file, { latest: null, versions: [{ name: "main", path: "/main/" }] });
  assert.equal(defaultPath(file), "/main/");

  file = addVersion(file, "v0.9");
  file = addVersion(file, "v0.10");
  file = addVersion(file, "v0.9");
  assert.deepEqual(
    file.versions.map((v) => v.name),
    ["v0.10", "v0.9", "main"],
  );
  assert.equal(file.latest, "v0.10");
  assert.equal(defaultPath(file), "/v0.10/");
  assert.throws(() => addVersion(file, "v0.10.1"));
});

test("notFoundHtml knows the versions and the default folder", () => {
  const html = notFoundHtml(addVersion(addVersion(null, "main"), "v0.10"));
  assert.match(html, /var versions = \["v0\.10","main"\];/);
  assert.match(html, /location\.replace\("\/v0\.10\/" \+/);
});
