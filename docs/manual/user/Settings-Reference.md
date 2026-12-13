# Settings reference

**Settings** (the gear in the title bar) has a list of pages on the left, grouped under **App**,
**Library**, **System** and **Plugins**; one page is shown at a time. The search box next to the title finds pages and settings by name: results drop down under it, the arrow keys move through them, Enter opens one, and the setting flashes on its page. Most settings take effect immediately.
Plugins with settings add a page of their own, named after the plugin, in the **Plugins** group below
**System**. In the plugin list, a plugin with settings has a **Settings** button that opens its page.

**App:** [General](#general) · [Appearance](#appearance) · [Window and tray](#window-and-tray)

**Library:** [Stores and accounts](#stores-and-accounts) · Organizing ([Categories](#categories),
[Combined groups](#combined-groups), [Completion statuses](#completion-statuses)) · [Artwork and metadata](#artwork) ·
[Price comparison](#price-comparison) · [Scripts](#scripts)

**System:** [Plugins](#plugins) · [Backups](#backups) · [Activity](#activity) · [Updates and about](#updates)

## General

| Setting | Default | Meaning |
|---|---|---|
| **Language** | System language | English, Deutsch, Français, Italiano, Español, Português |
| **Syncing** | | |
| Scan stores when the app starts | On | |
| Notice games installed or uninstalled in the store apps | On | Watches the stores' install folders and syncs a store when a game appears or disappears |
| Sync stores automatically | Every 15 minutes | Off, every few minutes, or every hour. Runs in the background without a message, and waits while a game is running |
| Download missing covers | On | |
| Download store metadata | On | Descriptions, genres, release dates, backgrounds |
| Shortcuts for newly installed games | Don't create | **Don't create**, **On the desktop**, **In the Start menu** or **On the desktop and in the Start menu**. Only for games that become installed from then on (a store's very first sync doesn't count), not for apps or hidden games; the shortcuts go away when the game is uninstalled. For games you already have, use [Create shortcuts](./Managing-Games.md#shortcuts) |
| **Running time** | | |
| Record running time of games started outside Questkeep | On | See [running time tracking](./Game-Page.md#running-time-tracking) |
| **Notifications** | | See [Notifications](./Notifications.md) |
| Show system notifications while Questkeep is in the background | On | Errors and warnings, while the window is minimized or in the tray. They always stay in the bell |
| **Start and statistics pages** | | |
| Show the start page | On | **Home** in the sidebar |
|  Show the background of the game started last | On | Its background image, faded and blurred, behind the start page |
|  Show the recently started games | On | The first shelf of the start page |
|  Show the recently added games | On | The second shelf of the start page |
|  Show the statistics | On | The running time chart and installs per store on the start page. With all four off the start page is empty |
| Show the statistics page | On | **Statistics** in the sidebar |
| When Questkeep opens, show | Start page | The start page, one of your views, or the page you had open last |
| **Sorting** | | |
| Ignore words at the start of names when sorting | On | "The Witcher" sorts under W |
| Words to ignore | The, A, An | Add words for other languages ("Der", "Die", "Le", …) |

## Window and tray

See [Tray and startup](./Tray-and-Startup.md).

| Setting | Default | Meaning |
|---|---|---|
| **Startup and closing** | | |
| Close to the tray instead of quitting | On | |
| Minimize to the tray | Off | |
| Start Questkeep when I sign in to my computer | Off | |
| Start minimized to the tray | On | Only when started with your computer |
| **Title bar** | | |
| Quick access | Add a game… | The entries shown at the top of the **+** (Add game) menu, above its submenus (see [Stores](./Stores.md#buying-games-activating-keys-and-price-comparison)). The dropdown shows how many there are; its popup lists the chosen ones under **In the menu** (drag to reorder, or Alt+Up / Alt+Down on the focused entry; **✕** removes one) and every entry below, by submenu, with a checkbox (arrow keys move, Right / Left open and close a submenu, Space checks). They stay in their submenus too |
| **Tray** | | See [Tray and startup](./Tray-and-Startup.md) |
| Tray icon | Questkeep logo | Switch between the Questkeep logo and a game controller (both shown on the buttons) |
| Quick launch rows | 3 | 1 to 3 rows of four entries; entries that do not fit are in a **More** menu behind the last tile |
| Quick launch | All store launchers | **Edit…** opens the list of store launchers and apps the tray popup's strip shows: drag to reorder (or Alt+Up / Alt+Down on the focused entry), remove, **Add to quick launch**, **Reset to all store launchers** |
| **When a game starts** | | Only for games started from Questkeep |
| When a game starts | Do nothing | **Do nothing**, **Minimize Questkeep** or **Hide Questkeep to the tray**. It happens when Questkeep sees the game running, not on Play, so a store's sign-in or update prompt isn't hidden. Hiding to the tray never quits Questkeep, so running time keeps being tracked |
| Bring Questkeep back when the game closes | Off | Without taking focus; with several games running, after the last one closes. Needs a choice other than Do nothing |
| **After playing** | | |
| Wait before closing store launchers | 60 seconds | Gives cloud saves time to finish |
| Don't close launchers after sessions shorter than | 2 minutes | Which launchers are closed is set per store, see [Stores](./Stores.md#closing-a-stores-launcher-after-playing) |

## Appearance

Mode (System, Light, Dark), the theme, its options and the theme editor. See
[Appearance and themes](./Appearance-and-Themes.md).

## Stores and accounts

One row per store: status, **Sign in** / **Sign out**, **Sync**, options, and a handle to reorder
the stores. See [Connecting your stores](./Stores.md).

| Store | Option | Default |
|---|---|---|
| GOG | Launch GOG games through GOG Galaxy | Off |
| Xbox | Don't import Game Pass games from my Xbox account | Off |
| Ubisoft Connect | Import Ubisoft Connect games that are not installed | Off |
| Steam | Steam Web API key (instead of signing in) | Not set |
| Steam | Open the store and key activation in the browser | Off (they open in the Steam client) |
| Epic Games | Open the store in the browser | Off (it opens in the Epic Games Launcher) |

Stores whose launcher can be closed also have **Close {store} after playing**: **Never** (default), **Always** or **Only if it wasn't running when the game started**. See [Closing a store's launcher](./Stores.md#closing-a-stores-launcher-after-playing).

Store plugins can add their own options.

**Excluded games** (below the stores) lists the store games you removed with **Don't import again
when syncing**; **Import again** brings one back. See [Excluded games](./Stores.md#excluded-games).

## Scripts

Scripts that run before and after games, and actions: three lists (**Before a game starts**, **After a game closes**, **Actions**) with **Add pre script**, **Add post script** and **Add action**. Drag rows, or use Alt+Up / Alt+Down, to change the order; the striped **Game's own pre scripts** / **post scripts** row marks where the scripts of each game's Edit dialog run. See [Game scripts](./Game-Scripts.md).

## Categories

Add, rename, reorder, merge and delete categories; set up automatic categories with the wand
button. See [Categories](./Categories.md).

## Combined groups

Every combined group, listed under its grouping (Genre, Store…), with **Edit…** and **Split up**.
To add one, pick a grouping and choose **Combine groups…**: the dialog offers the groups of the
whole library, not just one view. See also [Combining groups](./Browsing-Your-Library.md#combining-groups).

## Completion statuses

Your list of statuses, their order, the status new games get, and what happens when a game is
started for the first time. See [Completion statuses](./Categories.md#completion-statuses).

## Artwork

| Setting | Default | Meaning |
|---|---|---|
| Download missing covers | On | |
| **SteamGridDB API key** | Not set | Turns on SteamGridDB: covers and backgrounds for games whose store has none (or only poor ones), and more choices in the image picker |

Get a key: create a free account at [steamgriddb.com](https://www.steamgriddb.com), then
**Preferences → API** ([direct link](https://www.steamgriddb.com/profile/preferences/api)).
Paste it and **Save artwork settings**. Leave the field empty to turn SteamGridDB off.

## Metadata

| Setting | Default | Meaning |
|---|---|---|
| Download store metadata | On | |
| **IGDB Client ID** and **Client Secret** | Not set | Turns on IGDB: descriptions, genres, series, age ratings, game modes, themes, time to beat and links, also for games your stores know little about and games you added by hand |

**Getting IGDB keys** (free, a few minutes):

1. Sign in at [dev.twitch.tv/console](https://dev.twitch.tv/console/apps) with any Twitch account
   (turn on two-factor authentication if Twitch asks).
2. **Register Your Application**: any name, OAuth redirect URL `http://localhost`, category
   "Application Integration", client type "Confidential".
3. Copy the **Client ID**, click **New Secret** and copy the secret. Paste both into Questkeep.
4. **Test keys** ("The keys work."), then **Save metadata settings**.

IGDB only fills in what the stores don't know, and only uses a game when its name matches exactly
(a wrong description is worse than none). A renamed game may need its proper name to be found.

**Source priority.** For every field, the first source in this order that knows a value wins. The
default is IGDB, Steam, HowLongToBeat, then the other stores; for features and scores Steam comes
first. Your own edits always come first. Under **Fields**, any field can get its own order.
Links are merged from all sources.

**Refresh metadata for all games** asks every store and IGDB again for every game, in the
background. Useful after adding the IGDB key.

## Price comparison

Websites that compare game prices across shops (for example IsThereAnyDeal). Each appears in the
**+** menu as **Compare on {site}**. Add one with a name and an https address, or pick from the
**Suggestions** for your region. None by default.

Each site is shown with its own icon, here and in the **+** menu. Questkeep fetches it once from
the site's home page (the icon the page names, else `/favicon.ico`), in the background, and
fetches it again every 30 days; if that fails (say, while you're offline), it tries again a day
later. Until an icon is there, a globe stands in. **Refresh icons** fetches all of them again
now. Apart from these icon requests, Questkeep only opens a site in your browser when you choose
it.

![Settings → Price comparison](../images/settings-price-sites.png)

## Plugins

Install, update, disable and remove plugins. **Browse plugins…** opens the plugin registry with
search, versions and updates; see [Using plugins](./Using-Plugins.md#plugin-browser). A plugin that reads
a folder you choose has a **Folders** block here to set or change that folder; see
[Folders a plugin asks for](./Using-Plugins.md#folders-a-plugin-asks-for).

**Check for plugin updates** (on by default) looks for new versions of the plugins you installed
from the registry about 20 seconds after start and then every 12 hours. **Check now** runs the check
at once, also when the switch is off. When updates are found, an **Updates** button with the number
of updates opens the Plugin updates dialog; nothing is installed without your confirmation. This is
separate from the app's own update in [Updates](#updates). See [Updates](./Using-Plugins.md#updates) in
Using plugins.

## Backups

Automatic backups, how often, how many to keep, the folder, **Back up now**, **Import backup…**
(restore a backup zip from anywhere) and **Restore…**. See [Backups and data](./Backups-and-Data.md).

## Activity

How much of the [activity log](./Activity.md) is kept. **Storage** at the top shows the size of the
**Library** and **System** parts against the library limit, the number of entries and system
events, the file on disk and the oldest entry.

| Setting | Default | Meaning |
|---|---|---|
| **Keep library activity up to** | 50 MB | 5 to 2048 MB. When the library part grows larger, the oldest entries go first. Play sessions are not affected. |
| **Keep system activity for** | 30 days | 7, 14, 30, 90, 180 or 365 days |
| **Record plugin network requests** | On | Lists store plugins' web requests under System: host names and counts only, never what was sent |

**Clear activity…** asks which part to clear: **Library activity**, **System activity** or
**Both**. Your library itself is not changed.

![Settings → Activity](../images/settings-activity.png)

## Updates

**Check for updates**. Questkeep also checks by itself a few seconds after every start. See
[Updates](./Installation.md#updates).

## About

The **version**, the **data folder** and the **logs folder**, each with **Open folder**.

## Where settings are stored

Settings are saved in `settings.json` in the [data folder](./Backups-and-Data.md#the-data-folder). API
keys (Steam, IGDB, SteamGridDB) and sign-ins are kept in your system's credential store instead.
A broken `settings.json` is replaced by the defaults (and noted in the log), so Questkeep always
starts.

Quit Questkeep before you edit `settings.json` by hand. While Questkeep runs, changes you make to
the file have no effect and are overwritten the next time Questkeep saves a setting.
