# Publishing plugins

A plugin is shared as a **`.zip`** file: users install it from **Settings → Plugins → Install from
file…**, or from the plugin browser once the plugin is in the Questkeep plugin registry (see
[Listing in the registry](#listing-in-the-registry)). This page covers packaging, versions,
publishing to the registry and what users should know.

## Packaging

A plugin is shared as a **`.zip`** of its folder. Users install it with **Settings → Plugins →
Install from file…**, or through **Browse plugins…** after it is listed.

- `plugin.json` must be at the top of the zip, **or** inside a single folder at the top
  (`my-plugin-1.2.0.zip/my-plugin/plugin.json`). Both work; GitHub's "Download ZIP" of a
  repository has the second shape.
- Include only what the plugin needs at run time:

  | Kind | Ship | Leave out |
  |---|---|---|
  | Theme | `plugin.json`, the CSS, its fonts and images | |
  | Extension | `plugin.json`, the JavaScript and CSS, assets | `questkeep-plugin.d.ts`, sources before a build step |
  | Store | `plugin.json`, `provider.wasm` | `src/`, `Cargo.toml`, `Cargo.lock`, `target/` |

  When installing from a folder, Questkeep already skips `target/`, `node_modules/` and folders
  starting with a dot.
- At most 20,000 files and 512 MiB.

A small script keeps this repeatable. PowerShell, for a store:

```powershell
cargo build --release --target wasm32-wasip2
Copy-Item target/wasm32-wasip2/release/my_store.wasm provider.wasm
$version = (Get-Content plugin.json | ConvertFrom-Json).version
Compress-Archive -Force -Path plugin.json, provider.wasm -DestinationPath "my-store-$version.zip"
```

## Versions and updates

- Use [semantic versioning](https://semver.org) for `version`, and raise it with every release.
- Installing a zip with the same `id` **updates** the plugin; the install dialog says "Replaces
  the installed version …".
- What survives an update: the plugin's own data folder (`<data>/plugin-data/<id>/`: a store's
  `/data`, an extension's settings), the user's choice of theme and its parameter values, the
  games a store imported.
- **Never change** the plugin `id`, a theme `id` or a store `id` after release: they connect the
  user's data (games, settings, theme choice) to your plugin.
- Keep stored data readable by newer versions, or migrate it in `configure` / `activate`.
- Set `apiVersion` to `1`. Store plugins: build against the SDK tag of the oldest Questkeep
  version you support.

## A good release

- A **README** with what the plugin does, screenshots, which Questkeep version it needs, and for
  stores which folders and hosts it asks for and why.
- A **license** (MIT, like Questkeep, is a common choice).
- A **GitHub release** with the zip attached is the easiest way to distribute and to announce
  updates.
- For store plugins, the `description` should name the store or launcher, and `author` who you
  are, since both show in the install dialog.

## Listing in the registry

The plugin browser lists the plugins of the registry at
[github.com/questkeep/plugins](https://github.com/questkeep/plugins). The registry does not host
your files: each version points at a zip in your own GitHub release, and the registry pins that
zip's SHA-256 hash. Read its [CONTRIBUTING.md](https://github.com/questkeep/plugins/blob/main/CONTRIBUTING.md)
before you open a pull request.

### 1. Release the zip

1. Tag a version in your plugin repository (`v0.1.0`) and create a **GitHub release** for it.
2. Attach the zip as a release asset, named for the version, for example `bsmanager-0.1.0.zip`.
   The zip has the same shape as above: `plugin.json` at the top (or in its only folder), and
   **entry names with forward slashes** (`provider.wasm`, `theme/main.css`). Check the entry
   names of the zip you built; some Windows zip tools write backslashes.
3. The `plugin.json` inside must have the same `id` and `version` as the release.

### 2. Compute the hash and size

The registry needs the SHA-256 of the exact file you attached, in lowercase hex, and its size in
bytes:

```powershell
$zip = "bsmanager-0.1.0.zip"
(Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
(Get-Item $zip).Length
```

On Linux or macOS: `sha256sum bsmanager-0.1.0.zip` and `stat -c %s bsmanager-0.1.0.zip`. Use the
file downloaded back from the release, not the one on your disk, so you know the bytes match.

### 3. Add the entry to `versions.json`

Each release is one object. Entries are listed in ascending version order, and `version` is unique.

```json
[
  {
    "version": "0.1.0",
    "url": "https://github.com/questkeep/plugin-bsmanager/releases/download/v0.1.0/bsmanager-0.1.0.zip",
    "sha256": "<64 lowercase hex characters>",
    "size": 123456,
    "apiVersion": 1,
    "minApp": "0.7.0",
    "released": "2026-11-20",
    "notes": "First release.",
    "yanked": false
  }
]
```

| Field | Meaning |
|---|---|
| `version` | Semantic version, unique, the same as the zip's `plugin.json` |
| `url` | `https://github.com/<owner>/<repo>/releases/download/...` of the zip |
| `sha256` | 64 lowercase hex characters of the zip. The app refuses a file that does not match. |
| `size` | Size of the zip in bytes |
| `apiVersion` | The plugin API the plugin was built for: `1` |
| `minApp` | The lowest Questkeep version that can run it. Set it when the plugin needs a newer app feature; a Questkeep older than `minApp` does not offer the version. |
| `released` | Release date, `YYYY-MM-DD` |
| `notes` | Optional, short: shown as **What changed** |
| `yanked` | `true` withdraws the version (see below) |

### 4. Add `meta.json` and an icon

In the registry repository, create `plugins/<id>/` (the plugin's `id`) with:

- `meta.json`: what the browser shows. `repository` must be an `https://github.com/<owner>/<repo>`
  URL. `summary` is at most 120 characters, `description` at most 2000 plain-text characters.
  `kinds` lists `store`, `extension` and/or `theme`; `homepage` and `tags` are optional.

  ```json
  {
    "id": "bsmanager",
    "name": "BSManager",
    "summary": "One line, at most 120 characters.",
    "description": "A few sentences, plain text, at most 2000 characters.",
    "author": "Name",
    "repository": "https://github.com/questkeep/plugin-bsmanager",
    "license": "MIT",
    "tags": ["store", "beat-saber"],
    "kinds": ["store"]
  }
  ```

- `icon.svg` (preferred) or `icon.png`: square, PNG at most 256 × 256, at most 200 KB.
- `versions.json`: the entry or entries from step 3.

Open a **pull request** to [questkeep/plugins](https://github.com/questkeep/plugins) with these
files. Its CI validates the files and downloads each new version to check the hash and that the
`plugin.json` matches. A complete example, with changesets and a release workflow that prints the
`versions.json` entry for you to paste, is
[questkeep/plugin-bsmanager](https://github.com/questkeep/plugin-bsmanager), a complete real store.
To start a new plugin rather than read an example, use the
[questkeep/plugin-template](https://github.com/questkeep/plugin-template) repository: its release
workflow prints this entry too, and can open the pull request for you with a GitHub App or a
`REGISTRY_TOKEN` secret (see [Start from the template](./Plugin-Basics.md#start-from-the-template)). That pull request is described with this repository's pull request template, with
the items the workflow could check already ticked; write why your plugin needs its permissions in
`registry/permissions.md` of your repository and it goes in too.

### Review

A maintainer reviews the pull request before the plugin is listed. Expect them to check the
metadata and icon, that the zip is the one in the release, and the plugin's code and declared
permissions. Extensions run with Questkeep's rights, so they are read closely. Every listed plugin
was reviewed.

### A new version

Open a pull request that appends the new object to `versions.json` (keep the ascending order). The
registry's CI checks it the same way. Once the pull request is merged and the index is deployed,
installed copies of the plugin see the new version at their next update check: at the next start of
Questkeep, or within about 12 hours. Users then find it in the bell and in Settings → Plugins →
Updates. Nothing is installed without their confirmation. Write the version's `notes` for them: they
show as **What changed** in the update dialog.

**New permissions need a manual update.** Questkeep compares a new version with the installed one.
If it asks for anything the user has not agreed to yet (a web host, a folder the plugin can read, a
folder the user has to choose, an extension, or a second store), the update is marked **Needs your
review** and **Update all** leaves it out. The user then updates that plugin on its own through the
install dialog, which shows the new permissions. Users on a pinned older version are not offered
updates at all. Keep a release's permissions unchanged unless you need a new one, and say in the
release notes why you need it. Removing a permission never needs review.

### Yanking a version

To withdraw a version, open a pull request that sets its `yanked` to `true`. It stays in the list so
people who installed it can see what they have, but it is hidden from the browser (unless the user
ticks **Show all versions**), it is never offered as an update, and it is greyed out there.

## What users see when installing

The install dialog shows the plugin's name, version, author and description, what it brings
(stores, an extension, themes), and the permissions of its stores (folders it may read, web hosts
it may contact), together with this note:

> Plugins are third-party code. A store runs sandboxed and can only read the folders and reach
> the web hosts it declares, but the games it reports are started as programs on this computer.
> An extension is JavaScript that runs inside the app with the app's own rights. A theme is CSS
> that restyles the app. Only install plugins you trust.

Respect that trust:

- Ask for as few folders and hosts as possible.
- Extensions: never start games, delete or change games, or send data anywhere without the user
  clearly asking for it. Say in your README what the extension sends where, if anything.
- Don't collect personal data.

## Telling others

Open a discussion or issue in the [Questkeep repository](https://github.com/questkeep/questkeep)
to let others know about your plugin.
