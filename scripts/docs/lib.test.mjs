import assert from "node:assert/strict";
import { test } from "node:test";
import { newestRelease, publishRefusal } from "./lib.mjs";

test("newestRelease compares versions, not text", () => {
  assert.equal(newestRelease(["v0.9.0", "v0.10.0", "v0.9.12"]), "v0.10.0");
  assert.equal(newestRelease(["v1.0.0", "v0.99.99"]), "v1.0.0");
  assert.equal(newestRelease(["v0.9.1", "v0.9.0", "nightly", "v1.0.0-rc.1"]), "v0.9.1");
  assert.equal(newestRelease([]), null);
});

test("publishRefusal: only tags older than the newest release are refused", () => {
  const tags = ["v0.9.0", "v0.9.1", "v0.10.0"];
  assert.equal(publishRefusal("refs/tags/v0.10.0", tags), null);
  assert.equal(publishRefusal("v0.10.0", tags), null);
  assert.match(publishRefusal("refs/tags/v0.9.1", tags) ?? "", /older than the newest release v0\.10\.0/);
  assert.equal(publishRefusal("refs/heads/main", tags), null);
  assert.equal(publishRefusal("docs-fix-0.10", tags), null);
  assert.equal(publishRefusal("v0.11.0", tags), null);
  assert.equal(publishRefusal("v0.9.0", []), null);
});
