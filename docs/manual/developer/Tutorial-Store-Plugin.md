# Tutorial: your first store

In this tutorial you build **Shelf**, a store plugin for games that don't come from any store:
DRM-free downloads, old CDs, emulators, tools. You list them in a JSON file, and Shelf brings
them into Questkeep with their executable, description, genres and cover, like the games of
Steam or GOG.

Store plugins are written in **Rust** and compiled to **WebAssembly**. Questkeep runs them in a
sandbox: a store can only read the folders and reach the web hosts it declares.

**What you will learn**

- setting up a store plugin crate and building it for `wasm32-wasip2`,
- the `Provider` trait: scanning games, play actions,
- the sandbox's file system (`/plugin`, `/data`),
- store options the user can switch,
- metadata, links and covers,
- logging and error messages.

**You need**

- Questkeep 0.6 or newer,
- [Rust](https://rustup.rs) (stable) and the WebAssembly target, installed once (a repository
  created from the plugin template does this with `mise install`):

  ```sh
  rustup target add wasm32-wasip2
  ```

- basic Rust. If you have never written Rust, the [Rust book](https://doc.rust-lang.org/book/)'s
  first chapters are enough.

---

## 1. Create the crate

```sh
cargo new --lib shelf
cd shelf
```

Replace `Cargo.toml` with:

```toml
[package]
name = "shelf"
version = "0.1.0"
edition = "2024"
publish = false

[lib]
crate-type = ["cdylib"]          # a WebAssembly component, not a Rust library

[dependencies]
questkeep-plugin-sdk = { git = "https://github.com/questkeep/questkeep", tag = "v0.6.0" }
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[profile.release]
opt-level = "s"                  # small files
lto = true
strip = true
```

The SDK (`questkeep-plugin-sdk`) lives in the Questkeep repository. Pin it to the tag of the
Questkeep version you build for (`tag = "v0.6.0"`), or use `branch = "main"` to follow the
newest code.

> **Note for VS Code / rust-analyzer users:** the crate also builds natively (for your PC), so
> `cargo check` and your editor work without extra setup. Only the plugin file itself is built for
> `wasm32-wasip2`.

## 2. A store with one game

Replace `src/lib.rs` with:

```rust
use questkeep_plugin_sdk::model::ImportedGame;
use questkeep_plugin_sdk::{Provider, ProviderError, export_provider};

#[derive(Default)]
struct Shelf;

impl Provider for Shelf {
    fn id(&self) -> String {
        "shelf".into()
    }

    fn name(&self) -> String {
        "Shelf".into()
    }

    /// There is no store client: the games will come from a file, so the store is always there.
    fn is_installed(&self) -> bool {
        true
    }

    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        Ok(vec![ImportedGame::installed("hello", "Hello, Shelf")])
    }
}

export_provider!(Shelf);
```

- **`Provider`** is the trait every store implements. Only `id`, `name` and `scan_installed`
  are required; about twenty more methods have defaults (see the
  [Store plugin API reference](./Store-Plugin-API-Reference.md)).
- **`id`** is stored with every game of the store. It must be the plugin's id, or start with it
  and a dash.
- **`is_installed`** tells Questkeep whether the store's client is on this PC. Stores that are
  not installed are not synced. Its default checks `launcher()`, which Shelf doesn't have, so it
  returns `true` itself.
- **`scan_installed`** reports the games installed on this PC. `ImportedGame::installed(id,
  name)` makes one with just a store id and a name. The store id must stay the same between
  scans: Questkeep uses it to update the game instead of adding it twice.
- **`export_provider!`** turns the type into the plugin's exports. Questkeep creates one value
  (with `Default`) when it loads the plugin and keeps it until it unloads it.

Build it:

```sh
cargo build --release --target wasm32-wasip2
```

The result is `target/wasm32-wasip2/release/shelf.wasm`. Copy it next to `Cargo.toml` as
`provider.wasm`:

```sh
# Windows (PowerShell)
Copy-Item target/wasm32-wasip2/release/shelf.wasm provider.wasm
# Linux
cp target/wasm32-wasip2/release/shelf.wasm provider.wasm
```

## 3. plugin.json and installing

Next to `Cargo.toml`, create `plugin.json`:

```json
{
  "id": "shelf",
  "name": "Shelf",
  "version": "0.1.0",
  "description": "Games you list yourself in a JSON file.",
  "author": "Your name",
  "apiVersion": 1,
  "providers": [{ "wasm": "provider.wasm" }],
  "permissions": { "read": [], "http": [] }
}
```

`providers` lists the store components of the plugin; `permissions` what they may reach
(nothing yet). The crate folder is the plugin folder: Questkeep leaves out `target/` when it
copies it, and ignores the Rust sources.

In Questkeep:

1. **Settings → Plugins → Install from folder…**, choose the `shelf` folder.
2. The install dialog lists **Shelf** as a store and "No extra permissions". Click **Install**.
3. Questkeep loads the store and syncs it right away ("Shelf: 1 added, 0 updated, 0 uninstalled"). **Hello, Shelf** is in
   your library.
4. Turn on **Reload on change** in the plugin's row.

From now on, the cycle is: change the code, run the build and copy commands, and Questkeep reloads
the plugin and syncs it again by itself (changes inside `target/` don't count, the new
`provider.wasm` does). Put both commands into a small script (`build.ps1` or `build.sh`) to make
it one step.

> If something goes wrong, the plugin's row in **Settings → Plugins** shows the error, and
> **Details** shows the stores, permissions and source folder. See
> [Debugging plugins](./Debugging-Plugins.md).

## 4. Reading the games from a file

A store sees a small file system:

| Path in the sandbox | What it is | Access |
|---|---|---|
| `/plugin` | The installed copy of the plugin folder | read-only |
| `/data` | The plugin's own folder, `<data>/plugin-data/shelf/` on the PC, kept across updates and reloads | read and write |
| your choice | Folders declared under `permissions.read`, or under `permissions.folders` for a folder the user chooses (see the [next tutorial](./Tutorial-Store-Plugin-Advanced.md)) | read-only |

Everything else (other files, environment variables, sockets) does not exist for the plugin.
Plain `std::fs` works on these paths.

Shelf keeps its list in `/data/shelf.json`, so it survives plugin updates and users find it in
Questkeep's data folder. Add the entries and the reading code:

```rust
use questkeep_plugin_sdk::model::{ImportedGame, PlayAction};
use questkeep_plugin_sdk::{Provider, ProviderError, export_provider, log};
use serde::Deserialize;

/// The plugin's own folder (`<data>/plugin-data/shelf/` on the PC) is `/data` in the sandbox.
const SHELF_FILE: &str = "/data/shelf.json";

/// One game in shelf.json.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShelfEntry {
    id: String,
    name: String,
    /// The executable, as a path on the PC.
    exe: Option<String>,
    args: Option<String>,
    folder: Option<String>,
}

impl ShelfEntry {
    fn to_game(&self) -> ImportedGame {
        let play_action = self.exe.as_deref().map(|exe| PlayAction {
            args: self.args.clone(),
            working_dir: self.folder.clone(),
            ..PlayAction::file(exe)
        });
        ImportedGame {
            install_dir: self.folder.clone(),
            play_action,
            ..ImportedGame::installed(&self.id, &self.name)
        }
    }
}

#[derive(Default)]
struct Shelf;

impl Shelf {
    /// Reads shelf.json. A missing file is created empty, so there is something to edit.
    fn entries(&self) -> Result<Vec<ShelfEntry>, ProviderError> {
        let text = match std::fs::read_to_string(SHELF_FILE) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(SHELF_FILE, "[]\n")?;
                log::info("created an empty shelf.json in the plugin's data folder");
                return Ok(Vec::new());
            }
            Err(e) => return Err(ProviderError::Io(format!("could not read shelf.json: {e}"))),
        };
        serde_json::from_str(&text)
            .map_err(|e| ProviderError::Parse(format!("shelf.json is not valid: {e}")))
    }
}
```

and change `scan_installed`:

```rust
    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        let games: Vec<ImportedGame> = self.entries()?.iter().map(ShelfEntry::to_game).collect();
        log::info(format!("found {} games on the shelf", games.len()));
        Ok(games)
    }
```

Build and copy. Questkeep reloads and syncs: the store now finds no games, and `shelf.json`
exists in `<data>/plugin-data/shelf/` (**Settings → About** opens the data folder). Write a game
into it, with paths as they are on your PC:

```json
[
  {
    "id": "cave-story",
    "name": "Cave Story",
    "exe": "D:/Games/Cave Story/Doukutsu.exe",
    "folder": "D:/Games/Cave Story"
  }
]
```

Sync the store (**Settings → Stores and accounts**, the **Sync Shelf** button in its row, or
**Sync all** in the sync panel), and Cave Story appears, ready to play.

Some things to know about scans:

- **Play actions** describe how a game starts: `PlayAction::file(path)` runs an executable,
  `PlayAction::uri("…")` opens a URI with the system (`steam://…`, a store's own protocol). The
  path must be the **real path on the PC**, not a sandbox path: the game is started by Questkeep,
  outside the sandbox.
- **Playtime tracking** follows the started process by default. `PlayAction.tracking` can
  change that (follow any process in the install folder, a process by name, …).
- **Games that disappear** from a scan are marked as not installed. Questkeep never deletes them:
  playtime, favorites and categories stay.
- **Errors** are shown to the user. `ProviderError::Parse("shelf.json is not valid: …")` appears
  as the sync's error message, so write it for players.
- **`log::info`/`warn`/`error`** write to Questkeep's log file, tagged with the plugin's id.
  A panic is logged too, and only stops the one call.

## 5. A store option

Stores can offer switches in their row of **Settings → Stores and accounts**. Shelf gets one:
entries marked as apps (an emulator, a mod manager) are only imported when it is on, and then as
apps rather than games.

Add the field to `ShelfEntry`:

```rust
    #[serde(default)]
    app: bool,
```

and set it in `to_game`:

```rust
        ImportedGame {
            install_dir: self.folder.clone(),
            play_action,
            app: Some(self.app),
            ..ImportedGame::installed(&self.id, &self.name)
        }
```

Then declare the option and remember its value. Provider methods take `&self`, so values that
change go into a `Cell` (or `RefCell`):

```rust
use std::cell::Cell;
use questkeep_plugin_sdk::settings::{StoreOption, StoreSettings};

#[derive(Default)]
struct Shelf {
    /// The store option "Also import apps".
    import_apps: Cell<bool>,
}

impl Provider for Shelf {
    // … id, name, is_installed as before …

    fn settings(&self) -> StoreSettings {
        StoreSettings {
            options: vec![StoreOption {
                key: "importApps".into(),
                label: "Also import apps".into(),
                hint: "Entries with \"app\": true in shelf.json are added as apps.".into(),
            }],
            credentials: None,
            notice: None,
        }
    }

    fn configure(&self, config: &serde_json::Value) {
        self.import_apps.set(config["importApps"] == true);
    }

    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        let import_apps = self.import_apps.get();
        let games: Vec<ImportedGame> = self
            .entries()?
            .iter()
            .filter(|e| import_apps || !e.app)
            .map(ShelfEntry::to_game)
            .collect();
        log::info(format!("found {} games on the shelf", games.len()));
        Ok(games)
    }
}
```

- `settings()` declares the options. Questkeep draws them as checkboxes and stores their values.
- `configure(config)` hands the store its values before every sync: a JSON object like
  `{ "importApps": true }`, or `null` when nothing was set. An option is `true` when ticked and
  missing otherwise.
- Changing an option syncs the store again.

![The Shelf store with its option](../images/tutorial-store-option.png)

## 6. Metadata, links and covers

A game page shows a description, genres, developers, links and more. Stores supply them through
`metadata`, which Questkeep calls in the background for new games (and when the user picks
**Refresh metadata**). Add more fields to `ShelfEntry`:

```rust
    /// A URL, or a file name in the `covers` folder next to shelf.json.
    cover: Option<String>,
    description: Option<String>,
    #[serde(default)]
    genres: Vec<String>,
    #[serde(default)]
    developers: Vec<String>,
    release_date: Option<String>,
    website: Option<String>,
```

A helper to find one entry:

```rust
impl Shelf {
    // … entries() as before …

    fn entry(&self, id: &str) -> Option<ShelfEntry> {
        self.entries().ok()?.into_iter().find(|e| e.id == id)
    }
}
```

And two more provider methods:

```rust
use questkeep_plugin_sdk::model::{GameLink, GameMetadata, ImportedGame, PlayAction};
use questkeep_plugin_sdk::ImageCandidate;

    fn metadata(&self, source_game_id: &str) -> Result<Option<GameMetadata>, ProviderError> {
        let Some(entry) = self.entry(source_game_id) else {
            return Ok(None);
        };
        Ok(Some(GameMetadata {
            description: entry.description,
            release_date: entry.release_date,
            developers: entry.developers,
            genres: entry.genres,
            links: entry
                .website
                .map(|url| GameLink::new("Website", url))
                .into_iter()
                .collect(),
            ..GameMetadata::default()
        }))
    }

    fn cover_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        let Some(cover) = self.entry(source_game_id).and_then(|e| e.cover) else {
            return Vec::new();
        };
        if cover.starts_with("https://") || cover.starts_with("http://") {
            vec![ImageCandidate::Url(cover)]
        } else {
            vec![ImageCandidate::File(format!("/data/covers/{cover}"))]
        }
    }
```

- **`GameMetadata`** has many optional fields (publishers, tags, features, series, age ratings,
  platforms, critic and community scores, time to beat, …). Fill what you know; Questkeep picks
  each field from the sources in the user's priority order, so a store's data mixes well with
  IGDB's.
- **`release_date`** is `YYYY-MM-DD`, `YYYY-MM` or `YYYY`.
- **Covers** are portrait images (2:3). `cover_candidates` returns places to look, best first:
  a URL Questkeep downloads, or a file the plugin can see (`/data/…`, `/plugin/…` or a read
  mount). Questkeep caches the first one that works. `background_candidates` (wide images) and
  `icon_candidates` (small square ones) work the same way.
- **Image hosts must be declared.** Questkeep only downloads an image address whose host is
  listed in `permissions.http` of the manifest; any other address is dropped. If your covers come
  from `https://example.com/…`, add `"example.com"` to `http` (the
  [example store](https://github.com/questkeep/questkeep/tree/main/examples/plugins/example-store)
  does that). Files below `/data` or `/plugin` need no host.

Also give the store a logo, shown wherever Questkeep shows store icons. It is a monochrome SVG
drawn with `currentColor`:

```rust
const ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 20h18"/><path d="M5 20V5h3v15M10 20V8h3v12M15 20l2-14 3 .5-2 13.5"/></svg>"#;

    fn icon_svg(&self) -> String {
        ICON.into()
    }
```

(The id, name, logo and shop URL are read once when the plugin loads; a reload picks up changes.)

Try it with a richer `shelf.json`:

```json
[
  {
    "id": "cave-story",
    "name": "Cave Story",
    "exe": "D:/Games/Cave Story/Doukutsu.exe",
    "folder": "D:/Games/Cave Story",
    "description": "An action-adventure about a robot who wakes up in a cave.",
    "genres": ["Platformer", "Metroidvania"],
    "developers": ["Studio Pixel"],
    "releaseDate": "2004-12-20",
    "website": "https://www.cavestory.org",
    "cover": "cave-story.png"
  },
  {
    "id": "retroarch",
    "name": "RetroArch",
    "exe": "C:/RetroArch/retroarch.exe",
    "folder": "C:/RetroArch",
    "app": true
  }
]
```

Put a `cave-story.png` into a `covers` folder next to `shelf.json`. If a game already got its
metadata before you added these fields, right-click it and choose **Refresh metadata**.

## The finished plugin

```
shelf/
├─ Cargo.toml
├─ plugin.json
├─ provider.wasm      ← built and copied
└─ src/
   └─ lib.rs
```

<details>
<summary><b>src/lib.rs</b></summary>

```rust
//! Shelf: a Questkeep store for games you list yourself in shelf.json.

use std::cell::Cell;

use questkeep_plugin_sdk::model::{GameLink, GameMetadata, ImportedGame, PlayAction};
use questkeep_plugin_sdk::settings::{StoreOption, StoreSettings};
use questkeep_plugin_sdk::{ImageCandidate, Provider, ProviderError, export_provider, log};
use serde::Deserialize;

/// The plugin's own folder (`<data>/plugin-data/shelf/` on the PC) is `/data` in the sandbox.
const SHELF_FILE: &str = "/data/shelf.json";

const ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 20h18"/><path d="M5 20V5h3v15M10 20V8h3v12M15 20l2-14 3 .5-2 13.5"/></svg>"#;

/// One game in shelf.json.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShelfEntry {
    id: String,
    name: String,
    /// The executable, as a path on the PC.
    exe: Option<String>,
    args: Option<String>,
    folder: Option<String>,
    #[serde(default)]
    app: bool,
    /// A URL, or a file name in the `covers` folder next to shelf.json.
    cover: Option<String>,
    description: Option<String>,
    #[serde(default)]
    genres: Vec<String>,
    #[serde(default)]
    developers: Vec<String>,
    release_date: Option<String>,
    website: Option<String>,
}

impl ShelfEntry {
    fn to_game(&self) -> ImportedGame {
        let play_action = self.exe.as_deref().map(|exe| PlayAction {
            args: self.args.clone(),
            working_dir: self.folder.clone(),
            ..PlayAction::file(exe)
        });
        ImportedGame {
            install_dir: self.folder.clone(),
            play_action,
            app: Some(self.app),
            ..ImportedGame::installed(&self.id, &self.name)
        }
    }
}

#[derive(Default)]
struct Shelf {
    /// The store option "Also import apps".
    import_apps: Cell<bool>,
}

impl Shelf {
    /// Reads shelf.json. A missing file is created empty, so there is something to edit.
    fn entries(&self) -> Result<Vec<ShelfEntry>, ProviderError> {
        let text = match std::fs::read_to_string(SHELF_FILE) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(SHELF_FILE, "[]\n")?;
                log::info("created an empty shelf.json in the plugin's data folder");
                return Ok(Vec::new());
            }
            Err(e) => return Err(ProviderError::Io(format!("could not read shelf.json: {e}"))),
        };
        serde_json::from_str(&text)
            .map_err(|e| ProviderError::Parse(format!("shelf.json is not valid: {e}")))
    }

    fn entry(&self, id: &str) -> Option<ShelfEntry> {
        self.entries().ok()?.into_iter().find(|e| e.id == id)
    }
}

impl Provider for Shelf {
    fn id(&self) -> String {
        "shelf".into()
    }

    fn name(&self) -> String {
        "Shelf".into()
    }

    fn icon_svg(&self) -> String {
        ICON.into()
    }

    /// There is no store client: the games come from a file, so the store is always there.
    fn is_installed(&self) -> bool {
        true
    }

    fn settings(&self) -> StoreSettings {
        StoreSettings {
            options: vec![StoreOption {
                key: "importApps".into(),
                label: "Also import apps".into(),
                hint: "Entries with \"app\": true in shelf.json are added as apps.".into(),
            }],
            credentials: None,
            notice: None,
        }
    }

    fn configure(&self, config: &serde_json::Value) {
        self.import_apps.set(config["importApps"] == true);
    }

    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        let import_apps = self.import_apps.get();
        let games: Vec<ImportedGame> = self
            .entries()?
            .iter()
            .filter(|e| import_apps || !e.app)
            .map(ShelfEntry::to_game)
            .collect();
        log::info(format!("found {} games on the shelf", games.len()));
        Ok(games)
    }

    fn metadata(&self, source_game_id: &str) -> Result<Option<GameMetadata>, ProviderError> {
        let Some(entry) = self.entry(source_game_id) else {
            return Ok(None);
        };
        Ok(Some(GameMetadata {
            description: entry.description,
            release_date: entry.release_date,
            developers: entry.developers,
            genres: entry.genres,
            links: entry
                .website
                .map(|url| GameLink::new("Website", url))
                .into_iter()
                .collect(),
            ..GameMetadata::default()
        }))
    }

    fn cover_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        let Some(cover) = self.entry(source_game_id).and_then(|e| e.cover) else {
            return Vec::new();
        };
        if cover.starts_with("https://") || cover.starts_with("http://") {
            vec![ImageCandidate::Url(cover)]
        } else {
            vec![ImageCandidate::File(format!("/data/covers/{cover}"))]
        }
    }
}

export_provider!(Shelf);
```

</details>

## Limits of the sandbox

- A call may run for **120 seconds** (scans, metadata, images) or **10 seconds** (everything
  else), and use **256 MB** of memory. A call that runs over or crashes is stopped and reported;
  the next call starts with a fresh instance (the last `configure` is replayed), so don't rely on
  state other than what `configure` sets.
- No environment variables, no command line, no stdin/stdout, no sockets, no threads. Web
  requests go through the SDK's `http` module, to declared hosts only.
- Plugin stores have no account sign-in yet; store options are switches only.

## Where to go next

- [A store for a real launcher](./Tutorial-Store-Plugin-Advanced.md): read a launcher's files from
  outside the sandbox, call a web API, install and uninstall games, categories, unit tests.
- [Store plugin API reference](./Store-Plugin-API-Reference.md): every `Provider` method and model type.
- The [`example-store`](https://github.com/questkeep/questkeep/tree/main/examples/plugins/example-store)
  in the repository.
