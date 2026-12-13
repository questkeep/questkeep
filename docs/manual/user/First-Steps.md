# First steps

## The setup dialog

The first time you start Questkeep, it already looks for installed stores and imports their
games in the background, and a short dialog **Set up Questkeep** walks you through four steps.
Every step can be skipped, and everything can be changed later in Settings.

1. **Welcome to Questkeep**: what's about to happen. **Get started**, **Skip setup**, or
   **Restore from a backup…** (see below).
2. **Your stores**: the same list as Settings → Stores and accounts. Sign in to the stores whose
   *owned* games you want to see too (installed games are found without signing in). See
   [Connecting your stores](./Stores.md).
3. **Plugins (optional)**: **Browse plugins…** opens the plugin browser, to install extra stores,
   themes and features right away. See [Using plugins](./Using-Plugins.md).
4. **Richer game details (optional)**: keys for two free services that add details your stores
   don't have:
   - **IGDB** (recommended): time to beat, wiki and social links, series, age ratings, game modes,
     themes, and details for games your stores know little about (Ubisoft, EA, Battle.net, games
     added by hand).
   - **SteamGridDB** (optional): covers for games without one, and more covers, backgrounds and
     icons to choose from.

   How to get the keys is explained in the dialog and under [Settings → Metadata](./Settings-Reference.md#metadata).
   Without an IGDB key, Questkeep asks once more ("Continue without IGDB?") and lists what stays
   empty.

![The setup dialog](../images/first-run.png)

### Coming from another PC or a reinstall

If you have a Questkeep backup (a `.zip` from **Settings → Backups**), choose **Restore from a
backup…** on the welcome step and pick it. Questkeep checks the file (it refuses files that aren't
Questkeep backups and backups from a newer version), then asks:

- if the new library is still empty: **Restore this backup?**, confirmed with **Restore and
  restart**;
- if games were already imported: **Back up the current library first?** with **Back up and
  restore**, **Restore without backup** or **Cancel**.

Questkeep then restarts with your restored library. Store sign-ins and API keys are not part of a
backup: sign in again afterwards. See [Backups and data](./Backups-and-Data.md#importing-a-backup-from-elsewhere).

## A tour of the window

![The main window](../images/window-tour.png)

1. Questkeep menu
2. Back / Forward
3. Add game, launchers, apps, sync
4. Find a game
5. Settings
6. Sidebar
7. Main area

### The title bar

From left to right:

| # | Part | What it does |
|---|---|---|
| 1 | **Questkeep menu** (the logo) | Edit views, add a game, open a store's launcher, sync, find games that are in several stores, [Activity](./Activity.md) (Ctrl+Shift+A), Settings, Exit Questkeep |
| 2 | **Back / Forward** | Return to the pages, views and games you had open before (also Alt+Left/Right and the mouse's back/forward buttons) |
| 3 | **+ Add game** | Your quick-access entries (by default **Add a game…**), then submenus: **Add** (by hand, or ways to add games that store plugins offer), **Compare on** (price comparison sites), **Buy from** (store shops) and **Activate on** (where stores redeem product keys). See [Stores](./Stores.md#buying-games-activating-keys-and-price-comparison) |
| 3 | **Open launcher** | Opens one of your installed stores' own apps |
| 3 | **Apps** | Your apps (tools, emulators, mod managers) in a small launcher |
| 3 | **Sync** | The sync panel: sync all stores or one, see what's going on in the background. It spins while Questkeep syncs or downloads covers |
| 4 | **Find a game…** | Search your whole library by name: **Ctrl+K** from anywhere. See [Search and filters](./Search-and-Filters.md#find-a-game-ctrlk) |
| 5 | **Settings** | All settings |

Plugins can add their own buttons here.

### The sidebar (6)

- **Home**: the start page with recently started and recently added games and your week in
  running time.
- **Statistics**: your running time, habits and drives.
- Your **views**, grouped in sections. A fresh library has *All games*, *Favorites*, *Installed*,
  *Recently started* and *Hidden*. Each shows how many games it holds.
- **Plugins**: pages that plugins add (only when there are any).
- **Explore**: browse the whole library with any filter, without saving anything.

### The main area (7)

The main area shows the page you picked in the sidebar; above, that's Home. A view shows a toolbar (filter box, Filters, Sort, Group by, layout) and your
games in a grid, a list or the details layout. Click a game to see its details in the panel on the
right; double-click to play it. See [Browsing your library](./Browsing-Your-Library.md).

## Five things to try first

1. Press **Ctrl+K**, type a few letters of a game and press **Ctrl+Enter** to start it.
2. Right-click a game: favorites, categories, completion status and more are all there.
3. Open **Installed** and change the layout to **List**: right-click the column header to choose
   columns.
4. Click **Group by → Store** in the toolbar, then **Save view → Update** to keep it.
5. Go to **Settings → Appearance** and pick a theme.
