# Tutorial: your first extension

In this tutorial you build **Play Next**, an extension that keeps a short list of the games you
want to play next:

- **Add to Play Next** in a game's context menu (and for several selected games at once),
- a **title bar button** with a counter that opens a menu of the next five games,
- a **page** in the sidebar where you reorder and remove games, kept up to date live,
- two **settings** drawn by Questkeep, plus a small settings section of your own.

You need a text editor and Questkeep 0.6 or newer. Basic JavaScript helps; no build tools, no
npm, no TypeScript compiler: an extension is a plain ES module.

**What you will learn**

- the `activate(api)` entry point and the extension lifecycle,
- menus, title bar buttons, pages, settings sections, toasts,
- storing data with `api.settings`,
- reading the library and listening to app events,
- styling that follows every theme,
- type checking in plain JavaScript.

![The finished Play Next page](../images/tutorial-extension-page.png)

---

## 1. The plugin folder

Make a folder `play-next` with a `plugin.json`:

```json
{
  "id": "play-next",
  "name": "Play Next",
  "version": "0.1.0",
  "description": "A short list of the games you want to play next.",
  "author": "Your name",
  "apiVersion": 1,
  "extension": {
    "main": "main.js"
  }
}
```

`extension.main` names the ES module Questkeep imports into its window.

**Get types for free.** Download
[`questkeep-plugin.d.ts`](https://github.com/questkeep/questkeep/blob/main/examples/plugins/questkeep-plugin.d.ts)
into the same folder. It describes the whole API. Editors that understand TypeScript (VS Code,
WebStorm, …) then give you completion and error checking in plain JavaScript through JSDoc
comments, as you will see in a moment. It is not needed at run time.

## 2. Hello, Questkeep

Create `main.js`:

```js
// @ts-check
/** @typedef {import("./questkeep-plugin").QuestkeepApi} QuestkeepApi */

/** @param {QuestkeepApi} api */
export function activate(api) {
  api.ui.toast(`Hello from ${api.plugin.name}!`);
}
```

- `// @ts-check` turns on type checking for this file in your editor.
- Questkeep calls the exported `activate` once, right after importing the module, and hands it
  the `api` object. Everything an extension does goes through `api`.

Install it:

1. **Settings → Plugins → Install from folder…**, choose the `play-next` folder.
2. The install dialog says that the plugin contains an extension, which is JavaScript running
   with the app's rights. Click **Install**. A message "Hello from Play Next!" appears.
3. Turn on **Reload on change** in the plugin's row.

Now change the message in `main.js` and save. The toast appears again with the new text: on every
change, Questkeep copies the folder again, removes everything the old version registered and
calls `activate` of the new one. Keep Questkeep open next to your editor for the rest of the
tutorial.

> **Tip:** `api.log.info(…)` writes to the window's console, prefixed with the plugin id. See
> [Debugging plugins](./Debugging-Plugins.md) for how to see the console and errors.

## 3. Keeping the list

The extension needs to remember a list of game ids. `api.settings` stores JSON values per
plugin (in `<data>/plugin-data/play-next/settings.json`); they survive restarts and reloads.

Replace `main.js` with:

```js
// @ts-check
/** @typedef {import("./questkeep-plugin").QuestkeepApi} QuestkeepApi */
/** @typedef {import("./questkeep-plugin").Game} Game */

/** @param {QuestkeepApi} api */
export function activate(api) {
  /** @returns {string[]} */
  const queue = () => api.settings.get("queue", []);

  /** @param {string[]} ids */
  const saveQueue = (ids) => api.settings.set("queue", ids);

  /** @param {Game[]} games */
  async function add(games) {
    const ids = queue();
    const fresh = games.filter((game) => !ids.includes(game.id));
    await saveQueue([...ids, ...fresh.map((game) => game.id)]);
    api.ui.toast(fresh.length === 1 ? `Added ${fresh[0].name}.` : `Added ${fresh.length} games.`);
  }

  /** @param {string} id */
  async function remove(id) {
    await saveQueue(queue().filter((other) => other !== id));
  }
}
```

- `api.settings.get(key, fallback)` returns the stored value, else the fallback.
- `api.settings.set(key, value)` stores a value and returns a promise. Setting `undefined`
  removes it.

## 4. Context menu entries

Menus are extended with `api.ui.addMenuItems(location, items)`. `items` is a function that runs
**every time the menu opens**, so the entries can depend on the game the menu is for. Add this
inside `activate`:

```js
  const ICON =
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6h12M9 12h12M9 18h12"/><path d="m3 5 3 1.5L3 8zM3 11l3 1.5L3 14zM3 17l3 1.5L3 20z"/></svg>';

  api.ui.addMenuItems("game", ({ game }) => {
    if (!game) return [];
    const queued = queue().includes(game.id);
    return [
      queued
        ? { label: "Remove from Play Next", icon: ICON, onSelect: () => void remove(game.id) }
        : { label: "Add to Play Next", icon: ICON, onSelect: () => void add([game]) },
    ];
  });

  api.ui.addMenuItems("games", ({ games = [] }) => [
    { label: `Add ${games.length} games to Play Next`, icon: ICON, onSelect: () => void add(games) },
  ]);
```

Save, then right-click a game in the library: **Add to Play Next** is there. Select several games
(Ctrl+click) and right-click them for the second entry.

The menu locations are:

| Location | Menu | Context |
|---|---|---|
| `app` | The Questkeep menu in the title bar | — |
| `add` | The "+" (add game) menu | — |
| `game` | A game's context menu | `game` |
| `games` | The context menu of several selected games | `games` |
| `gameMore` | The "more" menu on a game's page | `game` |

A menu item can have `icon` (SVG markup; use `currentColor` so it follows the theme), `hint`
(small text at the end), `checked`, `disabled` and `danger`. `{ label, items: [...] }` makes a
submenu and `{ separator: true }` a line. See the [Extension API reference](./Extension-API-Reference.md#menus).

## 5. A page in the sidebar

`api.ui.addPage` adds a page, listed in the sidebar under **Plugins**. Its `render(container)`
gets an empty element to fill with plain DOM, and may return a cleanup function that runs when the
page is left.

First, a tiny helper to create elements, at the top of the file (outside `activate`):

```js
/**
 * Creates an element: h("button", { class: "btn", onclick: fn }, "Label").
 * @param {string} tag
 * @param {Record<string, unknown>} [props]
 * @param {...(Node | string)} children
 */
function h(tag, props = {}, ...children) {
  const element = document.createElement(tag);
  for (const [name, value] of Object.entries(props)) {
    if (name.startsWith("on") && typeof value === "function") {
      element.addEventListener(name.slice(2), /** @type {EventListener} */ (value));
    } else if (value !== undefined && value !== null && value !== false) {
      element.setAttribute(name, value === true ? "" : String(value));
    }
  }
  element.append(...children);
  return element;
}
```

Then, inside `activate`, a function to move a game up and the page:

```js
  /** @param {string} id */
  async function moveUp(id) {
    const ids = queue();
    const index = ids.indexOf(id);
    if (index <= 0) return;
    [ids[index - 1], ids[index]] = [ids[index], ids[index - 1]];
    await saveQueue(ids);
  }

  const page = api.ui.addPage({
    id: "list",
    title: "Play Next",
    icon: ICON,
    render(container) {
      const list = h("ol", { class: "play-next__list" });
      const empty = h(
        "p",
        { class: "muted" },
        "Nothing here yet. Right-click a game and choose “Add to Play Next”.",
      );
      container.append(h("div", { class: "play-next" }, empty, list));
      let gone = false;

      /** @param {Game} game @param {number} index */
      function row(game, index) {
        return h(
          "li",
          { class: "play-next__row" },
          h("button", { type: "button", class: "link-btn", onclick: () => api.games.open(game.id) }, game.name),
          h(
            "button",
            { type: "button", class: "btn btn--small", disabled: index === 0, onclick: () => void moveUp(game.id) },
            "Move up",
          ),
          h("button", { type: "button", class: "btn btn--small", onclick: () => void remove(game.id) }, "Remove"),
        );
      }

      async function update() {
        const found = await Promise.all(queue().map((id) => api.games.get(id)));
        if (gone) return;
        const games = /** @type {Game[]} */ (found.filter((game) => game !== undefined));
        empty.hidden = games.length > 0;
        list.replaceChildren(...games.map(row));
      }

      // Follow the list and renamed games while the page is open.
      const listeners = [
        api.settings.onChange((key) => key === "queue" && void update()),
        api.events.on("gamesChanged", () => void update()),
      ];
      void update();

      return () => {
        gone = true;
        for (const listener of listeners) listener.dispose();
      };
    },
  });
```

Things worth noticing:

- **Reading the library.** `api.games.get(id)` returns a game (or `undefined` when it is gone);
  `api.games.list()` returns every entry, hidden games and apps included. A `Game` has the
  fields you would expect (`name`, `source`, `installed`, `playtimeSeconds`, `lastPlayed`,
  `favorite`, `categories`, …); see the [reference](./Extension-API-Reference.md#games).
- **Opening a game.** `api.games.open(id)` shows the game's page. Extensions can also start
  games (`api.invoke("launch_game", { id })`), but do that only when the user clearly asked for
  it.
- **Staying current.** `api.settings.onChange` fires when a value changes (through `set` or in
  Settings), and `api.events.on` listens to the app's events: `gamesChanged` fires whenever games
  change. Both return a `Disposable`, removed again in the cleanup function.
- **The `gone` flag.** `update` is async. If the user leaves the page while it waits, it must not
  touch the removed elements.

Save, and **Play Next** appears in the sidebar under **Plugins**. It looks plain for now; styles
come in step 8.

Also add this line, so a game deleted from the library leaves the list too:

```js
  api.events.on("gameRemoved", (event) => void remove(String(event.id)));
```

## 6. A title bar button with a counter

```js
  /** @typedef {import("./questkeep-plugin").MenuItem} MenuItem */

  const button = api.ui.addTitleBarButton({
    id: "menu",
    label: "Play Next",
    icon: ICON,
    badge: () => queue().length || null,
    async onClick(anchor) {
      const games = await Promise.all(queue().slice(0, 5).map((id) => api.games.get(id)));
      /** @type {MenuItem[]} */
      const items = [];
      for (const game of games) {
        if (game) items.push({ label: game.name, onSelect: () => api.games.open(game.id) });
      }
      if (items.length > 0) items.push({ separator: true });
      items.push({ label: "Open Play Next", icon: ICON, onSelect: () => page.open() });
      api.ui.showMenu(anchor, items);
    },
  });
  api.settings.onChange(() => button.refresh());
```

(Put the `@typedef` line at the top of the file next to the others.)

- The button sits in the title bar, left of Settings. `label` is its tooltip and accessible name.
- `badge` returns a small marker (a number or short text; `null` for none). Questkeep reads it
  again after app events and whenever you call `refresh()` on the handle, here after every
  change of the list.
- `onClick` gets the button element, so `api.ui.showMenu(anchor, items)` can open a menu right
  under it. `page.open()` shows the page from step 5.

## 7. Settings

Settings that are simple values don't need any code: declare them in `plugin.json`, and Questkeep
draws them in **Settings**, on a page named after the plugin (group **Plugins** in the settings list). Extend the `extension` object:

```json
"extension": {
  "main": "main.js",
  "styles": ["style.css"],
  "settings": [
    {
      "key": "limit",
      "label": "Longest list",
      "hint": "How many games the list can hold.",
      "type": "number",
      "default": 10,
      "min": 1,
      "max": 50,
      "step": 1
    },
    {
      "key": "badge",
      "label": "Show the number of games on the title bar button",
      "type": "toggle",
      "default": true
    }
  ]
}
```

The types are `toggle`, `text`, `number`, `select` (with `options`) and `color`. Read them with
`api.settings.get`, which returns the stored value or the declared default. Use them in `add`
and in the badge:

```js
  /** @param {Game[]} games */
  async function add(games) {
    const ids = queue();
    const fresh = games.filter((game) => !ids.includes(game.id));
    const limit = api.settings.get("limit", 10);
    if (ids.length + fresh.length > limit) {
      api.ui.toast(`Play Next holds at most ${limit} games.`, "error");
      return;
    }
    await saveQueue([...ids, ...fresh.map((game) => game.id)]);
    api.ui.toast(fresh.length === 1 ? `Added ${fresh[0].name}.` : `Added ${fresh.length} games.`);
  }
```

```js
    badge: () => (api.settings.get("badge", true) ? queue().length || null : null),
```

For anything a declared setting can't express, add a section with your own UI below them. Here, a
button that clears the list:

```js
  api.ui.addSettingsSection({
    id: "clear",
    title: "Your list",
    render(container) {
      const text = h("span", { class: "muted" });
      const clear = h("button", { type: "button", class: "btn btn--danger btn--small" }, "Clear the list");
      clear.addEventListener("click", () => void saveQueue([]));
      container.append(h("div", { class: "play-next__settings" }, text, clear));

      const update = () => {
        const count = queue().length;
        text.textContent = count === 1 ? "1 game on the list." : `${count} games on the list.`;
        clear.toggleAttribute("disabled", count === 0);
      };
      update();
      const listener = api.settings.onChange(update);
      return () => listener.dispose();
    },
  });
```

![The Play Next settings](../images/tutorial-extension-settings.png)

## 8. Styles that follow every theme

Create `style.css` (it is already listed in `extension.styles` above):

```css
/* Only Questkeep's --qk-* variables: the page follows every theme. */
.play-next {
  display: flex;
  flex-direction: column;
  gap: var(--qk-space-3);
  max-width: var(--qk-settings-content-width);
}
.play-next__list {
  margin: 0;
  padding: 0;
  list-style: none;
  counter-reset: play-next;
}
.play-next__row {
  display: flex;
  align-items: center;
  gap: var(--qk-space-2);
  padding: var(--qk-space-2) var(--qk-space-3);
  border-bottom: 1px solid var(--qk-color-border);
  counter-increment: play-next;
}
.play-next__row::before {
  content: counter(play-next) ".";
  min-width: var(--qk-space-5);
  color: var(--qk-color-text-faint);
}
.play-next__row .link-btn {
  flex: 1;
  min-width: 0;
  text-align: start;
}
.play-next__settings {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--qk-space-3);
}
```

Three rules keep an extension looking at home:

1. **Use the app's classes** for controls: `btn`, `btn--primary`, `btn--small`, `btn--danger`,
   `input`, `check` (a label around a checkbox), `link-btn`, `muted`, `field__hint`, `form`.
2. **Use the `--qk-*` variables** for every color, size and spacing (`--qk-color-*`,
   `--qk-space-1` … `-6`, `--qk-radius-*`, `--qk-font-size-*`). Then the extension looks right in
   every theme, light and dark.
3. **Prefix your own class names** (`.play-next__…`): your styles share the page with the app's.

Switch themes in **Settings → Appearance** to check.

## 9. The lifecycle, and what you did not have to do

Notice what is missing: nothing in the code removes the menu entries, the button, the page, the
settings section or the event listeners when the plugin is disabled or reloaded. Questkeep tracks
everything registered through `api` and removes it by itself. The order on unload is:

1. `deactivate()`, if the module exports one,
2. the cleanup that `activate` returned, if any (a function or an object with `dispose()`),
3. everything registered through `api`.

You only clean up what you created **outside** `api`: timers (`setInterval`), listeners on
`window` or `document`, open network connections. `activate` may also be `async`.

If `activate` throws, the plugin's row in **Settings → Plugins** says "Extension failed: …" and
everything it registered so far is removed. Errors later on (in a click handler, a `render`) are
logged to the console and do not break the app.

## The finished plugin

```
play-next/
├─ plugin.json
├─ main.js
├─ style.css
└─ questkeep-plugin.d.ts   (only for your editor)
```

<details>
<summary><b>plugin.json</b></summary>

```json
{
  "id": "play-next",
  "name": "Play Next",
  "version": "0.1.0",
  "description": "A short list of the games you want to play next.",
  "author": "Your name",
  "apiVersion": 1,
  "extension": {
    "main": "main.js",
    "styles": ["style.css"],
    "settings": [
      {
        "key": "limit",
        "label": "Longest list",
        "hint": "How many games the list can hold.",
        "type": "number",
        "default": 10,
        "min": 1,
        "max": 50,
        "step": 1
      },
      {
        "key": "badge",
        "label": "Show the number of games on the title bar button",
        "type": "toggle",
        "default": true
      }
    ]
  }
}
```

</details>

<details>
<summary><b>main.js</b></summary>

```js
// @ts-check
/** @typedef {import("./questkeep-plugin").QuestkeepApi} QuestkeepApi */
/** @typedef {import("./questkeep-plugin").Game} Game */
/** @typedef {import("./questkeep-plugin").MenuItem} MenuItem */

const ICON =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6h12M9 12h12M9 18h12"/><path d="m3 5 3 1.5L3 8zM3 11l3 1.5L3 14zM3 17l3 1.5L3 20z"/></svg>';

/**
 * Creates an element: h("button", { class: "btn", onclick: fn }, "Label").
 * @param {string} tag
 * @param {Record<string, unknown>} [props]
 * @param {...(Node | string)} children
 */
function h(tag, props = {}, ...children) {
  const element = document.createElement(tag);
  for (const [name, value] of Object.entries(props)) {
    if (name.startsWith("on") && typeof value === "function") {
      element.addEventListener(name.slice(2), /** @type {EventListener} */ (value));
    } else if (value !== undefined && value !== null && value !== false) {
      element.setAttribute(name, value === true ? "" : String(value));
    }
  }
  element.append(...children);
  return element;
}

/** @param {QuestkeepApi} api */
export function activate(api) {
  // ---- The list, kept in the plugin's settings -------------------------------------------

  /** @returns {string[]} */
  const queue = () => api.settings.get("queue", []);

  /** @param {string[]} ids */
  const saveQueue = (ids) => api.settings.set("queue", ids);

  /** @param {Game[]} games */
  async function add(games) {
    const ids = queue();
    const fresh = games.filter((game) => !ids.includes(game.id));
    const limit = api.settings.get("limit", 10);
    if (ids.length + fresh.length > limit) {
      api.ui.toast(`Play Next holds at most ${limit} games.`, "error");
      return;
    }
    await saveQueue([...ids, ...fresh.map((game) => game.id)]);
    api.ui.toast(fresh.length === 1 ? `Added ${fresh[0].name}.` : `Added ${fresh.length} games.`);
  }

  /** @param {string} id */
  async function remove(id) {
    await saveQueue(queue().filter((other) => other !== id));
  }

  /** @param {string} id */
  async function moveUp(id) {
    const ids = queue();
    const index = ids.indexOf(id);
    if (index <= 0) return;
    [ids[index - 1], ids[index]] = [ids[index], ids[index - 1]];
    await saveQueue(ids);
  }

  // A game removed from the library leaves the list too.
  api.events.on("gameRemoved", (event) => void remove(String(event.id)));

  // ---- Context menus ---------------------------------------------------------------------

  api.ui.addMenuItems("game", ({ game }) => {
    if (!game) return [];
    const queued = queue().includes(game.id);
    return [
      queued
        ? { label: "Remove from Play Next", icon: ICON, onSelect: () => void remove(game.id) }
        : { label: "Add to Play Next", icon: ICON, onSelect: () => void add([game]) },
    ];
  });

  api.ui.addMenuItems("games", ({ games = [] }) => [
    { label: `Add ${games.length} games to Play Next`, icon: ICON, onSelect: () => void add(games) },
  ]);

  // ---- The page --------------------------------------------------------------------------

  const page = api.ui.addPage({
    id: "list",
    title: "Play Next",
    icon: ICON,
    render(container) {
      const list = h("ol", { class: "play-next__list" });
      const empty = h(
        "p",
        { class: "muted" },
        "Nothing here yet. Right-click a game and choose “Add to Play Next”.",
      );
      container.append(h("div", { class: "play-next" }, empty, list));
      let gone = false;

      /** @param {Game} game @param {number} index */
      function row(game, index) {
        return h(
          "li",
          { class: "play-next__row" },
          h("button", { type: "button", class: "link-btn", onclick: () => api.games.open(game.id) }, game.name),
          h(
            "button",
            { type: "button", class: "btn btn--small", disabled: index === 0, onclick: () => void moveUp(game.id) },
            "Move up",
          ),
          h("button", { type: "button", class: "btn btn--small", onclick: () => void remove(game.id) }, "Remove"),
        );
      }

      async function update() {
        const found = await Promise.all(queue().map((id) => api.games.get(id)));
        if (gone) return;
        const games = /** @type {Game[]} */ (found.filter((game) => game !== undefined));
        empty.hidden = games.length > 0;
        list.replaceChildren(...games.map(row));
      }

      // Follow the list and renamed games while the page is open.
      const listeners = [
        api.settings.onChange((key) => key === "queue" && void update()),
        api.events.on("gamesChanged", () => void update()),
      ];
      void update();

      return () => {
        gone = true;
        for (const listener of listeners) listener.dispose();
      };
    },
  });

  // ---- The title bar button --------------------------------------------------------------

  const button = api.ui.addTitleBarButton({
    id: "menu",
    label: "Play Next",
    icon: ICON,
    badge: () => (api.settings.get("badge", true) ? queue().length || null : null),
    async onClick(anchor) {
      const games = await Promise.all(queue().slice(0, 5).map((id) => api.games.get(id)));
      /** @type {MenuItem[]} */
      const items = [];
      for (const game of games) {
        if (game) items.push({ label: game.name, onSelect: () => api.games.open(game.id) });
      }
      if (items.length > 0) items.push({ separator: true });
      items.push({ label: "Open Play Next", icon: ICON, onSelect: () => page.open() });
      api.ui.showMenu(anchor, items);
    },
  });
  api.settings.onChange(() => button.refresh());

  // ---- Own UI in the settings ------------------------------------------------------------

  api.ui.addSettingsSection({
    id: "clear",
    title: "Your list",
    render(container) {
      const text = h("span", { class: "muted" });
      const clear = h("button", { type: "button", class: "btn btn--danger btn--small" }, "Clear the list");
      clear.addEventListener("click", () => void saveQueue([]));
      container.append(h("div", { class: "play-next__settings" }, text, clear));

      const update = () => {
        const count = queue().length;
        text.textContent = count === 1 ? "1 game on the list." : `${count} games on the list.`;
        clear.toggleAttribute("disabled", count === 0);
      };
      update();
      const listener = api.settings.onChange(update);
      return () => listener.dispose();
    },
  });

  api.log.info(`activated with ${queue().length} queued games`);
}
```

</details>

## Splitting code into several files

An extension can import other modules of the plugin by relative path:

```js
import { formatHours } from "./lib/format.js";
```

Every reload gives the plugin's files new URLs, so imported modules are fetched fresh too. For
files that are not modules (images, JSON), use `api.plugin.url("images/logo.png")`. You can also
use a bundler and TypeScript if you like: Questkeep only needs the final ES module.

## Where to go next

- [Extension API reference](./Extension-API-Reference.md): everything `api` offers, events, commands.
- The [`example-extension`](https://github.com/questkeep/questkeep/tree/main/examples/plugins/example-extension)
  in the repository: a dice button, a statistics page, a dialog, every setting type.
- [Your first store](./Tutorial-Store-Plugin.md): bring games from a store of your own.
