# Building from source

## Requirements

| | Windows | Linux |
|---|---|---|
| [mise](https://mise.jdx.dev) | `winget install jdx.mise` | `curl https://mise.run | sh` (macOS: `brew install mise`) |
| Rust, Node.js, pnpm | installed by `mise install` from `mise.toml` | installed by `mise install` |
| C/C++ toolchain | Visual Studio Build Tools with the **C++ workload**, see below | `build-essential` |
| System libraries | WebView2 (part of Windows 10/11) | The [Tauri prerequisites](https://tauri.app/start/prerequisites/) (`libwebkit2gtk-4.1-dev`, `librsvg2-dev`, …) plus `libdbus-1-dev` and `pkg-config` |

`mise install` also adds the Rust components (clippy, rustfmt) and the `wasm32-wasip2` target the example store plugin needs. Activate mise in your shell first ([instructions](https://mise.jdx.dev/getting-started.html#activate-mise)).

**Windows:** mise cannot install the Visual Studio Build Tools. In an administrator terminal:

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools --exact --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

## Get it running

```sh
git clone https://github.com/questkeep/questkeep.git
cd questkeep
pnpm install
pnpm dev        # runs the app in development mode, with hot reload for the UI
```

A development build has the web developer tools (Ctrl+Shift+I) and uses the same data folder as
an installed Questkeep. To keep your real library out of it, put an empty `portable.txt` next to
`target/debug/questkeep.exe`: the app then uses `target/debug/data`.

> **Windows:** run cargo from PowerShell or cmd, not Git Bash. Git Bash's `link` shadows MSVC's
> `link.exe` and the build fails.

## Commands

| Task | Command |
|---|---|
| Install JS dependencies | `pnpm install` |
| Run in development mode | `pnpm dev` |
| Build a release bundle | `pnpm build` |
| **All quality gates** | `pnpm check` |
| Format, then check | `pnpm fix` |
| Remove stale build output (needs `cargo install cargo-sweep`) | `pnpm clean:stale` |
| Add a changeset | `pnpm changeset add <major\|minor\|patch> <type> "summary"` |
| Show the next version | `pnpm changeset status` |
| List installed Steam games (dev tool) | `cargo run -p questkeep-store-steam --example scan_steam` |
| Build the example store plugin | `examples/plugins/example-store/build.ps1` |

UI-only commands run from `ui/`: `pnpm lint`, `pnpm format`, `pnpm test`, `pnpm typecheck`.

`pnpm check` runs, in order: rustfmt, clippy (`-D warnings`), `cargo test --workspace`, oxfmt,
oxlint, `tsc --noEmit`, vitest and the release-script tests. CI runs the same on Windows and
Ubuntu and then builds the app. Run it before every commit.

Cargo never cleans `target/` by itself, so it keeps every old build and can grow to hundreds of
GB. With [cargo-sweep](https://github.com/holmgr/cargo-sweep) installed, `pnpm check` ends by
removing build output of uninstalled toolchains and anything no build used for 7 days, in
`target/`, `target/agent`, `target/hidden` and the example store's build folder; run
`pnpm clean:stale` to do only that. Debug builds also keep debug info small: file and line
numbers for Questkeep's own crates, none for dependencies.

## Release builds

`pnpm build` produces the installers in `target/release/bundle/`: NSIS and MSI on Windows,
AppImage, deb and rpm on Linux. Updater artifacts (signed for auto-update) are only produced by
the release workflow, which has the signing key; local builds don't need it. See
[`docs/RELEASING.md`](https://github.com/questkeep/questkeep/blob/main/docs/RELEASING.md).

The Windows release build also writes debug symbols, `questkeep.pdb` and `qk.pdb` (line tables
for crash dumps; the exes themselves stay without debug info). They are attached to each GitHub
release next to the installers.

## Debugging the running app

- Logs: `<data>/logs/`, more detail with `QUESTKEEP_LOG=debug`.
- On Windows, setting `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`
  before `pnpm dev` exposes the page through the Chrome DevTools protocol at
  `http://127.0.0.1:9222/json`: screenshots, console, and
  `window.__TAURI_INTERNALS__.invoke(…)` for calling commands from scripts.
- `scripts/dev-hidden.ps1 -Portable` starts a hidden development instance with throwaway data,
  for automated testing without a window. With `-Demo` it shows a made-up library instead
  (for screenshots), see
  [`docs/screenshots.md`](https://github.com/questkeep/questkeep/blob/main/docs/screenshots.md).
- Debug builds have a **Developer** section in Settings (for example to generate a large fake
  library for performance checks).

## Next

- [Architecture](./Architecture-Overview.md): how the pieces fit together.
- [Contributing](./Contributing.md): conventions and how changes get in.
