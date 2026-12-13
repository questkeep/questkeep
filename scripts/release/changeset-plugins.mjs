// Changeset extension (listed in .changeset/config.json, loaded by @questkeep/changeset): the
// `plugins` header key. A changeset with `plugins: [store, theme]` is for plugin authors: it goes
// to the "For plugin authors" part of the release notes, tagged `[Store, Theme]`. See
// .changeset/README.md. Typed through the package's declarations; no runtime import, so it loads
// without the package.
// @ts-check

/** @typedef {keyof typeof PLUGIN_KINDS} PluginKind */

/** The kinds of plugins a change can be about, in the order of the tags, with their tag names. */
export const PLUGIN_KINDS = {
  store: "Store",
  extension: "Extension",
  theme: "Theme",
  all: "All plugins",
};

/**
 * Reads `[store, theme]`, `store, theme` or `store`: the kinds in PLUGIN_KINDS order, each once.
 * Throws on an empty list, an unknown kind, or `all` together with others.
 * @param {string} text
 * @returns {PluginKind[]}
 */
export function parsePluginKinds(text) {
  const items = text
    .trim()
    .replace(/^\[(.*)\]$/, "$1")
    .split(",")
    .map((item) => item.trim().replace(/^["']|["']$/g, ""))
    .filter(Boolean);
  const expected = Object.keys(PLUGIN_KINDS).join(", ");
  if (items.length === 0) throw new Error(`name one or more of ${expected}`);
  const unknown = items.find((item) => !Object.hasOwn(PLUGIN_KINDS, item));
  if (unknown !== undefined) throw new Error(`must be one or more of ${expected} (got '${unknown}')`);
  const kinds = /** @type {PluginKind[]} */ (Object.keys(PLUGIN_KINDS)).filter((kind) =>
    items.includes(kind),
  );
  if (kinds.includes("all") && kinds.length > 1) {
    throw new Error("'all' already covers every kind; name no others with it");
  }
  return kinds;
}

/** @type {import("@questkeep/changeset").ChangesetExtension<{ plugins: PluginKind[] }>} */
export default {
  attributes: {
    plugins: {
      description: "<store,extension,theme|all>",
      parse: parsePluginKinds,
      format: (kinds) => `[${kinds.join(", ")}]`,
    },
  },
  parts: [{ id: "plugins", heading: "🧩 For plugin authors" }],
  part: (changeset) => (changeset.attributes.plugins ? "plugins" : undefined),
  bullet: (text, changeset) => {
    const kinds = changeset.attributes.plugins;
    return kinds ? `[${kinds.map((kind) => PLUGIN_KINDS[kind]).join(", ")}] ${text}` : text;
  },
};
