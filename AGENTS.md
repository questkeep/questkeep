# AGENTS.md

Guide for humans and coding agents working on Questkeep.

## Commands

| Task | Command |
|---|---|
| Install Node, pnpm and Rust (versions in `mise.toml`) | `mise install` |
| Install JS deps | `pnpm install` |
| Run the app (dev) | `pnpm dev` (= `tauri dev`) |
| Build the app | `pnpm build` (= `tauri build`; needs the updater signing key, see `docs/RELEASING.md`) |
| **All quality gates** | `pnpm check` |
| Auto-format, then check | `pnpm fix` |
| Update the Rust lockfile (2-day min age) | `pnpm deps:rust` |
| Remove stale build output from `target/` (needs `cargo install cargo-sweep`) | `pnpm clean:stale` |
| Add a changeset (every user-visible PR) | `pnpm changeset add <major\|minor\|patch> <type> "summary" --slug <words>` (types and `--plugins`: `.changeset/README.md`) |
| Show version, pending changesets, next version | `pnpm changeset status` |
| Run the command line against a dev instance (`portable.txt` next to it: `target/debug/data`) | `cargo run -p questkeep-cli -- <args>` (or `target/debug/qk.exe`); `qk where` shows which Questkeep it reaches |
| Preview the manual with live reload (`docs/manual`) | `pnpm --filter questkeep-manual dev` |
| List installed Steam games (dev tool) | `cargo run -p questkeep-store-steam --example scan_steam` |
| Build the example store plugin (needs `rustup target add wasm32-wasip2`) | `examples/plugins/example-store/build.ps1` |
| List the programs Add game offers on this PC (dev tool) | `cargo run -p questkeep-core --example installed_programs` |
| Made-up library for manual screenshots (dev tool, see `docs/screenshots.md`) | `$env:CARGO_TARGET_DIR="target\hidden"; cargo run -p questkeep-core --example demo_library -- target\hidden\debug\data`, then `scripts/dev-hidden.ps1 -Demo` and `node scripts/demo-art.mjs target\hidden\debug\data` |
| Check executable icon extraction on real games (dev tool) | `cargo run -p questkeep-core --example exe_icons -- <out dir> <exe>...` |
| Regenerate app icons from `assets/logo.svg` | `node scripts/make-icon.mjs && pnpm tauri icon assets/icon.svg -o src-tauri/icons` (tray glyphs: run `pnpm tauri icon assets/tray-dark.svg -o target/tray-dark`, same for `tray-light`, and copy `32x32.png`/`64x64.png` to `src-tauri/icons/tray-*.png`/`tray-*@2x.png`) |

`pnpm check` runs, in order: rustfmt check, clippy (`-D warnings`), `cargo test --workspace`,
oxfmt check, oxlint (`--deny-warnings`), `tsc --noEmit`, vitest. In CI (`CI` env set) it also
fails if `ui/src/bindings` differs from what `cargo test` generated. Run it before every commit. It also runs the release-script tests (`node --test scripts/release/*.test.mjs`), the convention checks (`scripts/check-patterns.mjs`, see `docs/CONVENTIONS.md`) and checks the changesets (`pnpm changeset check`: file names and `.changeset/config.json`). The
`changeset` command is the `@questkeep/changeset` package (https://github.com/questkeep/changeset),
shared with the plugin repositories; change the tool there, not here.
Outside CI it ends with `pnpm clean:stale` (artifacts of uninstalled toolchains and anything no
build used for 7 days, in `target/`, `target/agent`, `target/hidden` and the example store); without cargo-sweep
installed that step is skipped, and its failure never fails the checks.
CI (`.github/workflows/ci.yml`) runs the same steps on Windows and Ubuntu, then builds the app.

UI-only commands run from `ui/`: `pnpm lint`, `pnpm format`, `pnpm format:check`, `pnpm test`,
`pnpm typecheck`, `pnpm build`.

### Windows notes

- Install the VS Build Tools with `winget` (command in the README); mise cannot.
- Run cargo from PowerShell or cmd, not Git Bash: Git Bash's `link` shadows MSVC's `link.exe`.
- Requires Visual Studio Build Tools with the C++ workload.
- Never invoke `python` in scripts: on stock Windows it's a Microsoft Store stub that hangs.

### Debugging and testing the running app

Set `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` before `pnpm dev`; the
page is then reachable through the Chrome DevTools protocol at `http://127.0.0.1:9222/json`
(screenshots, console, `window.__TAURI_INTERNALS__.invoke(...)`). Put an empty `portable.txt` next
to `target/debug/questkeep.exe` to use a throwaway data dir under `target/debug/data`.

**The user's own `pnpm dev` lives in `target/debug` (page server on :1420) and may be running at any
time, with a library of their own there. Never touch it:** no stopping its processes, no `target/debug`
builds for your own testing, no moving or deleting `target/debug/data`. The hidden instance below
therefore has its own build folder (`target/hidden`, via `CARGO_TARGET_DIR`), its own portable
library (`target/hidden/debug/data`), its own WebView2 profile and its own page server (:1421), so
both can run side by side. Its first build compiles everything and takes a few minutes.

**Agents testing on someone's workstation must not show windows or take focus** (the user may be
playing a fullscreen game). Use:

```powershell
scripts/dev-hidden.ps1 -Portable   # hidden window, DevTools on :9222, low priority, throwaway data
```

**Check every UI feature in the hidden app before calling it done.** After a change to the UI (a new
dialog, layout, menu, setting, page), start the hidden instance with the demo library (see
`docs/screenshots.md`: `scripts/dev-hidden.ps1 -Demo`, then `scripts/demo-art.mjs`), drive it
through the DevTools protocol with `scripts/cdp.mjs` (`ev`, `click`, `size`, `shot`), take a
screenshot of the new or changed thing and look at it: clipped or overflowing content, wrong
spacing, missing icons, wrong colors and broken keyboard paths only show in the real webview (jsdom
passes them). Fix what you see, then repeat. Stop the instance when done (only the process whose path
is under `target\hidden`; never `Stop-Process` by name or kill by pattern). Never
`click("Close")`: it also matches the window's own Close button and quits the app.

Add `-AppArgs "--show","<game id>"` (or a `questkeep://` link) to test what a link or the command
line does on a first start. Never test the hand-over to a running instance by switching on single
instance in a dev build: it hands over to the user's installed Questkeep (same identifier).

It sets `QUESTKEEP_HIDDEN=1` (debug builds only: no tray icon, the window is created invisible, unfocused and
off the taskbar), disables WebView2 background throttling so the page keeps rendering, and runs
cargo/node/the app at below-normal priority with a third of the cores as build jobs. Screenshots
via `Page.captureScreenshot` still work. Also run other heavy commands (clippy, tests, release
builds) with `(Get-Process -Id $PID).PriorityClass = "BelowNormal"; $env:CARGO_BUILD_JOBS = "6"`
first; child processes inherit the priority. Never call `SetForegroundWindow` or screen-capture
APIs (`CopyFromScreen`): they steal focus or capture the user's screen.

## Module map

```
crates/questkeep-store-api/    the store plugin interface: LibraryProvider (+ scan_categories, settings),
                               ImportedGame/PlayAction, auth/ (keyring TokenStore, AccountSession,
                               Http, AccountStatus, LoginWindow, WebSession + WebAccount for website
                               sign-ins), settings.rs (StoreSettings: options, credentials),
                               platform/ (registry, uninstall entries, appx), sqlite (foreign DBs)
crates/stores/<id>/            one crate per store (questkeep-store-<id>): steam, epic, gog, xbox,
                               ubisoft, amazon, battlenet, ea, meta, lutris, heroic (shared Heroic
                               helpers + sideloaded games); icon.svg, login/session scripts,
                               fixtures/ next to src/
crates/questkeep-stores/       the built-in store list (`builtin`); only the app depends on it
crates/questkeep-store-model/  what stores report (model.rs, settings.rs): plain serde data, also
                               compiled into WASM store plugins
crates/questkeep-plugin-sdk/   SDK for store plugins (wasm32-wasip2): Provider trait,
                               export_provider!, log/http helpers, wire.rs (the JSON call format,
                               shared with the host), wit/plugin.wit; examples/sandbox_probe.rs is
                               a test fixture
crates/questkeep-plugins/      plugin host: manifest.rs (plugin.json), install.rs (copy into
                               <data>/plugins/<id>, plugins.json), manager.rs (PluginManager:
                               load/unload/reload/watch, PluginInfo), wasm.rs (WasmProvider on
                               wasmtime: WASI mounts, host http/log, deadlines, memory cap)
examples/plugins/              example plugins, each its own cargo project (not in the workspace);
                               example-store is loaded by the plugin tests
crates/questkeep-ipc/          the pipe between the app and `qk`: data folder rule (paths.rs),
                               endpoint per data folder, Listener (= the instance lock) and
                               Client, protocol.rs (internal; only `qk --json` is a contract)
crates/questkeep-cli/          `qk`: clap grammar (cli.rs), commands.rs, text output; mcp/ (`qk mcp`:
                               MCP server on stdio, mod.rs protocol, tools.rs); talks only to the
                               running app, never opens the library
crates/questkeep-imaging/      icon decoding and scaling (core and tray popup)
crates/questkeep-tray-popup/   Windows tray popup (Win32 + Direct2D: layout, render, window, a11y);
                               own input types, no core dependency
crates/questkeep-core/src/     all app logic; sees stores only through the store API
  library.rs                   facade used by the shell (setup, settings, games, manual add, seed);
                               library/, one `impl Library` per area: sync.rs (store scans),
                               installs.rs (install/uninstall, watches, Add game options),
                               metadata.rs (artwork and metadata jobs, links), accounts.rs,
                               categories.rs (+ completion statuses), combine.rs, sessions.rs
                               (+ statistics), views.rs, backups.rs, edit.rs (Edit dialog),
                               tools.rs (tools next to Play), shortcuts.rs (desktop/Start menu
                               shortcuts, the auto setting); tests.rs
  model/                       Game, PlayAction, queries, categories, library views (grouping),
                               sync times, sorting names (ts-rs exported)
  db/                          SQLite: migrations.rs (append-only), games.rs, sessions.rs, views.rs
                               (saved views, their sections, last sync times), categories.rs
                               (n:m game categories, store imports), combine.rs (one entry for a
                               game in several stores, duplicate detection)
  providers/                   ProviderRegistry (+ ProviderInfo for the UI) and the manual provider
  launcher/                    launch + tracker threads (mod.rs), process matching (process.rs);
                               LaunchHooks/LaunchSession: what runs around a launch from Questkeep
  automation/                  the launcher's hooks: game scripts around launches, closing store
                               launchers after playing (launcher_close.rs)
  scripts/                     game scripts: saving (files in <data>/scripts), run order, running
                               (mod.rs), installed runtimes (runtimes.rs), QK_* variables
                               and {Placeholders} (variables.rs)
  notifications.rs             the notification bell's entries (notifications.json, last 100)
  live.rs                      game page data asked while it is open: players, news, trailers,
                               achievements (cached)
  manual.rs                    where "Open manual" goes (link, or a file in the install folder)
  images/                      cover/background cache (mod.rs; also the cover tiles the tray popup reads) + cover and metadata fetchers (fetcher.rs: shared helpers; fetcher/: covers.rs, metadata.rs, artwork.rs)
  game_state.rs                games.state_version: brings derived data (cover tiles) up to date in the background after start
  events.rs                    EventBus + CoreEvent
  external.rs                  questkeep:// links and --start/--show/--search: parsing, a game's links
  platform/                    executable icons, URI opening, processes, argument handling,
                               shortcut.rs (.lnk / .desktop files) (cfg-gated)
  programs/                    installed programs for Add game (Apps list + Start menu, lnk.rs
                               reads .lnk files)
  user_themes.rs               themes from the theme editor (<data>/themes/*.json), plugin export
  settings.rs, paths.rs, seed.rs, error.rs
src-tauri/src/                 thin shell: commands.rs (one wrapper per command), lib.rs (setup)
  signin.rs                    store login windows and the hidden store-session window, both
                               driven by the store's LoginWindow description
  tray.rs                      tray icon and native menu; hands the popup its data
  external.rs                  carries out link and command-line requests (and the tray's launches
                               and game pages): start, game page, search
  protocol.rs                  registers questkeep:// for the current user at start (release builds)
  game_window.rs               minimizing/hiding the window while a game runs, bringing it back,
                               system notifications while the window is in the background
  startup.rs                   start errors (message box), claiming the library's pipe (lock)
  cli_server.rs                serves the pipe for `qk`: one library call per method, as the
                               "Command line" actor; `events.watch` streams core events
  updates.rs                   update check after start, the found update, installing it
                               (debug builds: QUESTKEEP_FAKE_UPDATE=<version> pretends one exists)
ui/src/
  lib/api.ts                   the only module that calls invoke()
  lib/store.ts                 app state, composed from lib/store/: views, selection, viewUi, groups,
                               history (back/forward), notifications (toasts, bell), events
                               (core-event handling); each a createXxx(deps) with an `expose` part
  lib/extensions/              the extension host for plugins' JavaScript: host (load, reload,
                               unload), registry (what plugins added, undone per plugin), api
                               (the QuestkeepApi object), settings, declaredSettings, menus;
                               the API types are examples/plugins/questkeep-plugin.d.ts
  lib/themes.ts                theme registry (registerTheme), theme parameters as --qk-param-*
                               properties, applyAppearance (data-scheme/data-theme on <html>)
  lib/userThemes.ts            user themes: generated CSS, the catalogue of theme variables;
                               userThemeStore.ts (saved ones, registered), themeEditor.ts
                               (the editor's draft, live preview, save/delete/export)
  lib/pluginThemes.ts          themes of plugins: checks the manifest's `themes` entries, fetches
                               their CSS (relative url() rewritten to plugin files), registers
                               them per plugin revision; themeContrast.ts (the contrast check
                               the theme tests share)
  lib/*.ts                     pure helpers (gridNav, grouping: groups + virtual rows + slot
                               navigation, copies: a game's store copies, format, names, query,
                               views: drafts/filters/arranging, commandBar) + tests
  components/                  one component per file; Popover + Menu for every popup menu;
                               DetailsPanel (game page + side panel; its cards in details/),
                               EditGameDialog (its sections in editGame/), ConfirmDialog;
                               Extension* + PluginPage + settings/PluginSettings draw what
                               extensions add
  bindings/                    GENERATED by ts-rs during cargo test; never edit by hand
  theme.css                    every visual value as a --qk-* variable: the default theme's light
                               and dark palette, shades derived from the accent
  themes/                      built-in themes: <id>.css (rules on :root[data-theme="<id>"]) and
                               index.ts (definitions, parameters); literal colors allowed here
```

## Conventions

**Read `docs/CONVENTIONS.md` before writing code.** It has the rules for security, memory and
speed (outside data, plugin permissions, budgets, DB access, `innerHTML`, `unsafe`, CI), drawn from
the code review in `docs/reviews/`. In short:

- Outside data reaches system handlers (URIs, paths, command lines) only through one checked
  helper, and is never spliced into code (PowerShell, cmd, JS, SQL).
- Retry or fall back only on the error kind you mean, never on any error.
- Read only the games you need (ids, a slim list type, `countGames`), never the whole library per
  change.
- No network calls, file copies or plugin calls while holding the DB connection, a mutex or a
  `record_*` turn.
- More than one write per user action runs in one transaction.

- **Commits:** Conventional Commits (`feat(core): ...`, `fix(ui): ...`, `docs: ...`), small.
  `main` takes no direct pushes (ruleset): every change goes through a pull request, which needs
  the checks **CI passed** and **Changeset required** (a code change without a user-visible effect
  gets the `no changeset` label). Keep `main` green.
- **Rust:** no `unwrap()`/`expect()` outside tests (clippy enforces it); errors are `CoreError`
  with user-readable messages. Log with `tracing`. Core stays sync (threads, not async).
- **Ported logic:** re-implement, never copy C#. Mark files with
  `// Logic derived from Playnite (MIT), see THIRD_PARTY_NOTICES.md`. Reference sources
  (read-only): `E:\other\Playnite`, `E:\other\PlayniteExtensions`.
- **Schema changes:** append a step to `db/migrations.rs`; never edit a released step. Every
  foreign key needs an index (a test fails otherwise).
- **New store:** add a crate under `crates/stores/<id>` that implements `LibraryProvider` from
  `questkeep-store-api` (+ `cover_candidates` if possible; an account with its `LoginWindow`;
  `settings` for options or credentials) and list it in `questkeep_stores::builtin`. No core, shell,
  UI or DB changes needed: everything store-specific stays in its crate.
- **Command line and MCP:** what the user can do with the library (games, copies, categories,
  sessions, views, stores, metadata, ...) works in the app, in `qk` and in `qk mcp`. A new library
  feature, or a new option of one, adds in the same change: a method in `src-tauri/src/cli_server.rs`
  (calls the same `Library` function as the Tauri command), a `qk` command (`cli.rs`, `commands.rs`),
  an MCP tool in `crates/questkeep-cli/src/mcp/tools.rs` (`read` for read-only ones, `destroy` for
  ones that remove things; say in the description when it opens something on the user's PC, like
  play/install do), and the manual's `docs/manual/user/Command-Line-qk.md` page. App-only things
  (layout, themes, settings, windows) stay out. The pipe protocol is internal; `qk --json` output and the MCP tools
  are contracts: add fields, don't rename or remove them.
- **Command contract:** change Rust types, run `cargo test` to regenerate `ui/src/bindings`, commit
  both. Commands stay thin; logic goes into core with tests.
- **UI:** no literal colors/sizes outside `theme.css` and the built-in themes in `ui/src/themes/`
  (the one other sanctioned place); labeled buttons; keyboard paths for every
  action. **Reordering is done by drag and drop only**: a grip handle on the row, no up/down buttons
  (Alt+Up/Down on the focused row stays as the keyboard path). Pure logic goes into `lib/` with vitest tests. Tooltips: `data-tooltip="…"` on the
  element (shown by `TooltipLayer`), never the native `title` attribute.
- **Dependencies:** pnpm installs only versions at least 2 days old (`minimumReleaseAge`); Cargo
  has `min-publish-age = "2 days"`. Prefer major-only ranges in `package.json`.
- **Toolchain pins:** `mise.toml` pins exact versions; `.github/workflows/update-toolchain.yml` (calls
  `questkeep/workflows`) lists every pinned tool in its `tools` input with a version label (`lts`,
  `latest` or a prefix). **When you add or remove a tool in `mise.toml`, update that list in the same
  change**; the workflow fails when a pinned tool is missing from it.
- **Releases:** changesets in `.changeset/` + the manual Release workflow; see `docs/RELEASING.md`.
  Docs/CI-only changes need no changeset. **Before adding or editing a changeset, read
  `.changeset/README.md`** (wording rules, updating pending changesets your change makes outdated
  instead of adding a conflicting one, and when an edited changeset should move in the order).
- Record non-obvious choices in `docs/DECISIONS.md` (one or two lines of rationale) and ideas in
  `docs/ROADMAP.md`. In DECISIONS.md, add the entry at the end of the section for its topic, never at
  the end of the file (the last section is not a catch-all); start a new `##` section for a new topic.
- **Roadmap:** when a change finishes a roadmap item or a notable feature, add a short line under
  `## Done in the next release` in `docs/ROADMAP.md` (create the heading above `## Next` if it's
  missing) and drop finished items from Next/Later. Never write a version number there: the
  release workflow renames the heading to `## Done in vX.Y`.

## Manual

The manual (user manual, developer manual, plugin tutorials and references) lives in
`docs/manual` and is published to https://questkeep.github.io by `.github/workflows/docs.yml`
when a release is tagged: the site always shows the latest release (fixes in between: the
`release-docs` branch, see `docs/RELEASING.md`). Pages on `main` describe the next release. Read it
for context on how features are meant to work and how they are explained to users. It replaced the
GitHub wiki, which only points there now.

- **Keep it current.** A change that alters something the manual describes (UI labels, settings,
  shortcuts, behavior, the plugin API, `plugin.json`, theme variables, build steps) updates the
  matching pages in the same pull request. New user-visible features get documented.
- **Layout.** `user/` and `developer/` hold the pages, `images/` the screenshots. Links are
  relative to the file (`[Stores](./Stores.md#steam)`, `![…](../images/<name>.png)`); heading ids
  are made the way GitHub makes them. Every page must be in the sidebar in
  `docs/manual/.vitepress/config.mts`. In page text, write placeholders as `&lt;name&gt;` or in
  backticks: a bare `<name>` is read as an HTML tag and breaks the build.
- **Check it:** `pnpm --filter questkeep-manual build` (fails on links to missing pages), then
  `node scripts/docs/check-anchors.mjs` (links to missing anchors); `pnpm check` runs both.
  `pnpm --filter questkeep-manual dev` serves it with live reload.
- **Code in tutorials** must build and run against the current API; test it before changing it.
- **Screenshots.** Take them yourself from the hidden test instance with the demo library
  (`docs/screenshots.md`), without being asked: whenever a change alters something a manual
  screenshot shows, or adds a feature the manual describes that can be shown, add or update the
  image in the same piece of work (they usually fall out of the UI check above). Only when they show
  no personal data: no account names, real library, local paths with user names, or keys.
  Otherwise don't take them: add a placeholder `<!-- SCREENSHOT: images/<name>.png — what it must
  show -->` where the image goes and tell the user which screenshots are needed. Updating a
  screenshot that a change made outdated counts too.

## Sub-agent policy

The orchestrating agent owns architecture, the data model and migrations, concurrency (launcher,
fetcher), anything data-loss or security sensitive, cross-cutting refactors, and the final review
of all delegated work. Delegate well-specified building work with a self-contained brief: context,
exact files to touch, interfaces to respect, acceptance criteria, and what not to change. Never let
two agents edit the same files at once, and never commit delegated output without reviewing the
diff and running `pnpm check`.

### Delegation notes (what worked in v0.1)

- **Haiku: reading and summarizing reference code works well.** It produced accurate, cited notes
  on Playnite's model, Steam/Epic detection and process tracking (spot-checked; one claim about a
  missing class was correctly flagged as "not found" instead of guessed).
- **Sonnet: the Steam provider + VDF parser from a spec was right first time** (27 tests,
  realistic fixtures, sensible extra guards). Giving it the exact trait, file boundaries and the
  skip rules list was enough.
- **Sonnet: the full SolidJS UI from one detailed brief worked**, with two lessons:
  1. It could only run jsdom tests, so it never saw the real webview. The virtualized grid passed
     every test but did not scroll in the app (adapter/core version mismatch). **Always verify UI
     work in the running app** (DevTools protocol, see above) before accepting it.
  2. Tell UI agents to stop dev servers they start; a leftover Vite process confused later runs.
- **v0.2: five parallel Sonnet agents in git worktrees** (Epic, GOG, Xbox, Steam extras, UI),
  each committing to its own branch with a shared `CARGO_TARGET_DIR`, merged by hand. Only the
  `providers/mod.rs` registration lines conflicted. Again the UI passed all jsdom tests but had a
  layout bug (flex items shrinking in the details panel) that only the hidden-app screenshot
  showed.
- **Keep the orchestrator off `cargo fmt --all` while a Rust sub-agent edits files**; it rewrites
  their files under them. Format only after they finish.
- Scripted multi-line edits through `sed`/`node -e` broke twice (escaping); prefer the Edit tool
  for anything with backslashes or quotes.
