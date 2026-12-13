# Tutorial: a store for a real launcher

[Your first store](./Tutorial-Store-Plugin.md) read games from a file in the plugin's own folder. Real
store plugins usually do more: they read a **launcher's own files** somewhere on the PC, ask the
store's **web API** for descriptions and covers, and hand **install, uninstall and "open in
launcher"** to the launcher.

This tutorial builds a store for **Nebula**, a made-up launcher, so you can follow it without
any particular launcher installed. Its files and API are invented, but shaped like real ones;
for your own store, replace them with what your launcher really does.

**What you will learn**

- declaring folders outside the sandbox (`permissions.read`, or `permissions.folders` for a folder the user chooses), on Windows and Linux,
- installed and owned games, playtime and last played,
- launching through the launcher, and how Questkeep tracks the running game,
- install, uninstall, launcher pages, opening the launcher,
- the launcher's collections as Questkeep categories,
- web requests (`permissions.http`), metadata and images from an API,
- unit tests that run without Questkeep.

You should have finished [Your first store](./Tutorial-Store-Plugin.md), which covers the crate
setup, building and installing.

---

## The launcher

Nebula keeps its data in `%LOCALAPPDATA%\Nebula` on Windows and `~/.local/share/nebula` on Linux.
Its `library.json` lists the installed games, with playtime and the user's collections, and the
games the account owns:

```json
{
  "installs": [
    {
      "appId": "N100",
      "title": "Starfall Odyssey",
      "installPath": "C:\\Games\\Nebula\\Starfall Odyssey",
      "playtimeMinutes": 340,
      "lastPlayed": "2026-10-02T19:22:00Z",
      "collections": ["Space", "Finish this year"]
    }
  ],
  "owned": [
    { "appId": "N100", "title": "Starfall Odyssey" },
    { "appId": "N200", "title": "Moonlit Garden" }
  ]
}
```

Nebula registers the `nebula://` protocol: `nebula://launch/<id>`, `nebula://install/<id>`,
`nebula://uninstall/<id>`, `nebula://store/<id>` and `nebula://open`. Its store API answers
`GET https://api.nebula.example/v1/games/<id>` with a description, and its CDN has covers at
`https://img.nebula-cdn.example/<id>/portrait.jpg`.

To try the plugin without Nebula, create the folder and a `library.json` like the one above
yourself.

## 1. Setup and permissions

Create the crate as in the first tutorial (`cargo new --lib nebula-store`, the same
`Cargo.toml`), and add `chrono` for the "last played" date:

```toml
[dependencies]
questkeep-plugin-sdk = { git = "https://github.com/questkeep/questkeep", tag = "v0.6.0" }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
chrono = { version = "0.4", default-features = false, features = ["serde"] }
```

The plugin's `plugin.json` declares what the store may reach:

```json
{
  "id": "nebula-store",
  "name": "Nebula",
  "version": "0.1.0",
  "description": "Games of the Nebula launcher: installed and owned, with metadata and covers.",
  "author": "Your name",
  "apiVersion": 1,
  "providers": [{ "wasm": "provider.wasm" }],
  "permissions": {
    "read": [
      { "path": "%LOCALAPPDATA%/Nebula", "as": "/nebula-windows" },
      { "path": "~/.local/share/nebula", "as": "/nebula-linux" }
    ],
    "http": ["api.nebula.example", "img.nebula-cdn.example"]
  }
}
```

**`permissions.read`** mounts folders of the PC into the sandbox, **read-only**:

- `path` is the folder on the PC. `%NAME%` is replaced by an environment variable and a leading
  `~` by the home folder, so one plugin works for every user.
- `as` is where the store sees it: an absolute path of your choice (not `/plugin` or `/data`),
  different for every entry.
- A folder that does not exist, or whose variable is not set, is simply not mounted. That's how
  one plugin serves both systems: on Windows `/nebula-windows` exists, on Linux `/nebula-linux`.

A folder the user may have moved, one that does not sit in a fixed place, is better declared under
`permissions.folders`: the user points Questkeep at it in **Settings → Plugins**, and the store finds
it at the `as` path it asked for. See [folders the user chooses](./Plugin-Manifest-Reference.md#folders).
Nebula keeps its folder in a fixed place, so `read` is the right choice here.

**`permissions.http`** lists the hosts the store may request, over https. `*.example.com` covers
every subdomain; `http://localhost` would also allow plain http for that host. Redirects are not
followed, and answers may be up to 16 MB. Image addresses (covers, backgrounds, icons) are used only when their host is listed here too. Plain `http://` is only allowed for this PC and the local network (`localhost`, loopback and private addresses).

The install dialog shows both lists to the user, and **Details** in the plugin's row shows them
later. Ask for as little as you can.

## 2. Reading the launcher's file

Model the file with serde, and keep **parsing** apart from **reading** so it can be tested
without a sandbox (step 7):

```rust
use std::collections::HashMap;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use questkeep_plugin_sdk::model::{
    AddGameOption, GameLink, GameMetadata, ImportedGame, PlayAction, TrackingMode,
};
use questkeep_plugin_sdk::{ImageCandidate, Provider, ProviderError, export_provider, http, log};
use serde::Deserialize;

/// Where `plugin.json` mounts the launcher's data folder, per system. Only the one that exists
/// on this PC is mounted.
const ROOTS: [&str; 2] = ["/nebula-windows", "/nebula-linux"];

/// `library.json` in the launcher's data folder.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Library {
    installs: Vec<Install>,
    owned: Vec<Owned>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Install {
    app_id: String,
    title: String,
    install_path: String,
    #[serde(default)]
    playtime_minutes: u64,
    last_played: Option<DateTime<Utc>>,
    #[serde(default)]
    collections: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Owned {
    app_id: String,
    title: String,
}

/// Parses `library.json`; kept apart from the file system so tests can call it.
fn parse_library(text: &str) -> Result<Library, ProviderError> {
    serde_json::from_str(text)
        .map_err(|e| ProviderError::Parse(format!("Nebula's library.json could not be read: {e}")))
}

#[derive(Default)]
struct Nebula;

impl Nebula {
    /// The mounted launcher folder, if Nebula is on this PC.
    fn root(&self) -> Option<PathBuf> {
        ROOTS.iter().map(PathBuf::from).find(|p| p.is_dir())
    }

    fn library(&self) -> Result<Library, ProviderError> {
        let root = self
            .root()
            .ok_or_else(|| ProviderError::NotFound("The Nebula launcher is not installed.".into()))?;
        let file = root.join("library.json");
        if !file.is_file() {
            // A fresh install without any games yet.
            return Ok(Library::default());
        }
        let text = std::fs::read_to_string(&file)
            .map_err(|e| ProviderError::Io(format!("Nebula's library.json could not be read: {e}")))?;
        parse_library(&text)
    }
}
```

The error variants tell Questkeep what went wrong, and their messages are shown to the user:

| Variant | Use it when |
|---|---|
| `NotFound(msg)` | The launcher or its files are not there |
| `Io(msg)` | A file could not be read (say which one) |
| `Parse(msg)` | A file or an answer has an unexpected format |
| `Network(msg)` | A web request failed |
| `NotConfigured(msg)` | A setting the operation needs is missing (an owned-games scan with this error falls back to installed games silently) |
| `Unsupported` | The store can't do this at all |

## 3. Installed games, launching and playtime

```rust
impl Install {
    fn to_game(&self) -> ImportedGame {
        ImportedGame {
            install_dir: Some(self.install_path.clone()),
            // Nebula starts the game; Questkeep follows any process in the install folder.
            play_action: Some(PlayAction {
                tracking: TrackingMode::Directory,
                ..PlayAction::uri(format!("nebula://launch/{}", self.app_id))
            }),
            playtime_seconds: Some(self.playtime_minutes * 60),
            last_played: self.last_played,
            ..ImportedGame::installed(&self.app_id, &self.title)
        }
    }
}
```

and in the provider:

```rust
impl Provider for Nebula {
    fn id(&self) -> String {
        "nebula-store".into()
    }

    fn name(&self) -> String {
        "Nebula".into()
    }

    fn is_installed(&self) -> bool {
        self.root().is_some()
    }

    /// Opens the launcher (tray, apps menu, "Open launcher").
    fn launcher(&self) -> Option<PlayAction> {
        Some(PlayAction::uri("nebula://open"))
    }

    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        Ok(self.library()?.installs.iter().map(Install::to_game).collect())
    }
}
```

- **Launching through the launcher** (a URI) is the safe choice when the launcher must be running
  for its games (DRM, cloud saves, overlays). Paths in `PlayAction::file` must be real paths on
  the PC, which is why the launcher's file must contain them: the store itself can't see where its
  mounts are.
- **Tracking.** With a URI, Questkeep can't follow the started process, so it waits (up to 90
  seconds) for a process whose executable is inside the install folder and tracks it until it
  ends. `TrackingMode::Directory` says so explicitly; `Default` does the same for URIs. Other
  modes: `Process` (the started process and its children), `OriginalProcess`, `Name` (a process
  by executable name, in `tracking_path`), `CommandLine` (a process that runs in the folder or
  names it in its arguments, for games started through a shared program such as Java).
- **Playtime and last played** from the store are merged with Questkeep's own: the higher
  playtime and the later date win, so nothing is lost either way.
- **`launcher()`** makes Nebula appear among the store clients in the tray and the apps menu, and
  gives `is_installed` its default; it should be cheap (no file reads), since Questkeep asks often.

## 4. Owned games and categories

```rust
/// Every owned game: the installed ones as installed, the rest with `installed: false`.
fn owned_games(library: &Library) -> Vec<ImportedGame> {
    let mut games: Vec<ImportedGame> = library.installs.iter().map(Install::to_game).collect();
    for owned in &library.owned {
        if !library.installs.iter().any(|i| i.app_id == owned.app_id) {
            games.push(ImportedGame {
                installed: false,
                ..ImportedGame::installed(&owned.app_id, &owned.title)
            });
        }
    }
    games
}

/// Nebula's collections as Questkeep categories: game id -> collection names.
fn collections(library: &Library) -> HashMap<String, Vec<String>> {
    library
        .installs
        .iter()
        .filter(|i| !i.collections.is_empty())
        .map(|i| (i.app_id.clone(), i.collections.clone()))
        .collect()
}
```

```rust
    fn can_scan_owned(&self) -> bool {
        true
    }

    /// Nebula keeps the owned games in its own file: no sign-in needed.
    fn has_owned_source(&self, _config: &serde_json::Value) -> bool {
        self.root().is_some()
    }

    fn scan_owned(&self, _config: &serde_json::Value) -> Result<Vec<ImportedGame>, ProviderError> {
        Ok(owned_games(&self.library()?))
    }

    fn scan_categories(
        &self,
        _config: &serde_json::Value,
    ) -> Result<Option<HashMap<String, Vec<String>>>, ProviderError> {
        Ok(Some(collections(&self.library()?)))
    }
```

- A sync calls `scan_installed` and, when `can_scan_owned` is true, `scan_owned`. Owned games that
  are not installed show in the library with an **Install** button instead of Play.
- `has_owned_source` says whether owned games can be read even when the launcher is not
  installed (a store that reads them with an API key would check its `config` here).
- `scan_categories` maps store game ids to the names of the user's own groups in the store.
  Questkeep keeps them in categories of the same name ("Synced with Nebula"), which the user can
  merge with their own. `Ok(None)` means the store has nothing like categories.

## 5. Install, uninstall and the launcher's pages

```rust
    fn install_action(&self, source_game_id: &str) -> Option<PlayAction> {
        Some(PlayAction::uri(format!("nebula://install/{source_game_id}")))
    }

    fn can_uninstall(&self) -> bool {
        self.is_installed()
    }

    fn uninstall_action(&self, source_game_id: &str) -> Option<PlayAction> {
        Some(PlayAction::uri(format!("nebula://uninstall/{source_game_id}")))
    }

    fn has_launcher_pages(&self) -> bool {
        self.is_installed()
    }

    fn launcher_page(&self, source_game_id: &str) -> Option<PlayAction> {
        Some(PlayAction::uri(format!("nebula://store/{source_game_id}")))
    }

    fn add_game_options(&self) -> Vec<AddGameOption> {
        vec![
            AddGameOption::buy("shop", "Nebula").opening_browser("https://store.nebula.example"),
            AddGameOption::activate("redeem", "Nebula")
                .opening_browser("https://store.nebula.example/redeem"),
        ]
    }
```

Questkeep never installs or deletes games itself: it hands the job to the launcher, which asks the
user. After an install started from Questkeep, it watches until the store reports the game as
installed. The next sync after an uninstall marks the game as not installed.

`launcher_page` adds "Show in Nebula" to the game's menu. `add_game_options` adds **Buy from
Nebula** and **Activate on Nebula** (where product keys are redeemed) to the Add game ("+") menu;
both open in the browser, so they show even on a PC without the Nebula launcher. (These came after
Questkeep 0.7: with an SDK tag up to `v0.7.0`, return the shop's address from `shop_url()` instead.)

## 6. Metadata and images from a web API

The SDK's `http` module sends requests through Questkeep, to the hosts in `permissions.http`
only:

```rust
const API: &str = "https://api.nebula.example/v1";
const CDN: &str = "https://img.nebula-cdn.example";

/// `GET /games/<id>` of Nebula's store API.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiGame {
    summary: Option<String>,
    release_date: Option<String>,
    #[serde(default)]
    studios: Vec<String>,
    #[serde(default)]
    genres: Vec<String>,
    page_url: Option<String>,
}

impl ApiGame {
    fn into_metadata(self) -> GameMetadata {
        GameMetadata {
            description: self.summary,
            release_date: self.release_date,
            developers: self.studios,
            genres: self.genres,
            links: self
                .page_url
                .map(|url| GameLink::new("Nebula Store", url))
                .into_iter()
                .collect(),
            ..GameMetadata::default()
        }
    }
}
```

```rust
    fn metadata(&self, source_game_id: &str) -> Result<Option<GameMetadata>, ProviderError> {
        let response = http::get(format!("{API}/games/{source_game_id}"))?;
        match response.status {
            200 => Ok(Some(response.json::<ApiGame>()?.into_metadata())),
            404 => Ok(None),
            status => {
                log::warn(format!("metadata for {source_game_id}: HTTP {status}"));
                Err(ProviderError::Network(format!("Nebula's store answered {status}")))
            }
        }
    }

    fn cover_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        vec![ImageCandidate::Url(format!("{CDN}/{source_game_id}/portrait.jpg"))]
    }

    fn background_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        vec![ImageCandidate::Url(format!("{CDN}/{source_game_id}/hero.jpg"))]
    }
```

- `http::get(url)` and `http::request(Request::new("POST", url).header(…).body(…))` return a
  `Response` with `status`, `headers` and `body`, plus `text()`, `json()` and `header(name)`. An
  error status is still an `Ok` answer; `Err` means the host is not declared or the request
  failed (timeout after 20 seconds).
- Questkeep calls `metadata` in the background, one store request at a time with a pause between
  them, so a big library doesn't hammer the API. Return `Ok(None)` when the store has nothing, and
  an error when it should be tried again later.
- The image fetcher tries the candidates in order and keeps the first that loads. If a store only
  has poor stand-ins for real 2:3 box art (a wide banner, say), return `true` from
  `covers_are_low_quality(id)`: Questkeep then prefers SteamGridDB when the user has set a key.

There is more: `news(id)` for the game page's news card, `player_count(id)` for "playing now",
`achievements(config, id)`, `icon_candidates(id)`, `launch_with_args(id, args)` for launch
profiles and more `add_game_options()` entries, such as a launcher's own "new instance" dialog.
See the
[Store plugin API reference](./Store-Plugin-API-Reference.md).

## 7. Unit tests

The SDK builds natively too, so ordinary `cargo test` runs your parsing and mapping code on your
PC, without Questkeep. (`http` requests return an error outside Questkeep, and the sandbox paths
don't exist, which is why the code keeps `parse_library` apart from the file reads.)

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARY: &str = r#"{
        "installs": [
            { "appId": "N100", "title": "Starfall", "installPath": "C:/Games/Nebula/Starfall",
              "playtimeMinutes": 90, "lastPlayed": "2026-10-02T19:22:00Z",
              "collections": ["Space"] }
        ],
        "owned": [
            { "appId": "N100", "title": "Starfall" },
            { "appId": "N200", "title": "Moonlit Garden" }
        ]
    }"#;

    #[test]
    fn installed_games_start_through_the_launcher() {
        let library = parse_library(LIBRARY).unwrap();
        let game = library.installs[0].to_game();
        assert_eq!(game.source_game_id, "N100");
        assert_eq!(game.playtime_seconds, Some(5400));
        let action = game.play_action.unwrap();
        assert_eq!(action.target, "nebula://launch/N100");
        assert_eq!(action.tracking, TrackingMode::Directory);
    }

    #[test]
    fn owned_games_are_listed_once() {
        let games = owned_games(&parse_library(LIBRARY).unwrap());
        assert_eq!(games.len(), 2);
        assert!(games[0].installed);
        assert!(!games[1].installed);
        assert_eq!(games[1].name, "Moonlit Garden");
    }

    #[test]
    fn collections_become_categories() {
        let map = collections(&parse_library(LIBRARY).unwrap());
        assert_eq!(map["N100"], vec!["Space".to_string()]);
    }

    #[test]
    fn a_broken_file_says_so() {
        let err = parse_library("{ nope").unwrap_err();
        assert!(err.to_string().contains("library.json"));
    }
}
```

```sh
cargo test                                          # on your PC
cargo build --release --target wasm32-wasip2        # the plugin
```

A good habit from Questkeep's own stores: keep a few **real files from the launcher** (with
personal data removed) in a `fixtures/` folder and test against them, so a launcher update that
changes the format shows up as a failing test.

## The finished plugin

<details>
<summary><b>src/lib.rs</b> (everything above in one file)</summary>

```rust
//! A Questkeep store for the (made-up) Nebula launcher.

use std::collections::HashMap;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use questkeep_plugin_sdk::model::{
    AddGameOption, GameLink, GameMetadata, ImportedGame, PlayAction, TrackingMode,
};
use questkeep_plugin_sdk::{ImageCandidate, Provider, ProviderError, export_provider, http, log};
use serde::Deserialize;

/// Where `plugin.json` mounts the launcher's data folder, per system. Only the one that exists
/// on this PC is mounted.
const ROOTS: [&str; 2] = ["/nebula-windows", "/nebula-linux"];
const API: &str = "https://api.nebula.example/v1";
const CDN: &str = "https://img.nebula-cdn.example";

// ---- The launcher's files -------------------------------------------------------------------

/// `library.json` in the launcher's data folder.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Library {
    installs: Vec<Install>,
    owned: Vec<Owned>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Install {
    app_id: String,
    title: String,
    install_path: String,
    #[serde(default)]
    playtime_minutes: u64,
    last_played: Option<DateTime<Utc>>,
    #[serde(default)]
    collections: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Owned {
    app_id: String,
    title: String,
}

/// Parses `library.json`; kept apart from the file system so tests can call it.
fn parse_library(text: &str) -> Result<Library, ProviderError> {
    serde_json::from_str(text)
        .map_err(|e| ProviderError::Parse(format!("Nebula's library.json could not be read: {e}")))
}

impl Install {
    fn to_game(&self) -> ImportedGame {
        ImportedGame {
            install_dir: Some(self.install_path.clone()),
            // Nebula starts the game; Questkeep follows any process in the install folder.
            play_action: Some(PlayAction {
                tracking: TrackingMode::Directory,
                ..PlayAction::uri(format!("nebula://launch/{}", self.app_id))
            }),
            playtime_seconds: Some(self.playtime_minutes * 60),
            last_played: self.last_played,
            ..ImportedGame::installed(&self.app_id, &self.title)
        }
    }
}

/// Every owned game: the installed ones as installed, the rest with `installed: false`.
fn owned_games(library: &Library) -> Vec<ImportedGame> {
    let mut games: Vec<ImportedGame> = library.installs.iter().map(Install::to_game).collect();
    for owned in &library.owned {
        if !library.installs.iter().any(|i| i.app_id == owned.app_id) {
            games.push(ImportedGame {
                installed: false,
                ..ImportedGame::installed(&owned.app_id, &owned.title)
            });
        }
    }
    games
}

/// Nebula's collections as Questkeep categories: game id -> collection names.
fn collections(library: &Library) -> HashMap<String, Vec<String>> {
    library
        .installs
        .iter()
        .filter(|i| !i.collections.is_empty())
        .map(|i| (i.app_id.clone(), i.collections.clone()))
        .collect()
}

// ---- The web API ----------------------------------------------------------------------------

/// `GET /games/<id>` of Nebula's store API.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiGame {
    summary: Option<String>,
    release_date: Option<String>,
    #[serde(default)]
    studios: Vec<String>,
    #[serde(default)]
    genres: Vec<String>,
    page_url: Option<String>,
}

impl ApiGame {
    fn into_metadata(self) -> GameMetadata {
        GameMetadata {
            description: self.summary,
            release_date: self.release_date,
            developers: self.studios,
            genres: self.genres,
            links: self
                .page_url
                .map(|url| GameLink::new("Nebula Store", url))
                .into_iter()
                .collect(),
            ..GameMetadata::default()
        }
    }
}

// ---- The provider ---------------------------------------------------------------------------

#[derive(Default)]
struct Nebula;

impl Nebula {
    /// The mounted launcher folder, if Nebula is on this PC.
    fn root(&self) -> Option<PathBuf> {
        ROOTS.iter().map(PathBuf::from).find(|p| p.is_dir())
    }

    fn library(&self) -> Result<Library, ProviderError> {
        let root = self
            .root()
            .ok_or_else(|| ProviderError::NotFound("The Nebula launcher is not installed.".into()))?;
        let file = root.join("library.json");
        if !file.is_file() {
            // A fresh install without any games yet.
            return Ok(Library::default());
        }
        let text = std::fs::read_to_string(&file)
            .map_err(|e| ProviderError::Io(format!("Nebula's library.json could not be read: {e}")))?;
        parse_library(&text)
    }
}

impl Provider for Nebula {
    fn id(&self) -> String {
        "nebula-store".into()
    }

    fn name(&self) -> String {
        "Nebula".into()
    }

    fn is_installed(&self) -> bool {
        self.root().is_some()
    }

    /// Opens the launcher (tray, apps menu, "Open launcher").
    fn launcher(&self) -> Option<PlayAction> {
        Some(PlayAction::uri("nebula://open"))
    }

    /// "Buy from Nebula" and "Activate on Nebula" in the Add game menu.
    fn add_game_options(&self) -> Vec<AddGameOption> {
        vec![
            AddGameOption::buy("shop", "Nebula").opening_browser("https://store.nebula.example"),
            AddGameOption::activate("redeem", "Nebula")
                .opening_browser("https://store.nebula.example/redeem"),
        ]
    }

    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        Ok(self.library()?.installs.iter().map(Install::to_game).collect())
    }

    fn can_scan_owned(&self) -> bool {
        true
    }

    /// Nebula keeps the owned games in its own file: no sign-in needed.
    fn has_owned_source(&self, _config: &serde_json::Value) -> bool {
        self.root().is_some()
    }

    fn scan_owned(&self, _config: &serde_json::Value) -> Result<Vec<ImportedGame>, ProviderError> {
        Ok(owned_games(&self.library()?))
    }

    fn scan_categories(
        &self,
        _config: &serde_json::Value,
    ) -> Result<Option<HashMap<String, Vec<String>>>, ProviderError> {
        Ok(Some(collections(&self.library()?)))
    }

    fn install_action(&self, source_game_id: &str) -> Option<PlayAction> {
        Some(PlayAction::uri(format!("nebula://install/{source_game_id}")))
    }

    fn can_uninstall(&self) -> bool {
        self.is_installed()
    }

    fn uninstall_action(&self, source_game_id: &str) -> Option<PlayAction> {
        Some(PlayAction::uri(format!("nebula://uninstall/{source_game_id}")))
    }

    fn has_launcher_pages(&self) -> bool {
        self.is_installed()
    }

    fn launcher_page(&self, source_game_id: &str) -> Option<PlayAction> {
        Some(PlayAction::uri(format!("nebula://store/{source_game_id}")))
    }

    fn metadata(&self, source_game_id: &str) -> Result<Option<GameMetadata>, ProviderError> {
        let response = http::get(format!("{API}/games/{source_game_id}"))?;
        match response.status {
            200 => Ok(Some(response.json::<ApiGame>()?.into_metadata())),
            404 => Ok(None),
            status => {
                log::warn(format!("metadata for {source_game_id}: HTTP {status}"));
                Err(ProviderError::Network(format!("Nebula's store answered {status}")))
            }
        }
    }

    fn cover_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        vec![ImageCandidate::Url(format!("{CDN}/{source_game_id}/portrait.jpg"))]
    }

    fn background_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        vec![ImageCandidate::Url(format!("{CDN}/{source_game_id}/hero.jpg"))]
    }
}

export_provider!(Nebula);

// The tests module from step 7 goes here.
```

</details>

## Where to go next

- [Store plugin API reference](./Store-Plugin-API-Reference.md): every method, the model types, the
  wire format.
- [Debugging plugins](./Debugging-Plugins.md): the log, common errors, the sandbox limits.
- [Publishing plugins](./Publishing-Plugins.md): versioning and sharing your store.
- Questkeep's built-in stores (`crates/stores/*` in the repository) implement the same interface
  for Steam, Epic, GOG and others, and are good reading for how real launchers' files look.
