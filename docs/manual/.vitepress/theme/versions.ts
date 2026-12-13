import { ref } from "vue";

declare const __DOCS_VERSION__: string;

/** This build's version: "main", "v0.10", or "dev" for a local build. */
export const currentVersion = __DOCS_VERSION__;

export interface DocsVersion {
  /** "v0.10" or "main". */
  name: string;
  /** Folder on the site, with slashes: "/v0.10/". */
  path: string;
}

/** versions.json at the root of questkeep.github.io, written by scripts/docs/publish.mjs. */
export interface VersionsFile {
  latest: string | null;
  versions: DocsVersion[];
}

export const versionsFile = ref<VersionsFile | null>(null);

let loading: Promise<void> | null = null;

/** Loads versions.json once; stays null where there is none (local builds). */
export function loadVersions(): Promise<void> {
  loading ??= fetch("/versions.json")
    .then((r) => (r.ok ? (r.json() as Promise<VersionsFile>) : null))
    .then((file) => {
      if (file && Array.isArray(file.versions)) versionsFile.value = file;
    })
    .catch(() => {});
  return loading;
}

/** The same page in another version: the path after this build's base, under the other folder. */
export function pathIn(target: DocsVersion, pathname: string, base: string): string {
  const rest = pathname.startsWith(base) ? pathname.slice(base.length) : "";
  return target.path + rest;
}
