# Starting games from outside Questkeep

Every game has a link and a command line that start it, so a Stream Deck button, a desktop
shortcut, Steam's "Add a non-Steam game" or another launcher can start it through Questkeep (with
your launch profiles, game scripts and running time tracking, as if you clicked Play).

Desktop and Start menu shortcuts that Questkeep creates use this command line too, see
[Shortcuts](./Managing-Games.md#shortcuts).

To manage the library from a terminal or a script (list, edit, sync, add playtime, ...), use
[qk, the command line](./Command-Line-qk.md).

## Getting a game's link

On the [game page](./Game-Page.md), the **Details** card ends with **Game ID**. The copy button next to
it opens a menu:

- **Copy ID**: the game's ID, e.g. `78df9e6c-a45c-4543-a6b5-c3a74f9a3ebf`. It never changes, also
  when you rename the game or combine it with another one.
- **Copy start link**: `questkeep://start/<id>`, for anything that opens links (a Stream Deck
  "Website" action, a browser bookmark, another launcher).
- **Copy start command**: the Questkeep program with `--start <id>`, for shortcuts and tools that
  run a program (Steam's non-Steam games: the part in quotes is the target, the rest the launch
  options).

![The Game ID row and its copy menu](../images/game-id.png)

## Links

| Link | What it does |
|---|---|
| `questkeep://start/<id>` | Starts the game with its default launch profile |
| `questkeep://start/<id>?profile=<profile id>` | Starts it with that launch profile |
| `questkeep://show/<id>` | Opens the game's page |
| `questkeep://search/<text>` | Opens [Find a game](./Search-and-Filters.md#find-a-game-ctrlk) with that text (spaces as `%20`) |

Questkeep registers itself for `questkeep://` links each time it starts, the installed app and
the portable one alike; if you use both, the one you started last opens links. Uninstalling
Questkeep removes the registration.

## Command line

```
questkeep.exe --start <id>
questkeep.exe --start <id> --profile <profile id>
questkeep.exe --show <id>
questkeep.exe --search "hollow knight"
```

A link works as an argument too: `questkeep.exe questkeep://show/<id>`.

## What happens

- If Questkeep is already running, it takes the request; no second copy starts.
- If not, it starts. For a start link it stays in the tray (with a tray icon), and the window
  follows your "while a game runs" setting from
  [Settings → Window and tray](./Settings-Reference.md#window-and-tray). A page or search link opens
  the window.
- **A start link only starts installed games, with their own play action.** A game that is not
  installed, or an ID Questkeep doesn't know, opens the game's page instead. Links never install
  or uninstall anything, so a link on a web page (your browser asks before opening it) can't do
  more than start a game you already have.
