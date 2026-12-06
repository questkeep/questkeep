import assert from "node:assert/strict";
import { test } from "node:test";
import { buildLatestJson, bumpOwnCrates, updaterPlatforms } from "./lib.mjs";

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

test("bumpOwnCrates sets the version of path crates only", () => {
  const lock = [
    "# generated",
    "version = 4",
    "",
    '[[package]]',
    'name = "questkeep-plugin-sdk"',
    'version = "0.7.0"',
    'dependencies = [',
    ' "serde",',
    ']',
    "",
    '[[package]]',
    'name = "questkeep-store-model"',
    'version = "0.7.0"',
    "",
    '[[package]]',
    'name = "questkeep-elsewhere"',
    'version = "1.2.3"',
    'source = "registry+https://github.com/rust-lang/crates.io-index"',
    "",
    '[[package]]',
    'name = "serde"',
    'version = "0.7.0"',
    "",
  ].join("\n");
  const { text, changed } = bumpOwnCrates(lock, "0.8.2");
  assert.deepEqual(changed, ["questkeep-plugin-sdk", "questkeep-store-model"]);
  assert.equal(text, lock.replace('sdk"\nversion = "0.7.0"', 'sdk"\nversion = "0.8.2"').replace('model"\nversion = "0.7.0"', 'model"\nversion = "0.8.2"'));
  // Nothing to do the second time, and CRLF files keep their line endings.
  assert.deepEqual(bumpOwnCrates(text, "0.8.2").changed, []);
  const crlf = bumpOwnCrates(lock.replaceAll("\n", "\r\n"), "0.8.2").text;
  assert.ok(crlf.includes('version = "0.8.2"\r\n') && !crlf.includes('version = "0.7.0"\r\n\r\n[[package]]\r\nname = "questkeep'));
});
