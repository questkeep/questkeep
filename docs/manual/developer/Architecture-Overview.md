# Architecture

Questkeep is a [Tauri 2](https://tauri.app) app: a Rust core, a thin Tauri shell and a
[SolidJS](https://www.solidjs.com) interface in a web view. This page is the overview; the full
description with the data model, event flow and measurements is
[`docs/ARCHITECTURE.md`](https://github.com/questkeep/questkeep/blob/main/docs/ARCHITECTURE.md),
and the reasons behind choices are in
[`docs/DECISIONS.md`](https://github.com/questkeep/questkeep/blob/main/docs/DECISIONS.md).

```
 ┌────────────── ui/ (SolidJS) ───────────────┐
 │ components ─ stores ─ lib/api.ts (invoke)  │   extensions run here
 └───────────────▲───────────────┬────────────┘
       events    │               │ commands (typed, ts-rs bindings)
 ┌───────────────┴─ src-tauri ───▼────────────┐
 │ commands.rs (thin) · event forwarding      │
 │ tray · sign-in windows · updates           │
 └───────────────▲───────────────┬────────────┘
                 │ EventBus      │ Library / Launcher API
 ┌───────────────┴ questkeep-core ▼───────────┐
 │ library · db · providers · launcher ·      │
 │ images · settings · events · platform      │
 └───────────────▲────────────────────────────┘
                 │ LibraryProvider
 ┌───────────────┴────────────────────────────┐
 │ built-in stores (crates/stores/*)          │
 │ plugin stores (WASM, questkeep-plugins)    │
 └────────────────────────────────────────────┘
```

## The crates

| Crate | Role |
|---|---|
| `crates/questkeep-core` | All app logic, no Tauri or UI dependency: the library facade, SQLite database and migrations, providers registry, launcher and playtime tracking, image and metadata fetchers, settings, events, backups, statistics. Synchronous, with threads. |
| `crates/questkeep-store-api` | The interface stores implement (`LibraryProvider`), account sign-in (keyring tokens, sessions, login windows), platform helpers (registry, uninstall entries, AppX), reading other apps' SQLite databases. |
| `crates/questkeep-store-model` | What stores report: plain serde types, shared with the UI (ts-rs) and compiled into plugin stores. |
| `crates/stores/<id>` | One crate per built-in store: `steam`, `epic`, `gog`, `xbox`, `ubisoft`, `amazon`, `battlenet`, `ea`, `meta`, `lutris`, `heroic`. (Prism Launcher is a plugin: [questkeep/plugin-prism](https://github.com/questkeep/plugin-prism).) |
| `crates/questkeep-stores` | The list of built-in stores; only the app depends on it. |
| `crates/questkeep-plugins` | The plugin host: `plugin.json`, installing, loading and watching plugins, running store components in wasmtime with WASI mounts, the http and log host functions, deadlines and memory limits. |
| `crates/questkeep-plugin-sdk` | The SDK for store plugins: `Provider`, `export_provider!`, `http`, `log`, the WIT interface and the wire format. |
| `crates/questkeep-ipc` | The local pipe between the app and `qk`: which data folder a program uses, the pipe of a data folder (also the lock that keeps a second process off a library), the messages. |
| `crates/questkeep-cli` | `qk`, the command line: a thin client of the running app; it never opens the library itself. |
| `crates/questkeep-imaging` | Icon decoding and scaling. |
| `crates/questkeep-tray-popup` | The Windows tray popup: Win32 + Direct2D, with accessibility. |
| `src-tauri` | The shell: one thin wrapper per command, setup, the tray, store login windows, updates, serving plugin files (`qkplugin://`), the pipe server `qk` talks to (`cli_server.rs`). |
| `ui` | The interface. `lib/api.ts` is the only module that calls commands; `lib/store.ts` holds app state and handles core events; `lib/extensions/` is the extension host; `lib/themes.ts` the theme registry. |

## Principles

- **Core first.** Logic lives in `questkeep-core` with tests; commands stay thin.
- **Stores are plugins**, built-in or not. The core sees stores only through `LibraryProvider`.
  Adding a built-in store touches no core, shell, UI or database code.
- **One typed contract.** Rust types are exported to TypeScript with ts-rs during `cargo test`
  (`ui/src/bindings`, never edited by hand); CI fails if they are out of date.
- **Events, not polling.** The core publishes `CoreEvent`s; the shell forwards them to the web
  view, which refreshes what changed. Idle Questkeep does no work.
- **Small and fast.** The library grid is virtualized; 5,000 games start in about half a second
  and scroll at full frame rate. Closing to the tray destroys the web view, so Questkeep in the
  tray uses very little memory.
- **Never lose user data.** Re-scans update but never delete games; playtime merges as the
  maximum; schema changes are append-only migrations; backups are automatic.

## How plugins fit in

- **Store plugins** are `LibraryProvider`s like the built-in stores: `WasmProvider` in
  `questkeep-plugins` answers the cheap questions from the plugin's `describe()` and runs
  everything else in a sandboxed wasmtime instance.
- **Extensions** are loaded by the UI's extension host (`ui/src/lib/extensions`), which builds
  the `api` object on top of the app's state and commands and tracks everything a plugin
  registers, so unloading undoes it.
- **Themes** are registered in the UI's theme registry next to the built-in themes and user
  themes.

See [Plugin basics](./Plugin-Basics.md) for the author's view.
