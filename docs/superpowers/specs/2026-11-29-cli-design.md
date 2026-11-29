# Command line (`qk`): design

## Why

Scripts and AI agents should manage the library from a terminal, and other programs should be able to
read Questkeep's data. The CLI is that contract: human-readable output by default, `--json` for
machines, documented exit codes, no prompts that block a script.

## Goals, non-goals

- Goals: everything the app does with the library (list, show, add, edit, remove, play, install,
  scan, categories, duplicates and copies, sessions, metadata, views to read) plus a live event stream.
- Non-goals for v1: creating/arranging views, launch profiles, tools, scripts, store sign-in,
  plugins, themes, backups, settings, notifications, activity log, images.
- Anti-goals: a second process writing the database; the CLI starting Questkeep on its own; a
  public pipe protocol other programs depend on.

## Approaches considered

1. Standalone CLI on core, app reloads on outside changes: simplest, but launches lose playtime
   tracking (the tracker lives in the app) and webview store sign-ins only exist in the app.
2. **The app as the server, CLI as a thin client over a local pipe (picked).** One source of truth,
   launches/scans/events just work, an MCP server (`qk mcp`, stdio) can later sit on the same pipe.
3. Hybrid (direct reads/edits, hand launches to the app): two paths to keep consistent.

## Decisions

- **Separate binary `qk`** (crate `crates/questkeep-cli`): release builds of `questkeep.exe` are
  GUI-subsystem (no usable console), and single instance hands every start to the running app.
- **Never starts Questkeep.** No running instance: message on stderr, exit code 3.
- **Pipe per data folder.** Windows: named pipe `\\.\pipe\questkeep-<hash of the canonical data
  folder>`, DACL for the current user (and SYSTEM) only, remote clients rejected. Unix: socket
  `<data>/questkeep.sock`, mode 0600. No `-dev` suffix: the name depends on the data folder only.
- **The pipe is the instance lock.** At start, before opening the database, the app claims the pipe
  (Windows: `FILE_FLAG_FIRST_PIPE_INSTANCE`; Unix: bind, and a socket nobody answers is a leftover
  and gets replaced). If another process holds it, the app asks it who it is over the pipe, shows
  "Questkeep X (path) is already using this library" and exits.
- **Start errors are shown.** Any start failure shows a native message box (rfd) and exits; until
  now the app just did not open. A library from a newer version gets "Download update" (release
  page) and "Close". Hidden test instances (`QUESTKEEP_HIDDEN`) only log.
- **Data folder of the CLI:** `--data-dir <path>` / `QUESTKEEP_DATA_DIR` (a folder with
  `portable.txt` means its `data` subfolder), else `portable.txt` next to `qk`, else the app-data
  folder: the same rule as the app, shared code in `questkeep-ipc`.
- **Protocol (internal):** newline-delimited JSON, request `{id, method, params}`, response
  `{id, result}` or `{id, error: {code, message, data?}}`. First request is `hello` with the
  protocol version; a mismatch is exit code 4. `events.watch` turns the connection into a stream of
  `CoreEvent`s. Only the CLI's `--json` output is the stable contract.
- **Actor:** changes made through the CLI show as "Command line" in the activity log.
- **Commands:** `qk <noun> <verb>`, shortcuts `qk play`, `qk scan`. A game is named by id or exact
  name (case-insensitive); none or several matches fail with candidates. Filters map onto
  `GameQuery`. Destructive commands ask in a terminal and need `--yes` otherwise.
- **Exit codes:** 0 ok, 1 error reported by Questkeep, 2 usage, 3 not running, 4 version mismatch,
  5 not found, 6 ambiguous name, 7 confirmation needed (`--yes`).
- **Release:** `qk` ships in every installer at the app's version. Windows: `<install>\bin\qk.exe`
  (bundle resource), the NSIS hook puts `bin` on the user's PATH (removed on uninstall); only `bin`
  is on PATH so `uninstall.exe` and `questkeep.exe` are not. Linux deb/rpm: `/usr/bin/qk`
  (`externalBin`). Extra release assets for portable/AppImage users: `qk_X.Y.Z_x64.zip`,
  `qk_X.Y.Z_x86_64.tar.gz`.
- **Name:** `qk`; only small hobby tools use it. `qk --version` says "Questkeep CLI".

## Left to the builder

Table layouts of the human output, the exact flag names of `game edit`, progress output of long
commands.

## MCP server (`qk mcp`)

- **Why:** AI agents (Claude Desktop/Code and other MCP clients) manage the library through typed
  tools instead of parsing `qk` output.
- **Where:** a subcommand of `qk`, stdio transport. It is a client of the running app like every
  other `qk` command (same pipe, same data folder rule, `--data-dir` works); no HTTP server in the
  app. Questkeep not running is a tool error, not a failed server start, so the client can show it.
- **Protocol:** hand-written (no SDK, `qk` stays synchronous and small). Both eras: 2026-07-28
  (stateless: `server/discover`, protocol version in each request's `_meta`, `resultType`,
  `ttlMs`/`cacheScope` on lists, unsupported version -32022) and the 2025 handshake (`initialize`,
  `notifications/initialized`, `ping`) for older clients.
- **Tools:** one per library action of `qk`, snake_case (`list_games`, `play_game`,
  `set_game_categories`, ...), JSON Schema inputs, `structuredContent` always an object, the same
  JSON as text too. Annotations mark read-only and destructive tools; the client asks the user,
  so no `--yes`. `list_games` returns compact entries (id, name, stores, installed, running time,
  last played, favorite, categories, status) and at most `limit` (default 50) with the total;
  `get_game` returns everything. `qk mcp --read-only` offers only the read-only tools.
- **Not in v1:** `watch` (no subscriptions), opening folders (a window on the user's desktop),
  resources and prompts.
