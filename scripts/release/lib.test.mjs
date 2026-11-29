import assert from "node:assert/strict";
import { test } from "node:test";
import { buildLatestJson, updaterPlatforms } from "./lib.mjs";

test("updaterPlatforms and buildLatestJson", () => {
  assert.deepEqual(updaterPlatforms("Questkeep_0.2.0_x64-setup.exe"), [
    "windows-x86_64",
    "windows-x86_64-nsis",
  ]);
  assert.deepEqual(updaterPlatforms("Questkeep_0.2.0_x64_en-US.msi"), ["windows-x86_64-msi"]);
  assert.deepEqual(updaterPlatforms("Questkeep_0.2.0_amd64.AppImage"), [
    "linux-x86_64",
    "linux-x86_64-appimage",
  ]);
  assert.deepEqual(updaterPlatforms("Questkeep_0.2.0_amd64.deb"), ["linux-x86_64-deb"]);
  assert.deepEqual(updaterPlatforms("Questkeep-0.2.0-1.x86_64.rpm"), ["linux-x86_64-rpm"]);
  assert.deepEqual(updaterPlatforms("Questkeep_0.2.0_x64_portable.exe"), []);
  const json = buildLatestJson({
    version: "0.2.0",
    notes: "n",
    pubDate: "2026-01-01T00:00:00.000Z",
    repo: "o/r",
    assets: [{ platform: "windows-x86_64", file: "Q_x64-setup.exe", signature: "SIG\n" }],
  });
  assert.deepEqual(json, {
    version: "0.2.0",
    notes: "n",
    pub_date: "2026-01-01T00:00:00.000Z",
    platforms: {
      "windows-x86_64": {
        signature: "SIG",
        url: "https://github.com/o/r/releases/download/v0.2.0/Q_x64-setup.exe",
      },
    },
  });
});
