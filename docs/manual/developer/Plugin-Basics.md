# Plugin basics

> Plugins need **Questkeep 0.6 or newer**.

Everything a plugin is, how Questkeep installs and runs it, and where its data goes. Read this
once before the tutorials.

## A plugin is a folder

```
my-plugin/
├─ plugin.json      ← required: who the plugin is and what it brings
├─ icon.svg         ←   the plugin's icon in Settings → Plugins (optional)
├─ theme.css        ← a theme (optional)
├─ main.js          ← an extension (optional)
├─ style.css        ←   … and its styles (optional)
└─ provider.wasm    ← a store (optional)
```

Only `plugin.json` is required. A minimal one:

```json
{
  "id": "my-plugin",
  "name": "My Plugin",
  "version": "0.1.0",
  "apiVersion": 1
}
```

What makes it useful are three optional parts, which can be combined freely:

```json
{
  "id": "my-plugin",
  "name": "My Plugin",
  "version": "0.1.0",
  "description": "What it does, in one sentence.",
  "author": "Your name",
  "apiVersion": 1,

  "themes": [{ "id": "my-plugin-dusk", "name": "Dusk", "css": "theme.css" }],

  "extension": { "main": "main.js", "styles": ["style.css"] },

  "providers": [{ "wasm": "provider.wasm" }],
  "permissions": { "read": [], "http": [] }
}
```

All fields are in the [plugin.json reference](./Plugin-Manifest-Reference.md). Two rules matter
from the start:

- **The id** is 2 to 64 characters: lowercase letters, digits and dashes (`my-plugin`). It must
  be unique. Theme ids and store ids inside the plugin must be the plugin's id or start with it
  and a dash (`my-plugin`, `my-plugin-dusk`).
- **Paths** are relative to the plugin folder, use forward slashes and must stay inside the
  folder.

## Start from the template

The quickest start is the **plugin template**, a GitHub template repository at
[questkeep/plugin-template](https://github.com/questkeep/plugin-template). It gives you a working,
tested and releasable plugin of the kinds you choose: a **store** (Rust, compiled to WebAssembly),
an **extension** (plain JavaScript) or a **theme** (CSS).

1. On GitHub, click **Use this template** (**Create a new repository**), then clone the new
   repository. Run `mise install` in it ([mise](https://mise.jdx.dev) sets up
   Node.js 26, pnpm and, for a store, Rust with the `wasm32-wasip2` target), then `pnpm install`
   (the release tooling).
2. Run init in the clone, with the id, the display name and the kinds:

   ```sh
   pnpm run init my-cool-plugin "My Cool Plugin" --kinds store,extension
   # or: node scripts/init.mjs my-cool-plugin "My Cool Plugin" --kinds store,extension
   ```

   Leave the arguments out and it asks for them. `--kinds` takes `store`, `extension` and `theme`,
   comma separated (default `store`). `--author`, `--description` and `--repo` fill in the rest,
   `--yes` takes the defaults without asking, and `--dry-run` shows what would change first. Init
   rewrites `plugin.json`, the registry listing, the docs and the workflows, deletes the files of
   the kinds you did not choose, and then removes itself.
3. Look at what you got (`git status`), then commit and push:
   `git add -A && git commit -m "chore: initialise the plugin"`.

From there, develop it as described below: **Install from folder…** in **Settings → Plugins**, with
**Reload on change** turned on. A store needs `pnpm build` after each change to its Rust code.
The template's release workflow builds the zip and prints the registry entry; see
[Publishing plugins](./Publishing-Plugins.md).

## Installing, reloading, removing

Everything happens in **Settings → Plugins**, and nothing needs a restart:

| Action | What happens |
|---|---|
| **Install from folder…** / **Install from file…** | Questkeep shows what the plugin brings and asks. Then it **copies** the plugin to its data folder (`<data>/plugins/<id>/`), remembers where it came from, enables and loads it. Installing the same id again is an update. |
| **Browse plugins…** | Opens the plugin registry. A listed version is downloaded, checked against its hash, and installed after the same dialog. Publishing there: [Publishing plugins](./Publishing-Plugins.md#listing-in-the-registry). |
| **Reload** | Copies the plugin from its source again and restarts it. |
| **Reload on change** | Reloads by itself whenever the source folder changes (half a second after the last change; a store's `target/` build folder is ignored). This is what you want while developing. |
| **Disable** / **Enable** | Unloads the plugin but keeps its files, or loads it again. |
| **Remove** | Unloads the plugin and deletes its copy; on request also the plugin's own data. |

Because Questkeep works on a copy, you can keep your plugin's source folder anywhere (a git
repository, for example) and edit it freely. When copying a folder, Questkeep leaves out
folders whose name starts with a dot (`.git`, `.vscode`), `target` and `node_modules`. A
plugin may have at most 20,000 files and 512 MiB. Questkeep refuses to install from its own
copy in the data folder: always install from your source.

A `.zip` must have `plugin.json` at its top, or a single folder at its top that contains it.

When a plugin is unloaded:

- its **themes** disappear from Settings → Appearance (if one was chosen, the default theme shows
  until it is back; the choice is kept),
- everything its **extension** added (buttons, menu entries, pages, settings, open dialogs,
  styles) is removed,
- its **stores** are unloaded. Their games stay in the library like the games of any store that
  is not available.

## Where things are stored

`<data>` is Questkeep's data folder. **Settings → About** has a button that opens it.

| What | Where |
|---|---|
| The installed copy of the plugin | `<data>/plugins/<id>/` |
| Which plugins are installed, their source folder, enabled, reload on change | `<data>/plugins/plugins.json` |
| A store's own files (`/data` inside its sandbox), kept across updates | `<data>/plugin-data/<id>/` |
| An extension's settings | `<data>/plugin-data/<id>/settings.json` |

## Trust: what each kind may do

| | Theme | Extension | Store |
|---|---|---|---|
| Runs code | No | Yes, JavaScript in the app window | Yes, WebAssembly in a sandbox |
| Files | Its own files (fonts, images) | Its own files | `/plugin` (read-only), `/data` (its own folder) and the folders it declares |
| Network | Only its own files | Any `https:` address | Only the hosts it declares |
| App commands | — | All of them (start, change and remove games, …) | — |

**Themes** are plain CSS: they cannot run code, but they can restyle (and hide) anything.
**Extensions** are trusted code with the same rights as the app's own interface; there is no
sandbox. **Stores** are sandboxed: they cannot see the environment, open sockets or read files
they did not declare, and a call that runs too long or crashes is stopped. A store can declare
`permissions.filesystem` / `registry` (read-only access to every file or the registry, see
[Plugin manifest reference](./Plugin-Manifest-Reference.md#broad-access)); the plugin registry reviews
such plugins, and plugins installed from a folder or zip get a warning. The install dialog
shows the folders, hosts, sign-in domains and launcher programs a store asks for, and says when a
plugin contains an extension.

## The API version

`"apiVersion": 1` is the only version so far. It covers the plugin format, the extension API
(`api.apiVersion` is `1`) and the store plugin interface. Additions that do not break plugins
(new optional fields, new API functions) keep the version; check for a function before using it
if you want to support older Questkeep versions.

## Next

Pick a tutorial:

- [Your first theme](./Tutorial-Theme-Plugin.md)
- [Your first extension](./Tutorial-Extension-Plugin.md)
- [Your first store](./Tutorial-Store-Plugin.md)
