# Game scripts

Scripts let Questkeep do something around a game: switch the audio profile before it and back
after it, show the current game on an LED display, open the game's folder. A script can run a
program or a script in PowerShell, Bash, Command Prompt or Python, and gets to know almost
everything about the game through [variables](#variables).

## The three kinds

| Kind | Runs | Typical use |
|---|---|---|
| **Pre script** ("Before the game starts") | Before a game starts | Switch a profile on, close a program |
| **Post script** ("After it closes") | After the game closes | Switch the profile back |
| **Action** ("As an action") | When you ask for it: on the game page, in the game menu or in the command bar | Open a folder, start a trainer |

Pre and post scripts run only for **games started from Questkeep** (Play, the tray, the start page,
the command bar). Games you start elsewhere are not touched.

## Who a script is for

- **Global** ("All games"): runs for every game.
- **Filtered** ("Matching games"): runs for games that match a filter, set up like the filter of an
  [automatic category](./Categories.md#automatic-categories), with a live list of the matching games.
  The filter looks at the game in your library, not at the store copy that is started.
- **Per game**: belongs to one game and is made in its [Edit dialog](#a-games-own-scripts).

## Settings → Scripts

![Settings, Scripts](../images/settings-scripts.png)

The section has three lists: **Before a game starts**, **After a game closes** and **Actions**.
Each row shows the script's name, who it is for (**Global**, **Filter**), when it runs and what it
runs, with a switch to enable it, **Edit** and a menu (**Duplicate**, **Run now for a game…**,
**Move up**, **Move down**, **Delete**). **Add pre script**, **Add post script** and **Add
action** create new ones.

**The order matters.** Scripts run from top to bottom. Drag a row by its handle, or focus it and
press **Alt+Up** / **Alt+Down**. The striped row **Game's own pre scripts** (or **post scripts**)
marks where the scripts made in each game's Edit dialog run: last among the pre scripts and first
among the post scripts, until you move it. The row says how many games have scripts of their own.

Actions are listed with the game's own first, then the global and filtered ones in list order.

## Making a script

**Add pre script** (or post script, or action) opens the script dialog.

![The script dialog](../images/script-dialog.png)

| Field | |
|---|---|
| **Name** | What the script is called in lists, notifications and "Run: …" |
| **Runs** | **Before the game starts**, **After it closes** or **As an action** |
| **For** | **All games** or **Matching games** (then **Filter…** says which). In a game's Edit dialog the script is for that game. |
| **When** (pre scripts) | **Before the game starts** or **Once the game is running** |
| **What it runs** | **Program**, **Script** or **Linked script file** |
| **Icon** (actions) | Shown on the action's button on the game page |

### What it runs

- **Program**: a **Program** (**Browse…**), **Arguments** and a **Working folder** (the game's
  install folder if empty). Under the arguments, a preview shows the full command line and working
  folder as they would be for a game you choose, with a button to copy it. Each placeholder stays
  one argument, even if its value has spaces or quotes, so don't put quotes around it.
- **Script**: write the script in the dialog, with highlighting and suggestions for the language
  and the `QK_` variables. Pick the **Runtime**, and add **Arguments for the script** if you need
  any. The script is saved in Questkeep's library (in the data folder). **Import file…** loads a
  file into the editor (it asks before replacing what's there).
- **Linked script file**: a script file on your PC that Questkeep uses where it is, so changes to the
  file count at once. **Browse…** picks it; **Run with** is chosen from the file extension and can
  be changed. **Import a copy** turns it into a normal **Script**: it opens the file dialog at the
  linked file, and you pick the file to import.

### Runtimes

Only the runtimes found on your PC are offered:

| Runtime | Needs |
|---|---|
| **PowerShell 7** | PowerShell 7 (`pwsh`) |
| **Windows PowerShell 5.1** | Comes with Windows |
| **Bash** | [Git for Windows](https://gitforwindows.org) on Windows (WSL's `bash` is not used); `/bin/bash` on Linux |
| **Command Prompt** | Windows only. The script must be a `.bat` or `.cmd` file. |
| **Python** | The Python launcher (`py`) or a Python on the PATH, on Linux `python3`. The Microsoft Store's `python` stub is ignored. |

PowerShell 7 and Windows PowerShell 5.1 are separate choices: most PCs only have 5.1. If a script's
runtime is missing when it should run, the script is skipped and Questkeep posts a warning. If no
runtime is found at all, the dialog says so; you can still run a program.

PowerShell scripts run with `-NoProfile -ExecutionPolicy Bypass`, so Windows' script policy doesn't
get in the way.

### Once the game is running

For a pre script, **When → Once the game is running** runs it when Questkeep notices that the game
is running, instead of before the start. Use it for games with **their own launcher** (a launcher
that then starts the real game): the script should wait for the real game.

Such games need their [running time tracking](./Managing-Games.md#running-time-tracking) set to the game's own
executable, as the dialog's hint says; otherwise Questkeep takes the launcher for the game.

### Advanced options

| Option | Default | Meaning |
|---|---|---|
| **Show the window** | Off | Otherwise the script runs hidden |
| **Wait until it finishes** | On for pre and post scripts, off for actions | The next step waits for the script |
| **Timeout** | 60 seconds (0: no limit) | After that, Questkeep goes on and the script keeps running |
| **Don't start the game if this script fails** | Off | A failing pre script then stops the launch |

### Trying it out

**Run now…** in the dialog runs the script as you see it, before you save it, for a game you
choose, to debug it. A popover shows what the script writes as it runs (error output in red, and
the colors scripts set with terminal color codes, e.g. PowerShell's formatted output) and then its
exit code, or why it didn't start. The run has no timeout and opens no console window;
**Stop** ends it, **Run again** runs it once more for the same game and **Copy output** copies
what it wrote. Closing the popover doesn't stop the run: **Output** next to **Run now…** shows it
again. Closing the dialog stops a run that is still going.

**Run now for a game…** in a script's menu runs the saved script for a game you choose, like a
launch would (with its options); failures show in the [notification bell](./Notifications.md).

![The output of a run from the script dialog](../images/script-run-output.png)

## Variables

Every script gets information about the game in two forms:

- **Environment variables**, like `QK_GAME_NAME`. Read them the usual way: `$env:QK_GAME_NAME` in
  PowerShell, `$QK_GAME_NAME` in Bash, `%QK_GAME_NAME%` in Command Prompt,
  `os.environ["QK_GAME_NAME"]` in Python.
- **Placeholders** like `{GameName}`, which Questkeep replaces in a program's **Arguments** and
  **Working folder** (and in a script's arguments). A placeholder is the variable's name without
  `QK_`, in capitalized words. Unknown placeholders stay as typed; values that don't exist are
  empty.

The **Variables** panel of the script dialog lists all of them with their value for a game you
choose (**Values for**). Click one to insert it at the cursor; **Env** and **{ }** switch between
the two forms.

Good to know:

- **Lists are joined with `;`**, for example `Action;Adventure`.
- **A placeholder in Arguments is always one argument**, even if the value has spaces or quotes.
  Don't put quotes around it: write `{InstallDir}`, not `"{InstallDir}"`. The script can also
  read every value from its `QK_` environment variable, which has no quoting to get wrong; for
  free text like names, prefer that.
- **Command Prompt (`cmd`) is the exception.** When the program is `cmd` or `cmd.exe`, it
  splits its command line by its own rules, so a placeholder value with `&`, `|`, `<`, `>`,
  `^`, `%`, `"`, `!` or a line break is refused and the script doesn't start. The error
  tells you to read the value from `%QK_…%` instead. The same goes for a `.bat` or `.cmd`
  script whose arguments can't be passed safely.
- **`QK_GAME_JSON`** is the path to a temporary JSON file with the complete game record (including
  description and links, which have no variable of their own) and the launch and session. Use it
  to get at everything; it is removed afterwards.

### Context

| Environment variable | Placeholder | Meaning |
|---|---|---|
| `QK_PHASE` | `{Phase}` | `pre`, `post` or `action` |
| `QK_SCRIPT_NAME` | `{ScriptName}` | The script's name |
| `QK_SCRIPT_FILE` | `{ScriptFile}` | The script's file (empty for a program) |
| `QK_DATA_DIR` | `{DataDir}` | Questkeep's data folder |
| `QK_GAME_JSON` | `{GameJson}` | The complete game record as a JSON file |

### Game

| Environment variable | Placeholder | Meaning |
|---|---|---|
| `QK_GAME_ID` | `{GameId}` | The game's id in Questkeep |
| `QK_GAME_NAME` | `{GameName}` | Name |
| `QK_SORTING_NAME` | `{SortingName}` | Sorting name |
| `QK_GAME_KIND` | `{GameKind}` | Game or app |
| `QK_STORE` | `{Store}` | The store's id |
| `QK_STORE_NAME` | `{StoreName}` | The store's name |
| `QK_STORE_GAME_ID` | `{StoreGameId}` | The game's id in the store |
| `QK_INSTALLED` | `{Installed}` | `true` or `false` |
| `QK_INSTALL_DIR` | `{InstallDir}` | Install folder |
| `QK_FAVORITE` | `{Favorite}` | `true` or `false` |
| `QK_HIDDEN` | `{Hidden}` | `true` or `false` |
| `QK_COMPLETION_STATUS` | `{CompletionStatus}` | Your completion status |
| `QK_USER_SCORE` | `{UserScore}` | Your score |
| `QK_CRITIC_SCORE` | `{CriticScore}` | Critic score |
| `QK_COMMUNITY_SCORE` | `{CommunityScore}` | Community score |
| `QK_RELEASE_DATE` | `{ReleaseDate}` | Release date |
| `QK_PLAYTIME_SECONDS` | `{PlaytimeSeconds}` | Running time in seconds |
| `QK_PLAYTIME` | `{Playtime}` | Running time as text, like `3h 2m` |
| `QK_PLAY_COUNT` | `{PlayCount}` | Number of sessions |
| `QK_LAST_PLAYED` | `{LastPlayed}` | When it was last started |
| `QK_DATE_ADDED` | `{DateAdded}` | When it was added to Questkeep |
| `QK_INSTALL_SIZE` | `{InstallSize}` | Install size in bytes |

### Lists

All joined with `;`.

| Environment variable | Placeholder |
|---|---|
| `QK_GENRES` | `{Genres}` |
| `QK_DEVELOPERS` | `{Developers}` |
| `QK_PUBLISHERS` | `{Publishers}` |
| `QK_TAGS` | `{Tags}` |
| `QK_FEATURES` | `{Features}` |
| `QK_SERIES` | `{Series}` |
| `QK_PLATFORMS` | `{Platforms}` |
| `QK_CATEGORIES` | `{Categories}` (the names of your categories for the game) |
| `QK_GAME_MODES` | `{GameModes}` |
| `QK_THEMES` | `{Themes}` |
| `QK_PERSPECTIVES` | `{Perspectives}` |
| `QK_AGE_RATINGS` | `{AgeRatings}` |

### Images

File paths of the game's images (empty if it has none).

| Environment variable | Placeholder |
|---|---|
| `QK_COVER_PATH` | `{CoverPath}` |
| `QK_BACKGROUND_PATH` | `{BackgroundPath}` |
| `QK_ICON_PATH` | `{IconPath}` |

### Launch

How the game is (or would be) started, and which store copy of a [combined
game](./Managing-Games.md#a-game-in-several-stores) that was.

| Environment variable | Placeholder | Meaning |
|---|---|---|
| `QK_LAUNCH_KIND` | `{LaunchKind}` | `file` (an executable) or `uri` (a store link such as `steam://…`) |
| `QK_LAUNCH_TARGET` | `{LaunchTarget}` | The program or address that is started |
| `QK_LAUNCH_ARGS` | `{LaunchArgs}` | Its arguments |
| `QK_LAUNCH_WORKING_DIR` | `{LaunchWorkingDir}` | Its working folder |
| `QK_LAUNCHED_COPY_ID` | `{LaunchedCopyId}` | The id of the store copy that was started |
| `QK_LAUNCHED_STORE` | `{LaunchedStore}` | Its store's id |
| `QK_LAUNCHED_STORE_GAME_ID` | `{LaunchedStoreGameId}` | Its id in the store |

### Session

Only filled for post scripts.

| Environment variable | Placeholder | Meaning |
|---|---|---|
| `QK_SESSION_SECONDS` | `{SessionSeconds}` | How long the session lasted, in seconds |
| `QK_SESSION_START` | `{SessionStart}` | When it began |
| `QK_SESSION_END` | `{SessionEnd}` | When it ended |
| `QK_GAME_RAN` | `{GameRan}` | `true` if the game really ran, `false` if it never started |

## When scripts run

- **Pre scripts** run in list order before the game's process starts. Each waits for the one before
  it (up to its timeout, if **Wait until it finishes** is on). Pre scripts set to **Once the game is
  running** run when the game is detected.
- **Post scripts** run in list order after the session ends. They run **whenever a pre script ran**,
  even if the game never started or the launch was stopped, so pairs like "profile on / profile
  off" stay balanced. Without any pre script, post scripts only run when the game ran.
- A launch is accepted right away; pre scripts, the game start and any errors continue in the
  background. Pressing Play again meanwhile does nothing.
- A game without running time tracking still runs its pre scripts; its post scripts run right after the
  game is started.
- A failing pre script (it exits with an error, can't start, or its runtime is missing) doesn't stop
  the launch, unless **Don't start the game if this script fails** is on for it.
- Actions run on their own, whenever you start them.
- After the post scripts, a [store launcher is closed](./Stores.md#closing-a-stores-launcher-after-playing)
  if you asked for that.

### When a script fails

A failure posts an error to the [notification bell](./Notifications.md) with **Open log**. The log holds
what the script wrote (output and errors). Logs are kept in the data folder, in `logs/scripts`
([where is it?](./Backups-and-Data.md#the-data-folder)).

## Using scripts

### Actions

Actions show up in three places:

- On the **game page**: up to two buttons in the row of buttons (with the icon you chose), the rest
  under **More scripts**.
- In the **game menu** (right-click): the **Actions** submenu, for one game at a time.
- In the **command bar**: **Run: {name}**.

If an action can't be run, Questkeep says **Could not run "{name}"**.

### A game's own scripts

In a game's [Edit dialog](./Managing-Games.md#scripts), the **Scripts** section lists the scripts that
belong to this game, with **Add script**, and **Scripts that apply**: every script that will run for
the game, in the order they run. A game's own pre and post scripts run where the **Game's own …
scripts** row sits in Settings → Scripts.

**Run global scripts for this game** (on by default) switches the global and filtered scripts off
for this one game; its own scripts still run.

For a [combined game](./Managing-Games.md#a-game-in-several-stores), the scripts belong to the library
entry, so they run whichever store's copy is started.

## Examples

### Switch an audio profile before and after a game

Two scripts, both **What it runs → Script** with **Runtime → Windows PowerShell 5.1**, **For →
Matching games** (a filter on a category such as "Needs EQ", say).

Pre script "EQ on":

```powershell
& "C:\Program Files\MyAudioTool\audiotool.exe" -profile "Games"
```

Post script "EQ off":

```powershell
& "C:\Program Files\MyAudioTool\audiotool.exe" -profile "Default"
```

Replace the program and its arguments with your audio program's own way to switch profiles. Since
post scripts run whenever a pre script ran, the second one also runs if the game fails to start.

### Show the game on an LED display

A pre script, **Runtime → Python**, for all games. It writes the current game and its cover to a
file that your display program reads:

```python
import json
import os

info = {
    "game": os.environ["QK_GAME_NAME"],
    "cover": os.environ["QK_COVER_PATH"],
}
with open(r"C:\LedDisplay\now-playing.json", "w", encoding="utf-8") as f:
    json.dump(info, f)
```

A post script can write an empty `{}` to the same file to clear the display.

### Open a game's install folder

An action with **What it runs → Program**:

| Field | Value |
|---|---|
| **Program** | `explorer.exe` |
| **Arguments** | `{InstallDir}` |

No quotes needed: the folder stays one argument, even with spaces in its path.
