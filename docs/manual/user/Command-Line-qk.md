# Command line (qk)

`qk` manages your library from a terminal: list and filter games, start, install and edit them,
sync stores, sort games into categories, add playtime, and follow what happens. It is made for
your own scripts, for AI agents that look after your library (also as an [MCP server](#ai-agents-mcp)),
and for other programs that want Questkeep's data: every command can answer in JSON.

```
qk game list --installed --sort playtime --limit 10
qk play "Hollow Knight"
qk game categories "Hades" --add Roguelike
qk scan steam
qk --json game show "Hades"
```

**Questkeep has to be running.** `qk` talks to the running app (so the window, the tray and the
activity log see every change at once) and never starts it. When Questkeep isn't running, `qk`
says so and exits with code 3. It may wait in the tray.

## Getting qk

| Install | Where qk is |
|---|---|
| Windows installer | `bin\qk.exe` in Questkeep's install folder, which the installer adds to your PATH. Open a new terminal after installing. |
| Linux deb/rpm | `/usr/bin/qk` |
| Portable exe (Windows) | Download `qk_<version>_windows_x64.zip` from the [release](https://github.com/questkeep/questkeep/releases/latest) and put `qk.exe` next to the portable exe. |
| AppImage | Download `qk_<version>_linux_x86_64.tar.gz` from the release and put `qk` anywhere on your PATH. |

`qk --version` prints `qk <version> (Questkeep CLI)`. Other tools named `qk` exist; if that line
doesn't say Questkeep CLI, a different `qk` comes first on your PATH.

## Which Questkeep qk talks to

Each data folder has its own Questkeep, so `qk` first finds the data folder, the same way
Questkeep does:

1. `--data-dir <folder>` or the `QUESTKEEP_DATA_DIR` environment variable. The folder of a
   portable copy (the one with `portable.txt`) works too.
2. `portable.txt` next to `qk`: the `data` folder next to it, like a
   [portable copy](./Installation.md#portable-mode). That's why `qk.exe` goes next to the portable exe.
3. Otherwise the normal data folder (`%APPDATA%\questkeep`, `~/.local/share/questkeep`).

`qk where` shows the folder it found, how, and whether Questkeep runs there.

Only your own Questkeep answers: `qk` refuses a library pipe that a program running as another user serves. The app keeps its side bounded too: a request over 4 MiB is refused, at most 32 clients are connected at once, and a client has to say hello within 10 seconds. `qk watch` is dropped when it falls 1,000 events behind; start it again.

## Naming games

A game is named by its **ID** or its **exact name** (upper and lower case don't matter):
`qk play 78df9e6c-a45c-4543-a6b5-c3a74f9a3ebf` or `qk play "hollow knight"`. A name that matches
no game lists games whose names contain it; a name that matches several (the same game twice)
lists them with their IDs. Scripts should use IDs: `qk game list` shows them, and they never change.

Combined games (one game in several stores) have a copy per store. Commands that act on a copy
take its store: `qk play "Hades" --copy epic`.

## Commands

| Command | What it does |
|---|---|
| `qk game list [filters]` | Lists games, with stores, installed, running time, last played and ID |
| `qk game count [filters]` | Counts games |
| `qk game show <game>` | Everything about a game |
| `qk game add <exe> [--name] [--args] [--working-dir] [--cover]` | Adds a program as a game |
| `qk game edit <game> [--name] [--favorite true\|false] [--hidden true\|false] [--kind game\|app] [--status <status>\|none] [--detect-launches true\|false]` | Changes a game |
| `qk game remove <game>... [--exclude]` | Removes games; `--exclude` keeps their stores from adding them again (like **Don't import again when syncing**) |
| `qk game categories <game> [--set a,b] [--add a] [--remove b]` | Sets a game's categories (by name or ID) |
| `qk game combine <into> <other>...` | Combines games into one entry |
| `qk game separate <game> <store>` | Makes a copy its own entry again |
| `qk game prefer <game> <store>` | Plays this copy by default |
| `qk game open-folder <game>` | Opens the install folder |
| `qk play <game> [--copy <store>]` | Starts a game, as if you clicked Play |
| `qk install <game>`, `qk uninstall <game>` | Opens the game's store app (or its uninstaller) to install or uninstall it; you finish there |
| `qk running` | The games running now |
| `qk scan [store]` | Syncs all stores, or one (`qk store list` shows their IDs) |
| `qk store list` | Stores, whether their app is installed, and their accounts |
| `qk store write-categories <store>` | Gives Steam or GOG Galaxy your categories of its games (the store's app must be closed; fails otherwise) |
| `qk store restore-categories <store>` | Puts Steam's collections or GOG Galaxy's tags back as they were before categories were last written (the store's app must be closed; fails otherwise) |
| `qk exclusion list`, `qk exclusion remove <store> <store game id>` | Games kept out of the library |
| `qk category list\|create\|rename\|delete\|merge` | [Categories](./Categories.md) |
| `qk duplicates list`, `qk duplicates dismiss <game> <game>...` | Possible duplicates |
| `qk session list <game>` | A game's play sessions |
| `qk session add <game> --start "2026-11-28 20:00" --duration 1h30m` | Adds running time by hand (the start in local time, or RFC 3339) |
| `qk session edit <id> --start ... --duration ...`, `qk session delete <id>` | Changes or deletes a session |
| `qk metadata refresh <game>\|--all` | Fetches details again (in the background) |
| `qk metadata sources`, `qk metadata search <source> <text>` | Where details come from, and searching there |
| `qk metadata link <game> <source> <id>`, `qk metadata unlink <game>` | Picks the right game at a source |
| `qk view list`, `qk view games <view> [--search <text>] [--limit <n>]` | Your saved views, and the games one shows (at most n with `--limit`) |
| `qk stats` | Library statistics |
| `qk watch` | Follows what happens until you stop it (Ctrl+C): games started and stopped, syncs, changes |
| `qk info`, `qk where` | The running Questkeep, and which one qk talks to |
| `qk mcp [--read-only]` | Serves the library to AI agents, see [below](#ai-agents-mcp) |

`qk help <command>` (or `--help` after any command) lists every option.

### Filters

`qk game list` and `qk game count` take the library's [filters](./Search-and-Filters.md):

| Option | Meaning |
|---|---|
| `--search <text>` | Part of the name |
| `--store <id>` | Only this store (repeat for more) |
| `--category <name>` | Only this category (repeat for more; `none` for games without one) |
| `--installed`, `--not-installed` | Installed or not |
| `--favorite`, `--not-favorite` | Favorites or not |
| `--played`, `--never-played` | Started at least once, or never |
| `--hidden`, `--include-hidden` | Only hidden games, or hidden games too |
| `--kind games\|apps\|both` | Games (default), apps or both |
| `--sort <field>` | `name`, `last-played`, `playtime`, `date-added`, `release-date`, `play-count`, `critic-score`, `community-score`, `user-score`, `time-to-beat`, `install-size`, `completion-status`, `developer`, `publisher`, `series` |
| `--desc`, `--asc` | Order (every sort but name starts with the biggest or latest) |
| `--view <view>` | Starts from a saved view's filters and sort; the other options add to them |
| `--filter <json>` | Further filters as the library's filter group (the `filter` of `qk --json view list`) |
| `--limit <n>` | At most n games (the app stops at n; it doesn't send the rest) |

## JSON

`--json` (anywhere on the line) prints the answer as JSON: the same data Questkeep's interface
works with, field names in camelCase (`playtimeSeconds`, `lastPlayed`, `copies`, ...). Commands
that only do something print `{"ok": true}`. `qk watch --json` prints one event per line. When games are removed it prints `{"type":"gamesRemoved","ids":[…]}` once for the removal, followed by one `{"type":"gameRemoved","id":…}` per game, as before.

Errors go to stderr, as JSON with `--json`:

```json
{"error":{"code":"ambiguous","message":"2 games are named 'Doom': use an id","exitCode":6,"data":[...]}}
```

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Done |
| 1 | Questkeep reported an error (the message says which) |
| 2 | Wrong use: a missing or unknown option, an invalid value |
| 3 | Questkeep is not running |
| 4 | `qk` and Questkeep are different versions; update the older one |
| 5 | No such game, category, view or status |
| 6 | The name matches several games (or categories): use the ID |
| 7 | Needs confirmation: add `--yes` |

## Removing and deleting

`qk game remove`, `qk category delete`, `qk category merge` and `qk session delete` ask before
they act. Scripts and agents have no one to ask: without a terminal these commands stop with exit
code 7 unless you add `--yes` (`-y`).

## Activity

Changes made with `qk` appear in [Activity](./Activity.md) under **Command line**, so you can see
what a script or agent did, and filter for it with **Who**.

## AI agents (MCP)

`qk mcp` is an [MCP](https://modelcontextprotocol.io) server: AI apps such as Claude Desktop and
Claude Code start it and get tools for your library (list, show and count games, play, install,
edit, categories, play sessions, syncs, metadata, views, statistics). Like every `qk` command it
works on the running Questkeep; when Questkeep isn't running, the tools say so and the agent can
ask you to start it.

**Claude Desktop:** Settings → Developer → Edit Config, then add to `claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "questkeep": {
      "command": "C:\\Users\\<you>\\AppData\\Local\\Questkeep\\bin\\qk.exe",
      "args": ["mcp"]
    }
  }
}
```

The full path works even when the app was started before `qk` was on your PATH. On Linux use
`"command": "qk"`.

**Claude Code:**

```
claude mcp add questkeep -- qk mcp
```

Other MCP clients: run `qk mcp` as a stdio server.

- **Only looking:** `qk mcp --read-only` offers only the tools that read; nothing changes and no
  game starts.
- **Asking first:** the tools tell the client which ones change or remove things, and MCP clients
  ask you before they use them (removing games, deleting categories or play sessions, uninstalling).
- **On your screen:** playing, installing and uninstalling happen on your PC, not only in the
  library: the game or the store's app opens (Steam's install dialog, the Microsoft Store page, …)
  and you finish installs and uninstalls there. `play_game`, `install_game` and `uninstall_game` are marked as acting outside the library for this reason. Agents are told to use these only when you ask.
- **Only the first games:** `list_games` and `view_games` read only the first games (50 unless the agent asks for more, at most 5000) and report the total, so a big library doesn't flood the agent.
- **Programs:** `add_game` registers a program that `play_game` will start, with the arguments you give; agents are told to add only programs you asked for.
- **Another library:** add `"--data-dir", "<folder>"` to the arguments, e.g. for a portable copy.
- Changes an agent makes show in [Activity](./Activity.md) under **Command line**.
