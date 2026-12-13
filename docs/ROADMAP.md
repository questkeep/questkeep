# Roadmap

Ideas not built yet, roughly in priority order. Not a commitment.

## Done in v0.1 (first public release)

Steam, Epic, GOG and Xbox installed games; Steam owned games, Install action, imported Steam
playtime; store metadata and backgrounds (Steam, GOG); list view. Linux store support:
Heroic/Legendary (Epic, GOG) and Lutris installed games. Account sign-in for Epic and GOG (tokens
in the OS keyring): owned games, Epic playtime, covers, backgrounds and metadata. Tray icon with a
native popup, start with the system, optional GOG launch through Galaxy, signed auto-updates and
the release workflow.

## Done in v0.2

Xbox account sign-in (owned PC games, playtime); Xbox covers, backgrounds and descriptions from the
Microsoft Store catalog; Epic covers without sign-in (public catalog); Uninstall action per store;
custom title bar. Follow-ups: Legendary per-game uninstall; GOG `Uninstall\<id>_is1` installs and
uninstallers; per-game low-quality covers; Epic catalog cache on disk; GOG gamesdb covers; option
to skip Game Pass titles; Heroic Amazon (Nile) and sideloaded games; owned games
from Heroic/Lutris libraries; IGDB metadata for games without store data.

Also: GOG playtime from GOG Galaxy's local database; IGDB fills missing genres (Epic genres).

## Done in v0.3

Categories (synced from Steam collections, GOG Galaxy tags and Lutris); saved views in sidebar
sections; the title bar with Questkeep menu, Add game, Open launcher, Sync and the Ctrl+K command
bar; update check at start; combined games for titles in several stores; redesigned game details
with the Edit dialog. New stores: Amazon Games, Ubisoft Connect, Battle.net, EA app and Prism
Launcher; sign-in for Steam, Amazon, Battle.net and EA. One "Stores and accounts" list in Settings.

## Done in v0.4

Multi-select with Change all, bulk combine and the combine screen; docked, resizable details
panel; games started outside Questkeep are tracked; a richer game page (links, scores, time to
beat, achievements, news, players now); richer metadata with source priority, and/or filter
groups, more sort and group fields, completion statuses and Explore; Edit game for every field
(user values survive refreshes), launch profiles and the image picker; Home page; table columns;
first-run setup; apps vs games; backups; translations (de, fr, it, es, pt).

## Done in v0.5

Groups as a list beside the games; the Statistics page; store order; background sync every 15
minutes; installs watched until done; portable exe and rpm package; store websites and price
comparison sites in the + menu.

## Done in v0.6

Plugins: sandboxed WASM stores, JavaScript extensions and themes; appearance settings with light
and dark mode, new themes and theme parameters; the theme editor; auto categories; text filters,
"Not" and drag and drop for filters; back and forward navigation; the user and developer wiki.

Also: Amazon, Ubisoft, Battle.net and EA verified live (owned and installed games, install,
uninstall, launch, Open launcher); group combining (e.g. "Shooters" for FPS and TPS, per
grouping field); duplicates found across editions ("GOTY", "Definitive Edition") and numeral
styles ("VII" / "7"); sorting names read roman numerals and number words like Playnite; Amazon
uninstalls through the game's own remover, EA's uninstaller gets the UAC prompt it needs; Epic
installs found through the launcher's newer install records; the Battle.net sign-out notice;
uninstall and remove from the game's right-click menu work again. Add game is the Edit dialog
with a Setup section: installed programs to pick from (Apps list and Start menu) and a metadata
match from IGDB, the Steam store or the GOG catalog that later refreshes keep using; the game page
scrolls sideways instead of squeezing in narrow windows. Every change in the Edit dialog, images
and launch profiles included, waits for Save, and Add game creates nothing before it; Combine
groups… lists the grouping's combined groups to edit or split up, and Settings lists all of them and
combines groups of any grouping.

Launch automation: game scripts (pre, post and action scripts; global, filtered or per game; inline
scripts for the installed PowerShell, Bash, Command Prompt or Python with highlighting and
autocomplete, game details as variables and placeholders); closing store launchers after playing
(never, always, or only when the game started them); minimizing or hiding Questkeep while a game
runs; the notification bell with system notifications for errors in the background; the Edit
dialog asks before Escape or a click outside discard changes.

## Done in v0.7

Store plugins can do what the built-in stores do: read every file and the registry (declared,
shown at install, reviewed in the registry), read other programs' SQLite databases, keep tokens in
the keyring, sign the user in through windows locked to declared domains and declare the launcher
programs Questkeep may close. Plugins installed from a folder or zip show a warning.

Faster tray popup (about 28 ms instead of 140 ms, and no 500+ ms first open): drawn by the CPU
rasterizer instead of a GPU device per window, and fed small cover tiles made when a cover is
stored. Games from earlier versions get theirs in the background (`games.state_version`).

New store: Meta Horizon Link (the Meta Quest PC app): installed PC VR apps from its library
folders, owned ones from its local cache without a sign-in, store art, details and PC playtime.

Also: Edit game has a Time played field (a store only raises it when its total is larger, so 0 plus a sync takes the store's time back) and a Name for
metadata field (metadata and artwork searches; a trailing "(2010)" becomes the year); EA imports
play time and last played from its account, and duplicate editions are imported once; Settings
has a Tray group (tray icon choice) and the tray's Quick launch holds store launchers and picked
apps in your order, dragged into place; the popup's quick launch has 1 to 3 rows and puts entries that do not fit into a menu behind its last tile (...); Explore shows games and apps by default. Apps say Start instead of Play. The window keeps its height when it is closed and reopened.

Settings are restructured: pages grouped under App, Library and System, one page at a time (General, Appearance, Window and tray, Stores and accounts, Organizing, Artwork and metadata, Price comparison, Scripts, Plugins, Backups, Updates and about), settings in cards with switches for the ones that save at once, the content width capped, Quick launch edited in a dialog, and a search box with a dropdown of results that jumps to a page or a single setting.

Plugin browser: install and update community plugins from the registry. Questkeep checks for plugin
updates at start and every 12 hours (switch and "Check now" in Settings > Plugins), keeps the
pending updates in one notification bell entry, and the Plugin updates dialog updates one plugin or all of them
("Update all" leaves out updates that ask for new permissions).

Plugins can have an optional icon (`icon` in `plugin.json`), shown in Settings > Plugins and the install dialog.

Plugins can ask for folders you choose (`permissions.folders`, Settings > Plugins > Folders), mounted
read-only for their stores, and paths their stores return below such a folder become real paths.

Start page settings (background of the game played last, recently played, recently added,
statistics), the game's menu on start page cards, editable play sessions per game, icons in the tray
popup's More menu, and hidden games in Explore.

## Done in v0.8

- Game page: the "…" menu also has the cards' actions (categories, news, per-copy Separate and Use this store first); copies from the same store are told apart by name, folder or ID everywhere.
- Tray popup: middle-click a game to open its page; right-click (or Shift+click, the context-menu key, Shift+F10) to open its page or play it with a specific launch profile.
- Price comparison sites show their favicons in the Add game menu and Settings (refetched monthly, Refresh icons button).
- Import a backup from anywhere on disk (Settings > Backups) or restore one from the first-run setup; the current library is backed up first.
- Styled dropdowns everywhere instead of the native ones.
- Activity log: every change to the library with who did it, why and what changed (game page card and drawer, an Activity page with Library and System parts, Ctrl+Shift+A), play sessions in the timeline, size-based retention, included in backups.
- Prism Launcher moved out into the Prism Launcher plugin (questkeep/plugin-prism); a bell entry points users with Prism games to it.
- Playtime is called running time, "played" labels say "started" (Last started, Times started, …), and apps say Start instead of Play in more places.
- Add game menu in submenus (Add, Compare on, Buy from, Activate on) with your own quick-access entries on top (Settings > Window and tray > Title bar); "Activate on <store>" opens where the store redeems product keys; Steam and Epic open their store in the launcher unless set to the browser.
- Store plugins can track a game by the folder its process runs in or names on its command line (`commandLine`): Minecraft launcher plugins (Prism, Modrinth, CurseForge) record the right instance instead of any Java program. On Windows the watcher for games started outside Questkeep also matches a process's working directory, so these instances count when started from their launcher.
- IGDB: the automatic match prefers the PC game over phone and console versions; the link search shows platforms and developer; games from a store can be linked to the right IGDB game (Edit > Metadata).
- Removing a store game can keep it out of later syncs ("Don't import again when syncing" in the Remove confirmation, ticked by default); Settings > Stores and accounts lists the excluded games with Import again. Removing a combined game removes all of its store copies.
- Ctrl+K runs commands too: under the games, up to three matching commands (go to a page, view, plugin page or settings page, everything in the Questkeep menu such as Sync all or Sync › Steam, notifications, the selected game's action scripts).
- Random game: the dice in the toolbar (or "Pick a random game" in Ctrl+K) picks a game from what the open view shows, only installed ones unless unticked, with Play, Open page and Pick another (every game once before repeats).
- Start games from outside: `questkeep://start/<id>` (also `show` and `search`) and `--start <id>` (`--show`, `--search`); the game page shows the game ID with a copy menu for the ID, the start link and the start command. Start links only start installed games.
- Region, version and manual fields (Edit > Details): region is filterable, groupable and a column; "Open manual" in the game menus opens the file or link.
- Tools: programs and links next to Play on the game page (a config tool, a mod manager, a wiki), set up in Edit > Launch and started without tracking. Launch profiles can open a link.
- Desktop and Start menu shortcuts: "Create shortcut" in the game menus and "Create shortcuts" for a selection start the game through Questkeep; Settings > General can create them for newly installed games (removed again on uninstall).
- Game logos (Steam, SteamGridDB, or your own in Edit > Images) replace the title on the game page; a Trailer card plays Steam trailers and IGDB's YouTube videos after a click.
- Command line `qk` (separate binary, installed with the app and put on PATH): the library's games, playing, syncing, categories, duplicates, play sessions, metadata and views from a terminal, `--json` for scripts and agents, `qk watch` for live events, `qk mcp` as an MCP server for AI agents (stdio, MCP 2026-07-28 and the 2025 handshake, `--read-only`). It talks to the running app over a local pipe per data folder (`questkeep-ipc`) and shows as "Command line" in the activity log.
- One Questkeep per library: the pipe is also a lock, so a second copy on the same data folder (a dev build next to the installed app) says which copy has it and closes. Start errors (also a library from a newer version, with Download update) are shown in a message box instead of the app silently not opening.

## Done in v0.8.2

- Safe mode (`--safe-mode`): starts with all plugins off and the default theme and an always visible banner; offered in a message box when Questkeep was started and closed several times in a few minutes.
- Game logos that would hardly show on the page's background get a light or dark glow; one in practically the background's own color is replaced by the name.

## Done in the next release

- The manual moved from the GitHub wiki to https://questkeep.github.io (sources in `docs/manual`,
  changed through pull requests like the code), with a version per release and one for `main`.
- Writing categories to Steam and GOG Galaxy uses the store's names for synced categories; a
  Restore backup button (and `qk store restore-categories`) undoes the last write.
- Code review fixes (`docs/reviews/2026-12-10-code-review.md`): the updater key only in a main-only
  signing job, debug symbols attached to releases; a stricter plugin sandbox (folder and image host
  checks, link schemes, local-network rules, resource limits, dialogs themes cannot restyle, a
  warning when a local plugin replaces a registry one); faster edits and cover jobs on large
  libraries; a second start of a running game is refused; crash-safe backup restore; safer store
  links and sign-outs; image decoding within a memory budget; one tray popup per double click;
  links open only through one check, script placeholders stay one argument each; the library view
  updates only the games that changed; pages and dialogs that can't load show an error with Retry.

## Next

- **Verify on Linux**: Heroic Amazon (Nile) and sideloaded games, owned games from Heroic/Lutris.
- **GOG playtime without Galaxy** (Linux/Heroic): no web endpoint accepts the Galaxy token.
- **Verify live**: the Steam sign-in with a real account; Amazon uninstall through
  `Amazon Game Remover.exe`; EA uninstall with the UAC prompt; Epic games known only from the
  install helper's `*.egi` records. Check the product codes of rarer Battle.net titles (only
  `WTCG`/`Fen`/`VIPR` are mapped specially).
- **Categories follow-ups**: Heroic categories; map a single store category onto an existing
  category without merging whole categories; check `sharedconfig.vdf` tags on an older Steam
  install.
- **Emulator actions**: profiles that start a game through an emulator (with the emulation item
  below); file and link profiles and tools exist.
- **Launch splash screen**: a logo over the background while a game starts.
- **Discord Rich Presence and per-game HDR, display and audio**; HDR state is already read in
  `questkeep-system`.
- **Plugin signatures**: signature checks for plugins installed from the registry (the
  in-app plugin browser exists since v0.7).
- **Metadata provider plugins**, fitted into source priority; then PCGamingWiki and ProtonDB as
  the first providers.
- **New stores**: itch.io, Humble, Rockstar, PlayStation (as store crates or WASM plugins).
- **Controller navigation in desktop mode** (Gamepad API on top of the grid navigation), then
  **fullscreen / controller mode** (controller-first shell, on-screen keyboard, game menu and
  settings, music, power menu, fullscreen themes).
- **Emulation**: emulator definitions and custom profiles, ROM scanner (archives,
  multi-disc), DAT matching by CRC or serial, platform list. Playnite's emulator and platform
  YAML is MIT-licensed and could be reused with attribution.

## Blocked

- **Per-game Epic launcher uninstall**: no URI exists; revisit if Epic documents one.
- **Game Pass by entitlement**: the entitlement API is for publishers only (see DECISIONS).

## Later

- Plugins (stores, extensions and themes exist, see `docs/PLUGINS.md` and `docs/THEMES.md`),
  still open:
  - account sign-in and credentials for plugin stores, registry access for WASM stores, guest
    output (stdout/stderr) in the log;
  - extensions: more places to add to (game page sections, filters, columns), translations per
    plugin;
  - themes: theming the native tray popup and the window's background color at startup (both
    are drawn outside the page), `@import` of relative files in theme CSS, translated theme
    texts for plugin themes.
- Cloud sync of the library database.

---

The items from "Small gaps" to "Emulation" under Next come from a comparison with Playnite and
its add-ons ([Questkeep vs Playnite](https://claude.ai/artifact/ETqu1V4TVLWaZ5hmbNUnok), private
report, 2026-11-15), in its suggested order: value per day of work, with dependencies respected.
The report also lists every compared feature and add-on with rough effort estimates.
