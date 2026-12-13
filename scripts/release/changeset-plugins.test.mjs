import assert from "node:assert/strict";
import { test } from "node:test";
import extension, { parsePluginKinds } from "./changeset-plugins.mjs";

test("parsePluginKinds reads lists in tag order, each kind once", () => {
  assert.deepEqual(parsePluginKinds("[theme, store, theme]"), ["store", "theme"]);
  assert.deepEqual(parsePluginKinds("extension"), ["extension"]);
  assert.deepEqual(parsePluginKinds(" store , 'theme' "), ["store", "theme"]);
  assert.deepEqual(parsePluginKinds("[all]"), ["all"]);
});

test("parsePluginKinds refuses empty lists, unknown kinds and all with others", () => {
  assert.throws(() => parsePluginKinds("[]"), /name one or more of store, extension, theme, all/);
  assert.throws(() => parsePluginKinds("[store, game]"), /got 'game'/);
  assert.throws(() => parsePluginKinds("all, store"), /'all' already covers every kind/);
});

test("the extension puts plugin changes in their part, tagged", () => {
  const { plugins } = extension.attributes;
  assert.equal(plugins.format(plugins.parse("theme,store")), "[store, theme]");
  const forPlugins = { bump: "minor", type: "feat", attributes: { plugins: ["store", "theme"] } };
  const forUsers = { bump: "minor", type: "feat", attributes: {} };
  assert.equal(extension.part(forPlugins), "plugins");
  assert.equal(extension.part(forUsers), undefined);
  assert.deepEqual(
    extension.parts.map((p) => p.id),
    ["plugins"],
  );
  assert.equal(extension.bullet("Plugins can …", forPlugins), "[Store, Theme] Plugins can …");
  assert.equal(extension.bullet("Players can …", forUsers), "Players can …");
  const all = { ...forPlugins, attributes: { plugins: ["all"] } };
  assert.equal(extension.bullet("x", all), "[All plugins] x");
});
