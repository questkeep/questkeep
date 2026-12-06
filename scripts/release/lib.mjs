// Pure helpers of the app's release scripts. No I/O here, so everything is unit-tested (see
// lib.test.mjs). The changeset tooling itself is the @questkeep/changeset package.

/**
 * Builds the Tauri updater manifest. `assets` are `{ platform, file, signature }` where the
 * signature is the content of the file's `.sig`.
 */
export function buildLatestJson({ version, notes, pubDate, repo, assets }) {
  const platforms = {};
  for (const a of assets) {
    platforms[a.platform] = {
      signature: a.signature.trim(),
      url: `https://github.com/${repo}/releases/download/v${version}/${a.file}`,
    };
  }
  return { version, notes, pub_date: pubDate, platforms };
}

/**
 * Maps a built file name to its updater platform keys (empty if it is not an updater bundle). The
 * updater asks for `<os>-<arch>-<bundle>` first, so each package type updates with its own kind;
 * the plain `<os>-<arch>` key (NSIS, AppImage) serves versions that only ask for that one.
 */
export function updaterPlatforms(file) {
  if (/-setup\.exe$/i.test(file)) return ["windows-x86_64", "windows-x86_64-nsis"];
  if (/\.msi$/i.test(file)) return ["windows-x86_64-msi"];
  if (/\.AppImage$/i.test(file)) return ["linux-x86_64", "linux-x86_64-appimage"];
  if (/\.deb$/i.test(file)) return ["linux-x86_64-deb"];
  if (/\.rpm$/i.test(file)) return ["linux-x86_64-rpm"];
  return [];
}

/**
 * Sets the version of the workspace's own crates (`questkeep-*` packages without a `source`, so
 * path dependencies) in the text of a Cargo.lock. The example store has its own lockfile that
 * follows the app version; cargo would rewrite it at the next build otherwise. Returns the new
 * text and the names it changed.
 */
export function bumpOwnCrates(lock, version) {
  const changed = [];
  const text = lock
    .split(/(?=^\[\[package\]\]\r?$)/m)
    .map((block) => {
      const name = /^name = "(questkeep-[^"]*)"\r?$/m.exec(block)?.[1];
      if (!name || /^source = /m.test(block)) return block;
      const next = block.replace(/^(version = ")[^"]*(")/m, `$1${version}$2`);
      if (next !== block) changed.push(name);
      return next;
    })
    .join("");
  return { text, changed };
}
