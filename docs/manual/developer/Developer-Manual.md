# Developer Manual

This part of the manual is for people who want to **extend Questkeep with plugins** or **work on
Questkeep itself**.

## Making plugins

A plugin is a folder with a `plugin.json`. It can bring three kinds of things, in any
combination:

| Kind | Written in | What it can do | Runs |
|---|---|---|---|
| **Theme** | CSS | Restyle the app: colors, sizes, fonts, even the layout. Options the user can set. | No code at all |
| **Extension** | JavaScript (no build step needed) | Add title bar buttons, menu entries, settings, pages and dialogs; read the library, react to events, call app commands. | In the app window, trusted |
| **Store** | Rust, compiled to WebAssembly | Report games from a store or launcher: installed and owned games, how to start and install them, metadata, covers, news, achievements. | Sandboxed: only the folders and web hosts it declares |

New here? Read **[Plugin basics](./Plugin-Basics.md)**, then pick a tutorial. Each one starts from an
empty folder and ends with a working plugin installed in Questkeep:

1. **[Your first theme](./Tutorial-Theme-Plugin.md)**: a theme with a light and a dark palette, an
   accent color option and a layout switch. About 20 minutes, no programming.
2. **[Your first extension](./Tutorial-Extension-Plugin.md)**: a "pick a random game" button, a menu
   entry, a page with live statistics and settings. About 45 minutes, some JavaScript.
3. **[Your first store](./Tutorial-Store-Plugin.md)**: a store plugin in Rust, from a hard-coded game
   to games read from a file, a store option, metadata and covers. About an hour.
4. **[A store for a real launcher](./Tutorial-Store-Plugin-Advanced.md)**: reading a launcher's own
   files from outside the sandbox, a web API, install/uninstall actions, categories and unit tests.

The reference pages list everything in detail:

- [plugin.json reference](./Plugin-Manifest-Reference.md)
- [Extension API reference](./Extension-API-Reference.md)
- [Store plugin API reference](./Store-Plugin-API-Reference.md)
- [Theme reference](./Theme-Reference.md): every theme variable group, parameters, files

When something does not work, see [Debugging plugins](./Debugging-Plugins.md). When it does, see
[Publishing plugins](./Publishing-Plugins.md).

### Examples in the repository

The repository has one complete example per kind in
[`examples/plugins`](https://github.com/questkeep/questkeep/tree/main/examples/plugins):

| Example | What it shows |
|---|---|
| [`example-theme`](https://github.com/questkeep/questkeep/tree/main/examples/plugins/example-theme) | "Arcade": a palette per mode, a color, a toggle and a select option, an image file, the sidebar moved to the right |
| [`example-extension`](https://github.com/questkeep/questkeep/tree/main/examples/plugins/example-extension) | Every part of the extension API in one plain JavaScript file |
| [`example-store`](https://github.com/questkeep/questkeep/tree/main/examples/plugins/example-store) | A store that reads `games.json`: scans, a store option, metadata, covers, logging |

To start your own plugin, use the [plugin template](https://github.com/questkeep/plugin-template)
rather than copying an example: it is a GitHub template that asks which kinds you need and sets up
the files, tests and release workflow for them ([Start from the template](./Plugin-Basics.md#start-from-the-template)).
For a complete real store, see [questkeep/plugin-bsmanager](https://github.com/questkeep/plugin-bsmanager).

## Working on Questkeep

- [Building from source](./Building-From-Source.md): requirements, commands, the quality gates
- [Architecture](./Architecture-Overview.md): how the crates, the shell and the UI fit together
- [Contributing](./Contributing.md): conventions, commits, changesets, tests
- [Adding a built-in store](./Adding-a-Built-in-Store.md): when a store belongs in Questkeep itself
  rather than in a plugin

The repository's own documentation goes deeper:
[`AGENTS.md`](https://github.com/questkeep/questkeep/blob/main/AGENTS.md) (commands, module
map, conventions),
[`docs/ARCHITECTURE.md`](https://github.com/questkeep/questkeep/blob/main/docs/ARCHITECTURE.md)
and [`docs/DECISIONS.md`](https://github.com/questkeep/questkeep/blob/main/docs/DECISIONS.md).
