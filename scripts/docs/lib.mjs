// The versions of the manual on questkeep.github.io: which folder a git ref publishes to, the
// version list for the selector, and the root pages (redirect to the latest version, 404).

const releaseTag = /^v(\d+)\.(\d+)\.(\d+)$/;
const versionName = /^(main|v\d+\.\d+)$/;

/** Whether `name` is a folder name the manual may be published to: "main" or "vX.Y". */
export function isVersionName(name) {
  return versionName.test(name);
}

/**
 * The version folder a ref publishes to: "main" for the main branch, "vX.Y" for a release tag
 * vX.Y.Z that is the newest patch of its minor version among `tags` (an older patch, re-run
 * later, must not overwrite the newer one's pages), null for such an older patch. Throws for any
 * other ref.
 */
export function versionForRef(ref, tags) {
  const name = ref.replace(/^refs\/(heads|tags)\//, "");
  if (name === "main") return "main";
  const m = releaseTag.exec(name);
  if (!m) throw new Error(`Not main or a release tag (vX.Y.Z): ${ref}`);
  const [, major, minor, patch] = m.map(Number);
  const newer = tags.some((tag) => {
    const t = releaseTag.exec(tag);
    return t && Number(t[1]) === major && Number(t[2]) === minor && Number(t[3]) > patch;
  });
  return newer ? null : `v${major}.${minor}`;
}

function compareReleases(a, b) {
  const [, aMajor, aMinor] = /^v(\d+)\.(\d+)$/.exec(a).map(Number);
  const [, bMajor, bMinor] = /^v(\d+)\.(\d+)$/.exec(b).map(Number);
  return bMajor - aMajor || bMinor - aMinor;
}

/**
 * versions.json after publishing `name`: releases newest first, then "main"; `latest` is the
 * newest release, or null while there is none.
 */
export function addVersion(file, name) {
  if (!isVersionName(name)) throw new Error(`Not a version name: ${name}`);
  const names = new Set((file?.versions ?? []).map((v) => v.name).filter(isVersionName));
  names.add(name);
  const releases = [...names].filter((n) => n !== "main").sort(compareReleases);
  const ordered = names.has("main") ? [...releases, "main"] : releases;
  return {
    latest: releases[0] ?? null,
    versions: ordered.map((n) => ({ name: n, path: `/${n}/` })),
  };
}

/** The folder visitors of the site root land in: the latest release, else main. */
export function defaultPath(file) {
  return file.latest ? `/${file.latest}/` : "/main/";
}

/** index.html at the root: forwards to the default version. */
export function rootIndexHtml(file) {
  const target = defaultPath(file);
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Questkeep manual</title>
<meta http-equiv="refresh" content="0; url=${target}">
<link rel="canonical" href="${target}">
</head>
<body>
<p><a href="${target}">Questkeep manual</a></p>
</body>
</html>
`;
}

/**
 * 404.html at the root (GitHub Pages serves it for every missing path). A path without a version
 * ("/user/Stores") forwards to the same page of the default version, so links can leave the
 * version out; a missing page inside a version links to that version's start page.
 */
export function notFoundHtml(file) {
  const versions = JSON.stringify(file.versions.map((v) => v.name));
  const fallback = JSON.stringify(defaultPath(file));
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Page not found · Questkeep manual</title>
<script>
(function () {
  var versions = ${versions};
  var parts = location.pathname.split("/");
  if (versions.indexOf(parts[1]) === -1) {
    location.replace(${fallback} + location.pathname.slice(1) + location.search + location.hash);
    return;
  }
  document.addEventListener("DOMContentLoaded", function () {
    var link = document.getElementById("home");
    link.href = "/" + parts[1] + "/";
    link.textContent = "Go to the start page of the manual (" + parts[1] + ")";
  });
})();
</script>
</head>
<body>
<h1>Page not found</h1>
<p>This version of the manual has no such page.</p>
<p><a id="home" href=${fallback}>Go to the start page of the manual</a></p>
</body>
</html>
`;
}
