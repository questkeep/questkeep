# Debugging plugins

Where to look when a plugin doesn't do what you expect.

## First stop: Settings → Plugins

Each plugin's row shows its state:

| State | Meaning |
|---|---|
| **Loaded** | Everything is running. |
| **Disabled** | Turned off by the user; files are kept. |
| **Failed to load** | The plugin, a store or the extension could not start. The row says why. |

- **"Extension failed: …"** means `main.js` could not be imported or `activate` threw. The
  message is the error's text.
- **"Theme "…" could not be loaded: …"** lists theme problems (bad id, missing file, file too
  large), one line per theme.
- **Details** shows the source folder, the plugin's stores and the permissions it was given.
- **Reload** copies the source again; **Reload on change** does that on every save. If the source
  folder was moved or deleted, the row says so.

Errors in `plugin.json` are shown when installing or reloading, with the line and column for
JSON mistakes.

## The log file

Questkeep writes a log to `<data>/logs/questkeep.<date>.log` (one file per day, the last 7 are
kept). **Settings → About** has a button that opens the logs folder.

Store plugins write to it with `log::info(…)` and friends. Lines carry the plugin's id:

```
INFO questkeep_plugins::wasm: found 3 games on the shelf plugin="shelf"
```

The log also has what goes wrong around your store: a call that ran over its time, a panic
("the plugin panicked: …"), a folder permission that was skipped, an image path outside the
plugin's folders.

By default the log has `info` and above. For more, start Questkeep with the environment variable
`QUESTKEEP_LOG` set, for example to also see every web request a store makes:

```powershell
# Windows (PowerShell)
$env:QUESTKEEP_LOG = "info,questkeep=debug,questkeep_core=debug,questkeep_plugins=debug"
& "C:\path\to\questkeep.exe"   # where Questkeep is installed
```

```sh
# Linux
QUESTKEEP_LOG="info,questkeep=debug,questkeep_core=debug,questkeep_plugins=debug" questkeep
```

Quit Questkeep from the tray first: a second start only brings the running copy to the front.

## The Activity page

Without opening the log, **Activity** (Ctrl+Shift+A, or **Activity** on your plugin in
Settings → Plugins, which filters it to your plugin) shows what users see of your plugin:

- **Library**: every change your plugin made to games (a store's syncs, an extension's
  `api.invoke` calls), with each field's value before and after;
- **System**: your plugin being installed, updated, turned on and off, reloaded or failing to load;
  a store's web requests per host and its `warn`/`error` log lines.

See [Activity](../user/Activity.md) in the user manual.

## The developer tools (extensions and themes)

Extensions log to the **window's console** (`api.log.*`, `console.*`, uncaught errors), and
themes are best inspected with the element inspector. Both need the developer tools of the
app's web view.

**Windows.** Questkeep's window is a WebView2. Start Questkeep with remote debugging turned on:

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9222"
& "C:\path\to\questkeep.exe"
```

Then open `edge://inspect` in Microsoft Edge (or `chrome://inspect` in Chrome), add
`localhost:9222` under "Configure…" if it is not listed, and click **inspect** under Questkeep.
You get the full developer tools: console, elements, network, sources with breakpoints.

**Development builds** (built from source with `pnpm dev`) have the developer tools built in:
press Ctrl+Shift+I in the window.

What to look at:

- **Console:** messages prefixed with your plugin id, and errors thrown in your handlers (they are
  caught and logged so the app keeps working).
- **Sources:** your plugin's files are served from the `qkplugin` scheme; set breakpoints there.
  The path carries a load counter, so it changes with every reload.
- **Elements:** `<html data-theme="…" data-scheme="…">` and the `--qk-param-*` values; the
  active theme's CSS is in `<style id="qk-theme">`.

## Common problems

### Stores

| Symptom | Likely cause |
|---|---|
| "The plugin's store file … is missing" | Not built, or the `.wasm` was not copied to the path in `providers[].wasm`. |
| "invalid store component" in the log | Built for the wrong target. Use `--target wasm32-wasip2` with the SDK's `export_provider!`. |
| The store is listed but never synced | `is_installed()` returns `false` (its default checks `launcher()`). Return `true` for stores without a client. |
| A read folder is empty / missing | The `path` doesn't exist on this PC or uses a variable that isn't set; the log says "skipped a folder permission". Check `%VAR%` spelling, and remember each mount needs its own `as`. |
| "network error: the plugin has no permission to request …" | The host is not in `permissions.http` (exact host, or `*.domain` for subdomains). "may only be requested over https" means the URL is `http:` but only https is declared. |
| A redirect answer (`301`/`302`) | Redirects are not followed: request the final URL. |
| Games start nothing / the wrong thing | Play actions need real paths on the PC, not sandbox paths like `/store/…`. |
| Playtime is not tracked for a URI launch | Questkeep waits 90 s for a process in the install folder: set `install_dir`, or use `TrackingMode::Name` with the executable's file name. A game run by a shared program (Java, an emulator) that starts it in its folder: `TrackingMode::CommandLine` with that folder. |
| A setting has no effect after a timeout | After a call is stopped, the store starts fresh with the last `configure` replayed: keep state only from `configure`. |
| Covers don't appear | Image file candidates must be under `/plugin`, `/data` or a read mount; URLs must be reachable. Covers are fetched in the background, give it a moment. |
| Metadata is not refreshed after a change | Metadata is fetched once for new games. Right-click a game → **Refresh metadata**. |

### Extensions

| Symptom | Likely cause |
|---|---|
| "Extension failed: … does not provide an export named activate" | `main.js` must `export function activate(api)`. |
| "Extension failed: Failed to fetch dynamically imported module" | A syntax error in a module, or an import path that doesn't exist. Relative imports need the `.js` extension. |
| A menu entry never appears | The `items` function threw, or returned items without `label`/`onSelect`. Check the console. |
| Old code still runs after a change | **Reload on change** is off, or you edited the installed copy in the data folder instead of the source. |
| Styles leak or clash | Prefix your class names; use the `--qk-*` variables instead of fixed colors. |

### Themes

| Symptom | Likely cause |
|---|---|
| The theme is not in the picker | Its entry was skipped: see the plugin's row in Settings → Plugins. |
| Nothing changes | Selectors must use the theme's **id** from `plugin.json`, not its name: `:root[data-theme="my-plugin-dusk"]`. |
| One mode looks unthemed | The `[data-scheme="light"]` or `[data-scheme="dark"]` rule is missing. |
| An image or font does not load | Paths are relative to the CSS file; `@import` is not supported. |
| The layout breaks after an update | A rule uses the app's class names, which may change. Prefer variables. |

## Still stuck?

Open an [issue](https://github.com/questkeep/questkeep/issues) with the plugin's `plugin.json`,
what you expected, what happened, and the relevant lines of the log.
