# Store plugin API reference

A store plugin is a Rust crate built for `wasm32-wasip2` with
[`questkeep-plugin-sdk`](https://github.com/questkeep/questkeep/tree/main/crates/questkeep-plugin-sdk).
It implements the `Provider` trait for a `Default` type and exports it with `export_provider!`.

New to store plugins? Start with the [tutorial](./Tutorial-Store-Plugin.md).

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
questkeep-plugin-sdk = { git = "https://github.com/questkeep/questkeep", tag = "v0.6.0" }
```

```rust
use questkeep_plugin_sdk::model::ImportedGame;
use questkeep_plugin_sdk::{Provider, ProviderError, export_provider};

#[derive(Default)]
struct MyStore;

impl Provider for MyStore {
    fn id(&self) -> String { "my-store".into() }
    fn name(&self) -> String { "My Store".into() }
    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> { Ok(vec![]) }
}

export_provider!(MyStore);
```

**Contents:** [The SDK](#the-sdk) · [Provider methods](#the-provider-trait) ·
[Model types](#model-types) · [Errors](#providererror) · [http](#http) · [log](#log) ·
[The sandbox](#the-sandbox) · [Wire format](#wire-format)

## The SDK

| Item | Meaning |
|---|---|
| `Provider` | The trait a store implements. |
| `export_provider!(Type)` | Exports `Type` as the plugin's store. One value is created with `Default` when the plugin loads and lives until it unloads. On non-wasm targets it only type-checks, so the crate builds and tests natively. |
| `ProviderError` | Errors with messages shown to users. |
| `model` | `ImportedGame`, `PlayAction`, `GameMetadata`, … |
| `settings` | `StoreSettings`, `StoreOption` |
| `ImageCandidate` | Where an image can be found. |
| `http` | Web requests through the app. |
| `log` | Lines in Questkeep's log. |

## The `Provider` trait

All methods take `&self`. Keep state that changes (what `configure` hands you) in a `Cell` or
`RefCell`.

### Identity and capabilities

These are asked once when the plugin loads and again after every `configure`; Questkeep remembers
the answers. The id, name and icon are fixed while the plugin is loaded.

| Method | Default | Meaning |
|---|---|---|
| `id() -> String` | **required** | Stored with every game. The plugin's id or starting with `<plugin id>-`. Never change it once released. |
| `name() -> String` | **required** | E.g. `My Store`. |
| `icon_svg() -> String` | empty | The store's logo: a complete monochrome `<svg>` drawn with `currentColor`. Plain SVG only (no scripts or event handlers), otherwise a generic icon is shown. |
| `can_scan() -> bool` | `true` | Whether `scan_installed` is meaningful. |
| `can_scan_owned() -> bool` | `false` | Whether `scan_owned` is implemented. |
| `can_uninstall() -> bool` | `false` | Whether `uninstall_action` can work on this PC. |
| `has_launcher_pages() -> bool` | `false` | Whether `launcher_page` can work on this PC. |
| `shop_url() -> Option<String>` | `None` | **Deprecated:** return an `AddGameOption::buy` instead (see [`AddGameOption`](#addgameoption)). A store that still sets it and has no "Buy from" option gets one opening this https address. |
| `launcher() -> Option<PlayAction>` | `None` | Opens the store's own launcher (tray, apps menu). Must be cheap. |
| `launcher_process() -> Option<LauncherProcess>` | `None` | The launcher as a running program and how to close it. When set, the store's row in Settings offers "Close … after playing" (see [`LauncherProcess`](#launcherprocess)). Must be cheap. |
| `is_installed() -> bool` | `launcher().is_some()` | Whether the store's client is on this PC. Stores that aren't installed are not synced, unless `has_owned_source`. A store without a client that reads files returns `true`. |
| `settings() -> StoreSettings` | none | The store's options (switches), shown in its row of Settings → Stores and accounts. |
| `add_game_options() -> Vec<AddGameOption>` | none | The store's entries in the Add game ("+") menu: ways to add games (e.g. "New instance" for a launcher that manages game instances), its shop ("Buy from") and where product keys are redeemed ("Activate on"). Entries opening a web page show even while the store isn't installed, the others only while it is. |

### Syncing

| Method | Default | Meaning |
|---|---|---|
| `configure(&config)` | nothing | The store's settings as JSON (`null` when unset), e.g. `{"includeDemos": true}`. Called before every sync, and when the settings changed before the Add game menu asks for `add_game_options`. |
| `scan_installed() -> Result<Vec<ImportedGame>>` | **required** | The games installed on this PC. |
| `scan_owned(&config) -> Result<Vec<ImportedGame>>` | `Unsupported` | All owned games, installed or not (`installed: false` for the latter). `NotConfigured` silently falls back to installed games only. |
| `has_owned_source(&config) -> bool` | `false` | Whether owned games can be read without the client (a key in `config`, a cache file). |
| `scan_categories(&config) -> Result<Option<HashMap<String, Vec<String>>>>` | `Ok(None)` | The user's own grouping in the store: store game id → category names. Synced into categories of the same name. |
| `can_write_categories() -> bool` | `false` | Whether `write_categories` can work on this PC. When true, Settings → Stores and accounts shows the button **Write categories to {store}**. |
| `write_categories(&config, &desired: &HashMap<String, Vec<String>>) -> Result<()>` | `Unsupported` | Makes the store's own grouping match: for every game in `desired` (store game id → category names, empty for none) the store's categories become exactly these. Called when the user presses the button, and only while the store's launcher is not running (see `launcher_process`; otherwise the user is asked to close it). Needs a writable folder (`write` in [`permissions.folders`](./Plugin-Manifest-Reference.md#folders)); keep a backup of what you overwrite. A category synced with groupings of this store arrives under their names (all of them), any other under its own. |

What a sync does with the results:

- Games are matched by `(store id, source_game_id)`. New ones are added, known ones updated
  (install folder, play action, installed flag; the name only if the user hasn't renamed the game).
- Games of the store that a sync no longer finds are marked **not installed**, never deleted.
  Playtime, favorites and categories stay.
- Store playtime is merged as the **maximum** with Questkeep's own tracking, last played as the
  **later** date.

### Actions

Each returns a `PlayAction` (usually a store URI) or `None` when not possible.

| Method | Meaning |
|---|---|
| `install_action(id)` | How to install an owned game. Questkeep watches until the store reports it installed. |
| `uninstall_action(id)` | Hands the uninstall to the store's client. Questkeep never deletes files itself. |
| `launcher_page(id)` | Opens the game's page in the launcher ("Show in …"). |
| `launch_with_args(id, args)` | The launch with extra command line arguments (for launch profiles), or `None` if the store can't pass arguments. |
| `run_add_game_option(option_id) -> Result<()>` | Runs one of `add_game_options`. |

### Details and images

Called in the background, one store request at a time with a pause between them.

| Method | Default | Meaning |
|---|---|---|
| `metadata(id) -> Result<Option<GameMetadata>>` | `Ok(None)` | Description, genres, links, scores, … `Ok(None)` when there is nothing; an error to try again later. |
| `player_count(id) -> Result<Option<u32>>` | `Ok(None)` | How many people play right now. |
| `news(id) -> Result<Option<GameNews>>` | `Ok(None)` | The latest news items. |
| `achievements(&config, id) -> Result<Option<Achievements>>` | `Ok(None)` | The user's achievements. |
| `cover_candidates(id) -> Vec<ImageCandidate>` | empty | Portrait covers (2:3), best first. |
| `covers_are_low_quality(id) -> bool` | `false` | The candidates are poor stand-ins for 2:3 box art; SteamGridDB is preferred when the user has a key. |
| `background_candidates(id)` | empty | Wide background images, best first. |
| `icon_candidates(id)` | empty | Small square icons, best first (nearly square images only). |

`ImageCandidate::Url(url)` is downloaded by Questkeep (no `http` permission needed);
`ImageCandidate::File(path)` is a file the plugin can see (`/plugin/…`, `/data/…`, or a `read` or
`folders` mount). The first one that loads is cached.

## Model types

All in `questkeep_plugin_sdk::model`, serde-serializable.

### `ImportedGame`

| Field | Type | Meaning |
|---|---|---|
| `source_game_id` | `String` | The store's id. Stable across syncs. |
| `name` | `String` | |
| `installed` | `bool` | `false` for owned-but-not-installed games. |
| `install_dir` | `Option<String>` | Real path on the PC, or below a `read` or `folders` mount (translated, see [Paths below a mount](#paths-below-a-mount)). Used for tracking URI launches. |
| `play_action` | `Option<PlayAction>` | How to start it. |
| `playtime_seconds` | `Option<u64>` | Playtime known to the store. |
| `last_played` | `Option<DateTime<Utc>>` | Last played according to the store (chrono). |
| `app` | `Option<bool>` | `Some(true)` for software and tools, `None` when the store doesn't say. |

`ImportedGame::installed(id, name)` creates one with everything else empty; use
`..ImportedGame::installed(id, name)` to fill the rest.

### `PlayAction`

| Field | Type | Meaning |
|---|---|---|
| `kind` | `ActionKind` | `File` (an executable) or `Uri` (opened by the system) |
| `target` | `String` | The executable path (real path on the PC) or the URI |
| `args` | `Option<String>` | Command line arguments |
| `working_dir` | `Option<String>` | |
| `tracking` | `TrackingMode` | How Questkeep decides the game is still running |
| `tracking_path` | `Option<String>` | For `Directory` and `CommandLine` (a folder) and `Name` (an executable file name) |

`PlayAction::file(path)` and `PlayAction::uri(uri)` create one.

| `TrackingMode` | Running while… |
|---|---|
| `Default` | `File`: the process tree; `Uri`: a process in the install folder |
| `Process` | the started process or any of its descendants runs |
| `OriginalProcess` | only the started process runs |
| `Directory` | any process whose executable is under `tracking_path` (or the install folder) |
| `Name` | any process whose executable file name equals `tracking_path` |
| `CommandLine` | any process that runs in `tracking_path` (or the install folder) or below, names it in a command-line argument, or runs a program from it. For programs that share one executable, such as Minecraft started by a launcher in its instance folder (`javaw.exe`, `--gameDir <folder>`) |

URI launches wait up to 90 seconds for a matching process to appear. Questkeep polls every 2
seconds while a game runs.

### `LauncherProcess`

What Questkeep needs to close the store's launcher after a game ("Close launcher after playing"):

```rust
use questkeep_plugin_sdk::model::{LauncherClose, LauncherProcess, PlayAction};

fn launcher_process(&self) -> Option<LauncherProcess> {
    Some(LauncherProcess {
        // Executable file names that mean "the launcher is open" (case-insensitive).
        process_names: vec!["MyLauncher.exe".into()],
        close: LauncherClose::Command(PlayAction {
            args: Some("--quit".into()),
            ..PlayAction::file(r"C:\Program Files\MyLauncher\MyLauncher.exe")
        }),
    })
}
```

`close` is one of:

| Variant | What happens |
|---|---|
| `Command(PlayAction)` | The launcher's own clean exit (an executable with arguments, or a URI). Never followed by force. Prefer this when the launcher has one. |
| `CloseWindows { process_names }` | Its windows are asked to close (`process_names` empty: all of the launcher's); still running after 2 minutes, it is ended by force. |
| `ForceQuit` | Ended right away; only for launchers with no clean way to quit. |

Return `None` when the launcher isn't installed. Questkeep waits a while after the game closes (60
seconds by default) so cloud saves can finish, skips short sessions, and never closes the launcher
while another game of the store runs.

### `GameMetadata`

Every field is optional (`Default` is empty). Fill what you know; Questkeep picks each field from
the sources in the user's priority order (Settings → Metadata).

| Field | Type | Notes |
|---|---|---|
| `description` | `Option<String>` | Plain text (strip HTML) |
| `release_date` | `Option<String>` | `YYYY-MM-DD`, `YYYY-MM` or `YYYY` |
| `developers`, `publishers`, `genres`, `tags`, `features`, `series`, `age_ratings`, `platforms`, `game_modes`, `themes`, `perspectives` | `Vec<String>` | `features`: "Single-player", "Co-op", "Controller support", …; `age_ratings`: "PEGI 16", … |
| `critic_score`, `community_score` | `Option<Score>` | `Score { value: 0..=100, source: "Metacritic" }` |
| `install_size` | `Option<u64>` | Bytes |
| `time_to_beat` | `Option<TimeToBeat>` | `main`, `extra`, `complete` in seconds |
| `links` | `Vec<GameLink>` | `GameLink::new("Website", url)`; merged across sources |

### News and achievements

```rust
GameNews { items: Vec<NewsItem>, all_url: Option<String> }
NewsItem { title, url, date: Option<i64> /* unix seconds */, source, snippet, image: Option<String> }

Achievements { total: u32, unlocked: Vec<Achievement> /* most recent first */ }
Achievement { name, description: Option<String>, icon: Option<String>, unlocked_at: Option<i64>, percent: Option<f32> }
```

### `AddGameOption`

`AddGameOption { id, label, section, opens }`: an entry in the Add game ("+") menu. `section` is the
submenu it is listed in; users can also put any entry at the top of the menu (Settings → Window and
tray → Title bar), labelled with its submenu's name in front. (`section`, `buy` and `activate` are
new after Questkeep 0.7; with an SDK tag up to `v0.7.0`, use `shop_url()` for the shop.)

| `section` | Builder | Submenu | `label` |
|---|---|---|---|
| `add` (the default) | `AddGameOption::new(id, label)` | **Add** | What it does, e.g. `New instance` |
| `buy` | `AddGameOption::buy(id, store_name)` | **Buy from** | Your store's name ("Buy from My Store") |
| `activate` | `AddGameOption::activate(id, store_name)` | **Activate on** | Your store's name; open where a product key is redeemed |

`opens` says what selecting it does:

| `opens` | Builder | What happens |
|---|---|---|
| `provider` (the default) | none | Calls `run_add_game_option(id)`. A plugin cannot start programs there, so this is mostly for built-in stores. |
| `launcher { args, keys }` | `.opening_launcher(args)`, `.opening_launcher_with_keys(args, keys)` | Opens your store's launcher (what `launcher()` returns) with `args` added, then optionally presses `keys` in it (see below). |
| `browser { url }` | `.opening_browser(url)` | Opens the page in the user's browser. Only `https://` addresses; anything else gives an error message when selected. Needs no permission. |
| `uri { uri }` | none | Built-in stores only: options of plugins that use it are dropped. |

After an `add` entry Questkeep watches your installed games for a few minutes and imports the first
new one; `buy` and `activate` entries just open their page.

The options are asked for again after every `configure`, so they can follow your store's settings,
for example a switch between opening the shop in the launcher or in the browser.

```rust
use questkeep_plugin_sdk::model::{AddGameOption, LauncherKeys};

fn add_game_options(&self) -> Vec<AddGameOption> {
    vec![
        AddGameOption::new("new-instance", "New instance").opening_launcher_with_keys(
            "--show-window",
            LauncherKeys::new("mylauncher.exe", "My Launcher").press("Mod+N"),
        ),
        AddGameOption::buy("shop", "My Store").opening_browser("https://example.com/games"),
        AddGameOption::activate("redeem", "My Store").opening_browser("https://example.com/redeem"),
    ]
}
```

#### Launcher keys

For a launcher dialog that has no command-line option, `LauncherKeys` presses key combinations once
the launcher's window is in front. They are only sent on Windows so far; elsewhere the option just
opens the launcher. Write them for every system anyway:

```rust
LauncherKeys::new("mylauncher.exe", "My Launcher") // process, start of the window title
    .wait_ms(500)
    .press("Mod+Shift+B")
    .wait_ms(1500)
    .press("Alt+R")
```

- A combination is modifiers and one key joined with `+`. Case doesn't matter.
  - Modifiers: `Mod` (Ctrl on Windows and Linux, Cmd on macOS: use it for the usual shortcuts),
    `Ctrl`, `Shift`, `Alt` (also `Option`), `Win`/`Super` (Windows and Linux only) and
    `Cmd`/`Command` (macOS only). A modifier the system doesn't have makes the keys invalid.
  - Keys: a letter, a digit, `F1`–`F24`, `Enter`, `Tab`, `Esc`, `Space`, `Backspace`, `Delete`,
    `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `Up`, `Down`, `Left` or `Right`.
  - When a launcher's shortcuts differ by more than the modifier, build the keys per system with
    `system::platform()`.
- `wait_ms` waits before the next combination, at most 5000 ms per step; at most 16 steps.
  `LauncherKeys::parsed(KeyPlatform::Windows)` checks all of it for a system; call it in a unit
  test. If anything is invalid,
  Questkeep presses none of the keys (and logs why) but still opens the launcher.
- Questkeep waits up to 20 seconds for a window of the process whose title starts with the given
  text. Before every combination a window of that process must be in front (later steps may go to
  a dialog the earlier keys opened, whatever its title). As soon as another program is in front it
  stops, so keys never reach another program.
- `plugin.json` must list the process in `permissions.launcher.processNames` (the install dialog
  shows it); without that the keys are dropped and the option just opens the launcher.

Needs Questkeep 0.8.0 (older versions ignore `opens` and call `run_add_game_option`).

### Store settings

```rust
use questkeep_plugin_sdk::settings::{StoreOption, StoreSettings};

fn settings(&self) -> StoreSettings {
    StoreSettings {
        options: vec![StoreOption {
            key: "includeDemos".into(),
            label: "Include demos".into(),
            hint: "Also add demo versions.".into(),
        }],
        credentials: None,
        notice: None,
    }
}
```

An option is a checkbox; its value arrives in `config` as `true` when ticked and is missing
otherwise. Changing an option syncs the store again. `credentials` (a key or account form) are
**not available to plugin stores** yet and are dropped. `notice` is a line of text shown above the options, for something users should know
about the store (e.g. that its sign-in does not last).

## `ProviderError`

| Variant | Use when |
|---|---|
| `NotFound(String)` | The client or its files are missing |
| `Io(String)` | A file could not be read; say which |
| `Parse(String)` | Unexpected format |
| `Unsupported` | The operation is not supported |
| `NotConfigured(String)` | A needed setting is missing |
| `Network(String)` | A request failed |

Messages are shown to users. `From<std::io::Error>` and `From<serde_json::Error>` exist, so `?`
works on file reads and JSON parsing.

## `http`

```rust
use questkeep_plugin_sdk::http::{self, Request};

let response = http::get("https://api.example.com/games/1")?;
let response = http::request(
    Request::new("POST", "https://api.example.com/search")
        .header("Content-Type", "application/json")
        .body(r#"{"q":"starfall"}"#),
)?;
if response.is_success() {
    let value: serde_json::Value = response.json()?;
}
```

| | |
|---|---|
| `Response` | `status: u16`, `headers: Vec<(String, String)>`, `body: Vec<u8>`; `is_success()`, `text()`, `json::<T>()`, `header(name)` |
| Allowed | Hosts in `permissions.http` only; https (plain http for hosts declared as `http://host`) |
| Errors | `Err(ProviderError::Network)` when the host is not declared or the request failed. An error status is still `Ok`. |
| Limits | 20 s timeout, answers up to 16 MB, no redirects |
| Outside Questkeep | Always an error (native builds and tests) |
| Activity log | Users see your requests under **Activity → System**, one line per piece of work (a sync, a fetch) and host: the host name, how many requests, how many failed and how much came back. Never the path, query or body. Users can turn this off ("Record plugin network requests"). |

## `log`

```rust
use questkeep_plugin_sdk::log;
log::info(format!("found {} games", games.len()));
```

`debug`, `info`, `warn`, `error` write to Questkeep's log, tagged with the plugin. A panic is
logged as "the plugin panicked: …". Outside Questkeep the lines are dropped. `warn` and `error`
lines also appear in the user's [Activity](../user/Activity.md) page under **System**, with your plugin as
the source, so keep them readable for users.

## The sandbox

| | |
|---|---|
| Files | `/plugin` (the installed plugin, read-only), `/data` (`<data>/plugin-data/<id>/`, read-write, kept across updates), declared `read` mounts and the `folders` the user chose (both read-only). Nothing else. |
| Whole file system | With `permissions.filesystem: "read"`: every file of the PC, read-only, below `/host` (`C:\Games` is `/host/c/Games`, `/home/me` is `/host/home/me`). `known_folder(…)` and `host_path(…)` find and convert paths. |
| Registry | With `permissions.registry: "read"`: `registry::read`, `subkeys`, `uninstall_entries()`, `appx_packages()` (Windows; empty elsewhere). |
| Databases | With `filesystem`: `sqlite::query(path, sql, params)`, one read-only `SELECT`/`WITH`/`VALUES` on another program's SQLite database. The query stops at the plugin call's deadline. Each value (text or blob) and the whole answer are capped at 16 MiB, and an answer has at most 200,000 rows; over a cap the call fails with an error. A database that is busy or locked is read from a copy (up to 2 GiB, with its `-wal` file). |
| Secrets | `secrets::get/set/delete(key)`: the system keyring, under the plugin's own name. Keep tokens there, never in `/data` (other plugins can read it). Limited to 1200 characters per value. |
| Network | Only `http`, only declared hosts. No sockets. |
| Environment | No environment variables, arguments, stdin/stdout. No threads. |
| Time | 120 s per call for scans (installed, owned, categories), metadata, player count, news, achievements and image candidates; 10 s for everything else. |
| Memory | 256 MB per instance. |
| Failures | A call that runs over or traps fails with a readable error; the instance is dropped and the next call starts a fresh one (the last `configure` is replayed). |
| Paths | Paths you **return** for launching must be real paths on the PC, or below a `read` or `folders` mount, which Questkeep translates (see [Paths below a mount](#paths-below-a-mount)). Image files may be sandbox paths. |
| Accounts | With `permissions.login`: implement `has_account`, `account_status`, `sign_in_with_code`, `sign_out`. Questkeep opens a sign-in window locked to the declared `domains` and hands the captured value (or what a page script reported at `https://questkeep.invalid/…`) to `sign_in_with_code`; `session::refresh()` / `renew()` load the store's website session in a hidden window. The plugin never sees cookies. See the manifest reference. |
| Launcher | `permissions.launcher.processNames` lists the programs Questkeep may close after a game and press keys in for an add-game option; `launcher_process()` and `LauncherKeys` only take effect for them. |

### Folders the user chooses

A `permissions.folders` entry is mounted at its `as` path like a `read` folder: read-only, and only
when the folder exists. Where it points on the PC is the user's choice, made in the install dialog or later in Settings → Plugins
(see the [manifest reference](./Plugin-Manifest-Reference.md#folders)). The store sees only the mount:
it cannot tell the real path and cannot change the choice.

If the folder is not mounted (the user skipped the choice and the default does not exist, or the
folder was moved or deleted), the store sees no such path. The install dialog lets users install
without choosing, and most users will have chosen by then, but a store must still handle the folder
being unset. Treat it as a missing `read` folder: return `false` from `is_installed()` when the
folder is not there. A store that is not installed is not synced, and Settings → Plugins shows
"This folder was not found" when the folder is missing. When a folder is still unset and its default
is missing right after the install, Questkeep does not sync the plugin's stores and asks the user to
choose the folder in Settings. (This is a recommendation for store authors, not a rule Questkeep
checks.)

### Paths below a mount

When a store returns a path that starts with the guest path of a `read` or `folders` mount, Questkeep
translates it to the real path on the PC, so a store can report what it found in the sandbox. This
applies to `install_dir`, to a play action's `target`, `working_dir` and `tracking_path` (with
`directory` tracking), to the install, uninstall, launcher page and launch-with-arguments actions, to
the store launcher, and to image `File` candidates.

For example, with `/instances` mounted to `D:\BSManager\BSInstances`, a store that returns
`/instances/My Instance/Beat Saber.exe` gets it launched as
`D:\BSManager\BSInstances\My Instance\Beat Saber.exe`. The rules:

- Only whole path parts match, case-sensitively, like the sandbox itself: `/instances/a` and
  `/instances` translate, `/instancesx` and `/Instances` do not. The longest matching mount wins.
- `.` parts, empty parts and trailing slashes are dropped first.
- A path with a `..` part is **not** translated and stays as written, so it can never leave a
  mount. Such a path does not work for launching; do not return one.
- Paths below no mount stay as they are, such as a real `C:\Games\x.exe` or a URI.
- `/data` and `/plugin` are never translated for launching or install dirs. A store cannot make
  Questkeep start a program it wrote into `/data`. Image files may still come from them, since
  images are only read.

## Wire format

You never deal with this when you use the SDK, but for the curious (or for writing a store in
another language that targets the WebAssembly component model): the component implements the
world in [`wit/plugin.wit`](https://github.com/questkeep/questkeep/blob/main/crates/questkeep-plugin-sdk/wit/plugin.wit).

- `describe() -> string`: a JSON `ProviderDescriptor` (id, name, icon, the capability flags,
  shop URL, launcher, launcher process, installed, settings, add-game options).
- `call(method, args) -> result<string, provider-error>`: `method` is the provider method in
  snake_case (`scan_installed`, `metadata`, …), `args` a JSON object with `config`, `gameId`,
  `args` or `optionId` as the method needs; the answer is the JSON of the return value.
- The host offers `log(level, message)` and `http-request(request)`.

The full method table is in
[`wire.rs`](https://github.com/questkeep/questkeep/blob/main/crates/questkeep-plugin-sdk/src/wire.rs).
