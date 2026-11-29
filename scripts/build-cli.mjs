// Builds `qk` (release) and puts it where the bundle configs expect it, before `tauri build`:
//  - Windows: src-tauri/binaries/qk.exe, installed as <install>\bin\qk.exe (tauri.cli-windows.conf.json)
//  - Linux:   src-tauri/binaries/qk-<target triple>, installed as /usr/bin/qk (tauri.cli-linux.conf.json)
// Also writes the archive for portable and AppImage users (qk_<version>_windows_x64.zip or
// qk_<version>_linux_x86_64.tar.gz) into target/release/bundle/cli when --archive <version> is given.
//
//   node scripts/build-cli.mjs [--archive <version>]

import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const windows = process.platform === "win32";
const run = (cmd, args, options = {}) =>
  execFileSync(cmd, args, { cwd: root, stdio: "inherit", ...options });

const archiveAt = process.argv.indexOf("--archive");
const version = archiveAt === -1 ? null : process.argv[archiveAt + 1];
if (archiveAt !== -1 && !version) {
  console.error("--archive needs the version");
  process.exit(2);
}

run("cargo", ["build", "--release", "--locked", "-p", "questkeep-cli"]);

const targetDir = process.env.CARGO_TARGET_DIR
  ? resolve(root, process.env.CARGO_TARGET_DIR)
  : join(root, "target");
const exe = windows ? "qk.exe" : "qk";
const built = join(targetDir, "release", exe);

const host = execFileSync("rustc", ["-vV"], { cwd: root })
  .toString()
  .match(/^host: (\S+)$/m)?.[1];
if (!host) throw new Error("rustc -vV did not name the host triple");

const binaries = join(root, "src-tauri", "binaries");
mkdirSync(binaries, { recursive: true });
// Tauri's externalBin (Linux) wants the triple in the name; the Windows resource doesn't.
const bundled = join(binaries, windows ? "qk.exe" : `qk-${host}`);
copyFileSync(built, bundled);
console.log(`qk: ${bundled}`);

if (version) {
  const out = join(targetDir, "release", "bundle", "cli");
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const stage = join(out, "stage");
  mkdirSync(stage);
  for (const file of [exe, "LICENSE", "THIRD_PARTY_NOTICES.md"]) {
    copyFileSync(file === exe ? built : join(root, file), join(stage, file));
  }
  const files = [exe, "LICENSE", "THIRD_PARTY_NOTICES.md"];
  if (windows) {
    const zip = join(out, `qk_${version}_windows_x64.zip`);
    run("tar", ["-a", "-c", "-f", zip, ...files], { cwd: stage });
    console.log(`archive: ${zip}`);
  } else {
    const tgz = join(out, `qk_${version}_linux_x86_64.tar.gz`);
    run("tar", ["-czf", tgz, ...files], { cwd: stage });
    console.log(`archive: ${tgz}`);
  }
  rmSync(stage, { recursive: true, force: true });
}
