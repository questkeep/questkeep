# Troubleshooting

## The log file

Questkeep writes what it does to a log, one file per day, the last 7 kept:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\questkeep\logs` |
| Linux | `~/.local/share/questkeep/logs` |

**Settings → About → Logs directory → Open folder** takes you there. When you
[report a problem](https://github.com/questkeep/questkeep/issues), attach the relevant part of the
log: it says which version you run and what went wrong.

For more detail, start Questkeep with the environment variable `QUESTKEEP_LOG=debug` (quit it from
the tray first).

## Stores

### A store says "Not installed on this PC"

Questkeep didn't find the store's app. It looks in the usual places (Windows registry and program
folders; on Linux also Flatpak folders of Steam, Heroic and Lutris). Start the store's app
once, then sync. Stores that aren't installed are only synced when they can read owned games
without the app (signed in, or a key).

### A game I installed or uninstalled doesn't show up

Questkeep notices installs and uninstalls by itself and syncs every 15 minutes. To sync now: the
**Sync** button → **Sync all**, or the store's own Sync button.

### Owned games are missing

- Sign in to the store (Settings → Stores and accounts). Check the sync panel for **Accounts signed
  out**.
- **Steam with an API key:** your profile's game details must be public. Signing in instead works
  with private profiles.
- **Xbox:** check that **Don't import Game Pass games** is off. Xbox lists games from your title
  history, so games you never started on PC may be missing.
- **Ubisoft:** turn on **Import Ubisoft Connect games that are not installed**.

### Signing in doesn't work

- For **Epic, GOG, Xbox and Amazon**, use **Sign in with a code instead**: sign in with your normal
  browser and paste the code.
- **Steam** can use a Steam Web API key instead.
- **EA**: tick "Remember me" when signing in.
- **Linux:** "Could not store … in the system keyring" means there is no keyring service
  (GNOME Keyring or KWallet). Install and unlock one.

### A store shows as signed out in a portable copy

The Steam, Battle.net and EA sign-ins keep a browser session in the data folder, so a portable
copy has its own. Sign in again in that copy.

## Running time isn't recorded

- Check **Record running time of games started outside Questkeep** (Settings → General) if you
  start the game elsewhere, and the same option in the game's **Edit → Running time tracking**.
- Sessions shorter than a minute are ignored when the game was started outside Questkeep.
- A game started outside Questkeep keeps running as long as any program runs from or works in its
  install folder, for example a terminal or editor opened there. Close it to end the session.
- Games started through a store are recognized by a program running from the game's **install
  folder**. If the game runs from somewhere else, create a [launch profile](./Managing-Games.md#launch-profiles)
  based on its executable.
- A launcher that keeps running after the game closes makes the session too long: add it to the
  game's **Ignored programs**.

## Covers and details

- **No cover or an ugly one:** add a SteamGridDB key (Settings → Artwork), then **Manage** →
  **Refetch artwork** in the game's menu. Or pick one: **Edit → Images → Pick image…**.
- **No description or genres:** add an IGDB key (Settings → Metadata), then **Refresh metadata for
  all games**. IGDB matches names exactly: if you renamed a game (or the store calls it something
  odd), give it its proper name and **Refresh metadata**.
- **Wrong details:** edit them (**Edit → Details**); your values stay through every refresh.
- **No time to beat:** it comes from IGDB, or from HowLongToBeat when IGDB has none. Some games are
  in neither.
- Details are downloaded in the background, a little at a time; the sync button shows the
  progress. A big library takes a while the first time.

## Updates

- **No update offered:** Questkeep checks a few seconds after starting; Settings → Updates →
  **Check for updates** checks now.
- **Portable copies** and copies started from a download don't update themselves; they link to the
  release page.

## The app

### Questkeep starts but no window appears

It was started with your computer and waits in the tray. Click the tray icon, or turn off **Start
minimized to the tray** (Settings → Window and tray).

### Starting Questkeep again does nothing

Only one Questkeep runs at a time; starting it again brings the running one to the front. If
that's a different copy, choose **Exit** in its tray menu first.

### "Another Questkeep is already using this library"

Only one Questkeep at a time can use a data folder. The message names the copy that has it open
(its version and program file): close that one (**Exit** in its tray menu), then start again. To
run two copies side by side, give one its own data folder with [portable mode](./Installation.md#portable-mode).

### "This library was last used by a newer version of Questkeep"

A newer Questkeep has opened this data folder (or you restored a backup made by one), and this
older version can't read it. **Download update** opens the release page; install the new version
and start it.

### My settings were reset

A damaged `settings.json` is replaced by the defaults so that Questkeep still starts (the log says
so). Restore your last [backup](./Backups-and-Data.md#restoring-a-backup) to get your settings back.
If you edit `settings.json` by hand, quit Questkeep first: while it runs, edits have no effect and
are overwritten.

### A plugin misbehaves

Disable it in Settings → Plugins and restart Questkeep. If the problem is gone, tell the plugin's
author. If Questkeep crashes or is unusable before you can get there, use
[safe mode](#questkeep-crashes-or-is-unusable-safe-mode).

### A page or dialog says "couldn't load"

When the data of a page or dialog can't be loaded, it shows "&lt;name&gt; couldn't load" (for example
"Game page couldn't load", or the name of a plugin page or the script editor), the reason, "The
details are in the notification bell." and a **Retry** button. Press **Retry** to load it again.
If it keeps failing, open the [notification bell](./Notifications.md) for the details, and look in the
[log file](#the-log-file).

### Questkeep crashes or is unusable (safe mode)

Safe mode starts Questkeep with **all plugins switched off** and the **default theme**, so a
plugin that crashes the app or a theme that makes it unreadable cannot get in the way. A banner
at the top says that safe mode is on, with a **Manage plugins** button. Nothing is changed or
deleted: the plugins you had switched on stay switched on (their status reads "Off (safe mode)"),
and your theme is still selected. Switch off or remove the plugin that causes the problem, choose
another theme if needed, then restart Questkeep normally.

Start it with `--safe-mode`, for example from a shortcut or a terminal:

```powershell
questkeep.exe --safe-mode
```

Questkeep also offers it by itself: when it was started and closed (or crashed) three times
within a few minutes, a message box asks whether to **start in safe mode**. Choosing **Start
normally** keeps everything as it is. If Questkeep is already running, `--safe-mode` cannot switch
it over: choose **Exit** in the tray menu first.

## Still stuck?

Open an [issue on GitHub](https://github.com/questkeep/questkeep/issues) with your Questkeep
version (Settings → About), your system, what you did, what you expected, what happened, and the
log.
