# Extension API reference

An extension is the JavaScript part of a plugin: an ES module named by `extension.main` in
`plugin.json`. Questkeep imports it into its window and calls `activate(api)`.

The authoritative definition of the API, with comments, is
[`questkeep-plugin.d.ts`](https://github.com/questkeep/questkeep/blob/main/examples/plugins/questkeep-plugin.d.ts).
Copy it next to your plugin for completion and type checking:

```js
// @ts-check
/** @param {import("./questkeep-plugin").QuestkeepApi} api */
export function activate(api) { … }
```

New to extensions? Start with the [tutorial](./Tutorial-Extension-Plugin.md).

**Contents:** [Module](#the-module) · [api.plugin](#apiplugin) · [api.ui](#apiui) ·
[Menus](#menus) · [Pages, dialogs, settings sections](#pages-dialogs-and-settings-sections) ·
[api.settings](#apisettings) · [Games](#games) · [Events](#events) · [api.theme](#apitheme) ·
[api.invoke](#apiinvoke) · [api.log](#apilog) · [Styling](#styling) · [Trust](#trust)

## The module

```js
export function activate(api) {
  // register everything here; may be async
  return () => { /* optional cleanup */ };
}

export function deactivate() {
  // optional
}
```

| Export | Meaning |
|---|---|
| `activate(api)` | Required. Called once after import. May be `async`; the extension counts as active when the promise resolves. May return a cleanup function or an object with `dispose()`. Throwing marks the extension as failed and removes what it registered. |
| `deactivate()` | Optional. Called before the plugin is unloaded or reloaded. |

**Unloading** (disable, remove, reload): `deactivate()`, then the cleanup `activate` returned,
then **everything registered through `api` is removed by the app**. You only clean up what you
created outside `api` (timers, listeners on `window`/`document`).

Every `api.ui.add…` and every `on…` returns a **`Disposable`** (`{ dispose() }`) to take that one
thing back earlier; keeping it is optional. Calling `dispose()` twice does nothing.

## `api.apiVersion`

`1`. Check it (or check that a function exists) before using something added later.

## `api.plugin`

| Member | Meaning |
|---|---|
| `id`, `name`, `version` | From `plugin.json`. |
| `url(path)` | The URL of a file in the plugin folder, for `<img src>`, `fetch` or `import()`. Changes with every reload, so the current file is loaded. |

```js
img.src = api.plugin.url("images/logo.png");
const data = await (await fetch(api.plugin.url("data/presets.json"))).json();
const { helper } = await import(api.plugin.url("lib/helper.js"));
```

Static `import … from "./lib/x.js"` with a relative path works too and is also fresh after every
reload.

## `api.ui`

| Function | Returns | Meaning |
|---|---|---|
| `addTitleBarButton(button)` | `Disposable & { refresh() }` | A button in the title bar, left of Settings. |
| `addMenuItems(location, items)` | `Disposable` | Entries in one of the app's menus. See [menus](#menus). |
| `addPage(page)` | `Disposable & { open() }` | A page, listed in the sidebar's main section (users can move it in Edit views). |
| `addSettingsSection(section)` | `Disposable` | Own UI in the plugin's section of Settings, below its declared settings. |
| `showDialog(dialog)` | `{ close() }` | A modal dialog. |
| `mountSelect(container, options)` | `Disposable & { update(options) }` | The app's own dropdown (not a native &lt;select&gt;) inside `container`: `{ value, options: [{ value, label }], onChange, placeholder?, ariaLabel?, disabled?, class? }`. `update` changes the given fields. |
| `showPopover(anchor, render)` | `{ close() }` | A popover with your own content under an element: `render(container, close)` fills it. A click outside or Escape closes it; one is open at a time. |
| `mountGameIcon(container, game)` | `Disposable` | The game's small icon, or its initials on a colored square. |
| `mountCover(container, game)` | `Disposable` | The game's cover as the app draws it, with the placeholder when there is none. Give `container` a size. |
| `showMenu(anchor, items)` | — | A popup menu under an element, or at `{ x, y }` in the window. |
| `toast(message, kind?)` | — | A short message in the corner; `kind` is `"info"` (default) or `"error"`. |
| `addStyles(css)` | `Disposable` | CSS text added to the page. (Files belong in `extension.styles`.) |

### Title bar button

```js
const button = api.ui.addTitleBarButton({
  id: "inbox",                 // unique within the plugin
  label: "Inbox",              // tooltip and accessible name
  icon: svgMarkup,             // SVG markup, drawn with currentColor
  onClick: (anchor) => api.ui.showMenu(anchor, [{ label: "Mark all read", onSelect: markRead }]),
  badge: () => unread || null, // optional: a count or short text; null/""/undefined for none
});
button.refresh(); // read the badge again now
```

The badge is read again after every app event and on `refresh()`.

## Menus

```js
api.ui.addMenuItems("game", ({ game }) => [
  { label: "Copy name", icon: svgMarkup, onSelect: () => navigator.clipboard.writeText(game.name) },
  { label: "More", items: [{ label: "Hidden?", checked: game.hidden, onSelect: toggle }] },
  { separator: true },
  { label: "Forget", danger: true, disabled: !game.installed, onSelect: forget },
]);
```

The function runs **every time the menu opens**; return `[]` to add nothing.

| Location | Menu | Context |
|---|---|---|
| `app` | The Questkeep menu in the title bar (above Settings and Exit) | — |
| `add` | The "+" (add game) menu | — |
| `game` | The context menu of one game | `game` (and `games` with that one game) |
| `games` | The context menu of several selected games | `games` |
| `gameMore` | The "more" menu on a game's page and in the details panel | `game` |

A menu item is one of:

| Shape | Fields |
|---|---|
| Action | `label`, `onSelect()`, optional `icon` (SVG markup), `hint` (small text at the end), `danger`, `disabled`, `checked` (`true` draws a check mark, `false` an empty check column) |
| Submenu | `label`, `items`, optional `icon` |
| Separator | `{ separator: true }` |

## Pages, dialogs and settings sections

All three draw own UI through a `render` function. It gets an empty element to fill with plain
DOM (or any library the plugin ships) and may return a cleanup function, called when the element
goes away.

```js
const page = api.ui.addPage({
  id: "facts",                 // unique within the plugin
  title: "Library facts",
  icon: svgMarkup,             // optional, for the sidebar
  render(container) {
    container.textContent = "…";
    return () => { /* the page was left: stop timers, remove listeners */ };
  },
});
page.open();

const dialog = api.ui.showDialog({
  title: "Pick one",
  width: "small",              // "small" | "medium" (default) | "large"
  render(container, close) { /* draw; call close() when done */ },
});
dialog.close();

api.ui.addSettingsSection({
  id: "preview",
  title: "Preview",
  render(container) { /* own UI in Settings */ },
});
```

A page stays open across a hot reload and is drawn again by the new version. Dialogs close with
Escape, their close button and a click beside them.

## `api.settings`

The plugin's own settings, saved by the app in `<data>/plugin-data/<id>/settings.json`. Settings
declared in `plugin.json` get a control in Settings and a default; any other key can be stored
too (any JSON value).

| Function | Meaning |
|---|---|
| `get(key, fallback?)` | The stored value, else the declared default, else `fallback`. |
| `all()` | Every declared default overlaid with every stored value. |
| `set(key, value)` | Stores a value (a promise). `undefined` removes it, bringing back the default. |
| `onChange((key, value) => …)` | Called after a value changed, by `set` or by the user in Settings. Returns a `Disposable`. |

Keep state that should survive a reload or restart here.

## Games

| Function | Meaning |
|---|---|
| `api.games.list()` | Promise of every library entry (games and apps, hidden ones too), sorted by name. |
| `api.games.get(id)` | Promise of one entry, or `undefined`. A whole game. |
| `api.games.selected()` | The games selected in the open library view (empty when none). List entries, see below. |
| `api.games.onSelectionChange((games) => …)` | Called when the selection changes, with list entries. Returns a `Disposable`. |

`games.list()` and `games.get()` give whole games. `selected()`, the selection changes and the
`game` and `games` menu contexts give the library's **list entries**: the same fields, without the
long ones that only the game page shows (`description`, notes, links, field sources, `extra`, the
play action and launch detection). Ask `api.games.get(id)` when you need one of those. The
`gameMore` menu gets whole games.
| `api.games.open(id)` | Shows the game's page. |

The most useful fields of a `Game`:

| Field | Type | Meaning |
|---|---|---|
| `id` | string | Questkeep's id of the library entry |
| `name` | string | |
| `source` | string | The store: `steam`, `gog`, `manual`, a plugin store id, … |
| `sourceGameId` | string \| null | The store's own id of the game |
| `kind` | `"game"` \| `"app"` | |
| `installed`, `installDir` | boolean, string \| null | |
| `playtimeSeconds`, `playCount` | number | |
| `lastPlayed`, `dateAdded` | ISO 8601 string (\| null) | |
| `favorite`, `hidden` | boolean | |
| `description`, `releaseDate` | string \| null | |
| `developers`, `publishers`, `genres`, `tags` | string[] | |
| `categories` | string[] | Category ids |
| `completionStatus` | string \| null | Completion status id |
| `copies` | object[] | One per store copy when a game is combined across stores (at least one) |

Every other field the app knows is there too (see `ui/src/bindings/Game.ts` in the repository),
but only the ones above are part of the stable API.

## Events

```js
api.events.on("gamesChanged", ({ ids }) => refresh(ids));
api.events.on("*", (event) => api.log.debug(event.type, event));
```

`on(type, listener)` returns a `Disposable`. `"*"` listens to every event.

| Event | Fields | When |
|---|---|---|
| `gamesChanged` | `ids` | Games were added or changed (also by a sync, metadata, covers) |
| `gamesRemoved` | `ids` | Games were removed from the library: once for each removal, with the ids of all of them |
| `imagesChanged` | `ids` | The cover, background, logo or icon of these games changed (sent together with `gamesChanged`) |
| `gameRemoved` | `id` | A game was removed from the library. Still comes once per game, after `gamesRemoved` |
| `categoriesChanged` | | Categories were added, renamed, merged or deleted |
| `pluginsChanged` | | A plugin was installed, reloaded, enabled, disabled or removed |
| `scansQueued`, `scanStarted` | | Syncs were queued / one started |
| `libraryScanned` | `provider`, `summary` | A store finished syncing |
| `scanFailed` | | A store's sync failed |
| `gameStarted` | `id` | A game was started |
| `gameStopped` | `id`, `sessionSeconds` | A game stopped; the session's length |
| `installFinished` | `id` | An install started from Questkeep finished |
| `gameError` | | Starting or tracking a game failed |
| `backgroundWork` | | Background downloads (covers, metadata) progressed |
| `backupProgress`, `backupFinished` | | A backup progressed or finished |
| `siteIconsChanged` | | Icons of price comparison sites arrived or changed (read them with `api.invoke("price_site_icons")`) |

## `api.theme`

For UI that can't follow the `--qk-*` variables alone, such as a `<canvas>`:

| Function | Meaning |
|---|---|
| `scheme()` | `"light"` or `"dark"` |
| `onChange(() => …)` | Called when the scheme or the theme changes. Returns a `Disposable`. |

Read colors with `getComputedStyle(document.documentElement).getPropertyValue("--qk-color-accent")`.

## `api.invoke`

```js
await api.invoke("update_game", { id, update: { favorite: true } });
const providers = await api.invoke("list_providers");
```

Calls any command of the app, the same ones Questkeep's own interface uses. Arguments are written
in camelCase (`{ providerId }`). Rejects with a readable message. The commands are listed in
[`src-tauri/src/commands.rs`](https://github.com/questkeep/questkeep/blob/main/src-tauri/src/commands.rs)
and their payload types in `ui/src/bindings`. Commands are **not** a stable interface the way
`api` is; prefer `api` where it covers what you need.

Changes made through `api.invoke` are recorded in the user's [Activity](../user/Activity.md) log under
your plugin's name ("Example Extension plugin edited Skyward Kingdoms"), not as the user's own.
The user can filter the log to your plugin with the **Activity** button on its row in
Settings → Plugins. (`fetch` of an extension is not listed there; only store plugins' web
requests are.)

Some useful ones:

| Command | Arguments | Does |
|---|---|---|
| `list_providers` | — | The stores with their names, icons and capabilities |
| `update_game` | `id`, `update` | Changes a game (`favorite`, `hidden`, `name`, …) |
| `scan_library` | `providerId` | Syncs one store |
| `refresh_metadata` | `id` | Fetches a game's metadata again |
| `launch_game` | `id` | Starts a game — only on the user's explicit request |
| `statistics` | — | The numbers behind the statistics page |

## `api.log`

`debug`, `info`, `warn`, `error`: like `console.*`, prefixed with the plugin id. See
[Debugging plugins](./Debugging-Plugins.md) for where it shows.

## `fetch`

`fetch` reaches the plugin's own files (`api.plugin.url(…)`) and the app itself. It can't fetch remote addresses: the window's `connect-src` allows only `'self'`, `ipc:` and `qkplugin:`, so a request to a web address is blocked. An extension that needs data from the web uses a [store plugin](./Plugin-Basics.md) with declared hosts and gets what it needs from there.

## Styling

Use the app's classes and variables, and an extension looks right in every theme:

- **Classes:** `btn`, `btn--primary`, `btn--small`, `btn--danger`, `input`, `check` (a label
  around a checkbox), `muted`, `field__hint`, `form`, `link-btn`, `selectable` (text that can be
  selected).
- **Variables:** `--qk-color-*` (surfaces, borders, text, accent, danger, …), `--qk-space-1` …
  `-6`, `--qk-radius-*`, `--qk-font-size-*`. See the [Theme reference](./Theme-Reference.md).
- **Prefix your own class names** (`.my-plugin__thing`); style sheets share the page with the app.
- **Icons** are SVG markup; use `currentColor` so they follow the text color.

The app's own markup and class names (beyond the classes above) are not a stable interface.

## Trust

Extensions are **trusted code**: they run in the app's window with everything its interface can
do, including every command (starting and removing games) and the page's DOM. There is no sandbox
as for stores. The install dialog says so, and users should only install extensions they would run
as a program.
