# plugin.json reference

Every plugin has a `plugin.json` at the top of its folder (or zip). It is JSON (a UTF-8 byte
order mark is fine). Unknown fields are kept and ignored.

```json
{
  "id": "my-plugin",
  "name": "My Plugin",
  "version": "1.2.0",
  "description": "What it does, in one sentence.",
  "author": "Your name",
  "icon": "icon.svg",
  "apiVersion": 1,

  "providers": [{ "wasm": "provider.wasm" }],
  "permissions": {
    "read": [{ "path": "%LOCALAPPDATA%/MyStore", "as": "/store" }],
    "http": ["api.example.com", "*.example-cdn.com"]
  },

  "extension": {
    "main": "main.js",
    "styles": ["style.css"],
    "settings": [{ "key": "greet", "label": "Say hello", "type": "toggle", "default": true }]
  },

  "themes": [
    {
      "id": "my-plugin-dusk",
      "name": "Dusk",
      "css": "dusk.css",
      "params": [
        { "key": "accent", "label": "Accent color", "type": "color",
          "default": { "light": "#0f6f96", "dark": "#6cc5e8" } }
      ]
    }
  ]
}
```

## Top level

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | 2 to 64 characters: lowercase letters, digits and `-`. Unique among installed plugins. Installing a plugin with the same id again updates it. |
| `name` | yes | Shown in Settings → Plugins and in the install dialog. |
| `version` | yes | Any text; [semantic versioning](https://semver.org) recommended. Shown to users ("Replaces the installed version 1.1.0"). |
| `description` | no | One sentence, shown in the install dialog and the plugin's row. |
| `author` | no | Shown in the plugin's row and on the cards of its themes. |
| `icon` | no | An `.svg` or `.png` file in the plugin folder, shown in the plugin's row and the install dialog. See [Icon](#icon). |
| `apiVersion` | yes | `1`. A plugin made for a newer API version than the app supports is refused with a message. |
| `providers` | no | The plugin's stores. See [stores](#stores). |
| `permissions` | no | What the stores may reach. See [permissions](#permissions). |
| `extension` | no | JavaScript for the app window. See [extension](#extension). |
| `themes` | no | Themes. See [themes](#themes). |

All paths in `plugin.json` are relative to the plugin folder, use forward slashes, and must stay
inside the folder (no `..`, no absolute paths, no drive letters).

## Icon

`icon` is optional. It names an `.svg` or `.png` file in the plugin folder, for example
`"icon": "icon.svg"` or `"icon": "img/logo.png"`. It is shown at the start of the plugin's row in
Settings → Plugins and in the install dialog; a plugin without one shows a generic icon.

Use a square image, such as an SVG with a square `viewBox` (`0 0 64 64`), so it fills its place.

Questkeep checks the icon when the plugin is installed or reloaded, and refuses the plugin with a
message if:

- the path is absolute or leaves the plugin folder, or does not end in `.svg` or `.png` (the case of
  the extension does not matter);
- the file is missing or larger than 200 KB;
- a `.png` file is not really a PNG image;
- an `.svg` file is not UTF-8 text, or contains `<script`, an event-handler attribute such as
  `onclick=`, or `javascript:`.

The icon is only ever shown as an image, never as markup, so it cannot run code. Older Questkeep
versions ignore the field, so a plugin that adds an icon needs no `minApp`.

The plugin's icon is not the one in the plugin browser: a registry listing has its own icon, see
[Listing in the registry](./Publishing-Plugins.md#listing-in-the-registry).

## Stores

```json
"providers": [{ "wasm": "provider.wasm" }]
```

| Field | Meaning |
|---|---|
| `wasm` | A WebAssembly component built with `questkeep-plugin-sdk` for `wasm32-wasip2`. Installing fails with "build it first" when the file is missing. |

Each component is one store. The store's id (`Provider::id`) must be the plugin's id or start
with it and `-`, and must not be taken by another store. See the
[Store plugin API reference](./Store-Plugin-API-Reference.md).

## Permissions

Only stores use permissions; extensions and themes are not limited by them.

```json
"permissions": {
  "read": [
    { "path": "%LOCALAPPDATA%/MyStore", "as": "/store" },
    { "path": "~/.config/mystore", "as": "/store-linux" }
  ],
  "http": ["api.example.com", "*.example-cdn.com", "http://localhost"]
}
```

### `read`

Folders the stores may read, mounted read-only in the sandbox.

| Field | Meaning |
|---|---|
| `path` | A folder on the PC. `%NAME%` is replaced by the environment variable `NAME` (`%%` is a literal `%`); a leading `~` is the home folder. |
| `as` | Where the store sees it: an absolute path such as `/store`. Not `/plugin`, `/data` or below them; each entry needs its own, also among the `folders` entries. |

A folder that does not exist, or that uses a variable that is not set, is not mounted. Use that
to declare a folder per system and check in the store which one exists.

A folder that **is, contains or lies in Questkeep's data folder** (or its `plugins` or
`plugin-compiled` folders) is never mounted: Questkeep skips it, logs it and lists it in the
plugin's details under "Folders the plugin does not get". This also applies to chosen folders and
`folders` defaults. The whole-drive `filesystem: "read"` is not affected.

Besides these, every store sees `/plugin` (the installed plugin, read-only) and `/data` (its own
folder `<data>/plugin-data/<id>/`, read-write).

### Broad access

```json
"permissions": {
  "filesystem": "read",
  "registry": "read",
  "launcher": { "processNames": ["steam.exe"], "uriSchemes": ["steam"] },
  "login": {
    "title": "Sign in to Example",
    "url": "https://auth.example.com/login",
    "domains": ["example.com"],
    "capture": { "param": "code", "urlPrefix": "https://auth.example.com/done" },
    "script": "login.js",
    "session": { "url": "https://www.example.com/account", "script": "session.js", "renewUrl": null }
  }
}
```

| Field | Meaning |
|---|---|
| `filesystem` | `"read"`: every file of the PC, read-only, below `/host` (Windows: `C:\Games` is `/host/c/Games`). Shown in the install dialog as "Can read every file on this PC". |
| `registry` | `"read"`: the registry host functions (Windows). |
| `launcher.processNames` | Executable names Questkeep may close after a game (when the user enabled "Close launcher after playing") and press keys in when the user picks an add-game option with launcher keys. Without it the store has no launcher process and no keys are pressed. |
| `launcher.uriSchemes` | The link schemes the store's play, install, uninstall and launcher actions open (`curseforge`): lowercase names without the colon, matching `[a-z][a-z0-9+.-]*`. A link action of a plugin store (play, install, uninstall, launcher) opens only with a scheme listed here or with `https` (https links always open); any other link is refused when it is opened, with "Could not open '&lt;link&gt;': &lt;reason&gt;". `shell:` and `ms-…` links are never available to plugins, and neither are `file:` links, network paths and plain file paths. `launcher` may hold only `uriSchemes`. Schemes that open files, run scripts, search the PC or change settings are refused when the manifest is checked: `file`, `javascript`, `vbscript`, `data`, `blob`, `about`, `search`, `search-ms`, `shell`, every `ms-…` scheme, `mk`, `its`, `res`, `hcp`, `help`, `jar`, `smb`, `nfs`, `ftp`, `sftp`, `telnet`, `ssh`, `ldap`, `mailto`, `tel`, `callto`, and `http`/`https` (web links need no declaration). The install dialog lists the schemes as "May open these kinds of links". |
| `login` | The sign-in window: `title`, `url`, `domains` (hosts the windows may visit, subdomains included; any other navigation is blocked), an optional `capture` (`param` of the redirect to `urlPrefix`), `userAgent`, a `script` file, and a website `session` (`url`, `script`, optional `renewUrl`). Every address must be https on one of the `domains`. |

Everything a store reads can only leave the PC through its `http` hosts and sign-in `domains`,
which the install dialog lists; the plugin registry reviews them (no wildcards or shared-hosting
domains). Updates that add any of these (including a link scheme) are never installed by "Update all". Older Questkeep
versions ignore these fields: set `minApp` in the registry.

### `folders`

Folders the **user** chooses. Declare one when the plugin needs a folder whose place differs per
PC or per user, such as a game manager's instances folder or a library of ROMs. The manifest says
what the folder is. The user is asked for it in the install dialog, so declare a sensible `default`
(most users keep it) and write the `hint` for that dialog. The user can change the choice later in
**Settings → Plugins** (the plugin's **Folders** block). What the user sees is described in
[Folders a plugin asks for](../user/Using-Plugins.md#folders-a-plugin-asks-for).

```json
"permissions": {
  "folders": [
    { "key": "instances", "label": "BSManager instances folder",
      "hint": "The folder that contains your Beat Saber instances.",
      "as": "/instances", "default": "~/BSManager/BSInstances" }
  ]
}
```

| Field | Required | Meaning |
|---|---|---|
| `key` | yes | 1 to 32 lowercase letters, digits and dashes. Unique within the plugin. Names the choice in `plugins.json`. |
| `label` | yes | What the folder is. Shown in the install dialog and in Settings → Plugins. Must not be blank. |
| `hint` | no | One sentence of help under the label, in the install dialog and in Settings → Plugins. |
| `as` | yes | Where the stores see the folder: an absolute path such as `/instances`. The same rules as `read` apply (not `/plugin`, `/data` or below them), and the name must be unique across `read` and `folders`. |
| `default` | no | The folder used until the user chooses one, shown as **Default: &lt;path&gt;** in the install dialog. `%NAME%` (an environment variable) and a leading `~` (the home folder) are expanded, as in `read` paths. Must not be blank when given. |
| `write` | no | `true` lets the plugin change files in the folder (default: read-only). The install dialog and Settings → Plugins say so. Meant for `write_categories`. |

The folder a store sees is the user's choice, or else the expanded `default`:

- It is mounted **read-only** at `as` (read-write with `write`), and only when that folder exists. Otherwise nothing is
  mounted: the stores see no `/instances`, the same as for a missing `read` folder, and
  Settings → Plugins says "This folder was not found, so the plugin cannot see it."
- If `default` uses a variable that is not set, the default counts as not set, and Settings →
  Plugins shows "Not set" until the user chooses a folder.
- The user can only choose an existing folder. Questkeep refuses its own data folder, a folder
  inside it, a folder that contains it, and the plugin's own installed folder.

The manifest is checked when the plugin is installed or reloaded. These are refused: a `key` that
is not valid or used twice, a blank `label` or `default`, and an `as` that is not valid or is used
twice (among `read` and `folders` together).

Paths the stores return below a folder's `as` are translated to the real path on the PC; see
[Paths below a mount](./Store-Plugin-API-Reference.md#paths-below-a-mount).

**Older Questkeep versions ignore `folders` without a message**, so the plugin would start there
without the folder. A plugin that needs it sets `minApp` on the version in its registry entry, to
the first Questkeep version with this feature (see [Listing in the registry](./Publishing-Plugins.md#listing-in-the-registry)).
`apiVersion` stays `1`.

### `http`

Hosts the stores may send requests to through the SDK's `http` module.

| Entry | Allows |
|---|---|
| `api.example.com` | https to exactly that host |
| `*.example.com` | https to every subdomain of `example.com` |
| `http://localhost` | plain http (and https) to that host |
| `http://127.0.0.1:8080`, `http://[::1]:9000` | plain http to that address, on that port only |

Plain `http://` rules are only for this PC and the local network: `localhost`, loopback
addresses, private IPv4 ranges (`10.x`, `172.16–31.x`, `192.168.x`), `::1` and `fc00::/7`. The
port is optional. A `http://` rule for an internet host is refused when the plugin is loaded; use
https there.

Image addresses (covers, backgrounds, logos, icons, news images, achievement icons) are used only
when their host is listed in `http`. Declare the hosts of your images too.

Redirects are not followed. Answers can be up to 16 MB; requests time out after 20 seconds.

### Resource limits

Each plugin instance is limited: 256 MiB of memory, 16 memories, 32 tables, 100,000 table
elements and 64 instances. Normal plugins stay far below this.

## Extension

```json
"extension": {
  "main": "main.js",
  "styles": ["style.css"],
  "settings": [ … ]
}
```

| Field | Meaning |
|---|---|
| `main` | The ES module Questkeep imports into its window. It exports `activate(api)`. |
| `styles` | Optional. Style sheets loaded with the extension and removed with it. |
| `settings` | Optional. Settings the app draws in Settings, on a page named after the plugin (group **Plugins**). |

### Declared settings

| Field | Meaning |
|---|---|
| `key` | The key for `api.settings.get(key)`. Unique within the plugin. |
| `label` | The control's label. |
| `hint` | Optional. A line of help under it. |
| `type` | `toggle`, `text`, `number`, `select` or `color`. |
| `default` | Optional. Used until the user changes the value. |
| `min`, `max`, `step` | `number` only. |
| `options` | `select` only: `[{ "value": "…", "label": "…" }]`. |

| `type` | Control | Value |
|---|---|---|
| `toggle` | Checkbox | `true` / `false` |
| `text` | Text field | string |
| `number` | Number field | number |
| `select` | Dropdown | one of the option values |
| `color` | Color picker and hex field | `#rrggbb` |

Entries without a key, label or known type are left out, as are repeated keys and selects
without options. A default that doesn't fit the type falls back to the type's own default.

See the [Extension API reference](./Extension-API-Reference.md).

## Themes

```json
"themes": [
  {
    "id": "my-plugin-dusk",
    "name": "Dusk",
    "description": "Optional.",
    "css": "dusk.css",
    "params": [ … ],
    "preview": { "light": ["#bg", "#surface", "#text", "#accent"], "dark": [ … ] }
  }
]
```

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | The value of `data-theme`: 2 to 64 lowercase letters, digits and dashes. The plugin's id or starting with it and `-`; not the id of a built-in theme, not starting with `user-`. |
| `name` | yes | Shown in the theme picker, as written. |
| `description` | no | A line under the name. |
| `css` | yes | The theme's CSS file, at most 1 MiB. |
| `params` | no | Options for the user. See [parameters](./Theme-Reference.md#parameters). |
| `preview` | no | Four hex colors per mode for the picker's swatches: background, surface, text, accent. Computed from the CSS when missing. |

A theme entry that is invalid is skipped and reported in the plugin's row; the plugin's other
themes still load. See the [Theme reference](./Theme-Reference.md).

## Checking a manifest

Questkeep checks `plugin.json` when installing and reloading and says exactly what is wrong, for
example:

- "plugin.json is not valid: expected `,` or `}` at line 7 column 3."
- "The plugin's store file "provider.wasm" is missing. If this is a plugin's source folder,
  build it first."
- "Two folder permissions use the same name "/store"."
- "The web permission "https://api.example.com/v1" is not valid: use a host name such as
  api.example.com or *.example.com."
