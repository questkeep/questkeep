# Tray and startup

## Keeping Questkeep in the tray

By default, **closing the window keeps Questkeep running in the tray** (the notification area).
In the tray, the window is closed completely, so Questkeep uses very little memory, while it
keeps tracking running time, syncing stores and making backups.

- **Left-click** the tray icon to open the window again.
- **Right-click** it for the tray menu.
- **Exit** in the tray menu (or **Exit Questkeep** in the Questkeep menu) really quits.

The settings for this are in **Settings → Window and tray**:

| Setting | Default |
|---|---|
| Close to the tray instead of quitting | On |
| Minimize to the tray | Off |
| Start Questkeep when I sign in to my computer | Off |
| Start minimized to the tray | On (only when started with your computer) |

The icon itself is chosen under **Settings → Window and tray → Tray icon**: the Questkeep logo
(default) or a game controller.

## While a game runs

In [Settings → Window and tray → When a game starts](./Settings-Reference.md#window-and-tray), Questkeep can **minimize** or **hide itself to the tray** when a game starts from Questkeep, and **bring itself back** when the game closes. Hiding never quits Questkeep, so running time is still tracked. Errors that happen meanwhile wait in the [notification bell](./Notifications.md) and show as system notifications.

## The tray menu

![The tray popup on Windows](../images/tray-popup.png)

On **Windows**, right-clicking the tray icon opens a popup with:

- a **bar** with **Open Questkeep** on the left and icon buttons on the right: **Update**
  (a download arrow, only when an update is available) and **Exit** (a power symbol). The bar is at
  the top of the popup, or at the bottom when the taskbar is at the top of the screen (Windows 10
  lets you move the taskbar; Windows 11 keeps it at the bottom), so it is always on the side away
  from the taskbar,
- **Favorites**: your favorite games in a column on the left, bottom aligned (scroll for more). The
  column is left out when you have no favorites,
- **Quick launch**: a strip of store launchers and apps (see below); entries beyond the chosen
  number of rows are in the **More** menu behind the last tile,
- **Recently started**: covers of your last started games (up to 8), below the launchers; click one
  to start it. Apps are not listed here, as on the start page.

What you can do with a game in the popup (under Recently started or Favorites):

| Do | Result |
|---|---|
| **Click**, **Enter** or **Space** | Starts the game with its default launch profile |
| **Middle click** | Opens the game's page in the Questkeep window |
| **Right click**, **Shift+click**, the **Menu key** or **Shift+F10** | Opens the game's menu |

The game menu has **Open game page** (with the hint *Middle click*) and, below a separator, one
**Play with {profile}** entry per [launch profile](./Managing-Games.md#launch-profiles). The default
profile is in bold and marked *Default*; profiles whose store copy isn't installed are greyed out.

<!-- SCREENSHOT: images/tray-game-menu.png — the Windows tray popup with a game's right-click menu open: "Open game page" (hint "Middle click"), separator, "Play with …" entries, the default in bold with "Default". Needs a real tray; the hidden test instance has none. Add the image link below this comment once it exists. -->

On **Linux**, a menu offers the same: recently started games, a Favorites submenu, a **Quick launch**
submenu, Open Questkeep and Exit.

Only installed games that aren't hidden are listed. Which game a tray entry starts follows its
default [launch profile](./Managing-Games.md#launch-profiles); on Windows, a game's right-click menu in
the popup offers the other profiles too.

### Quick launch

Quick launch holds the store launchers and the apps you pick, in the order you want. Until you
arrange it, it shows every installed store launcher, in store order. To arrange it, go to
**Settings → Window and tray → Quick launch → Edit…**:

- **Quick launch rows** (1, 2 or 3 buttons; four entries per row) sets how many rows the popup shows. If the
  entries do not fit, the last tile is **More** (...) and opens a menu with the rest,
- drag an entry by its handle to move it (Alt+Up / Alt+Down on the focused entry works too),
- **Remove** takes an entry out,
- **Add to quick launch** adds the launcher or app you pick (it is added at once),
- **Reset to all store launchers** goes back to the automatic list.

The Linux tray menu's **Quick launch** submenu lists the same entries.

## Starting with your computer

Turn on **Start Questkeep when I sign in to my computer**. Questkeep then starts in the tray
(unless you turn off **Start minimized to the tray**), syncs your stores and is ready when you
are.

## Only one Questkeep at a time

Starting Questkeep while it already runs brings the running one to the front. If you start a
different copy (say, a portable one while the installed one is in the tray), the running copy
stays and tells you so: choose **Exit** in its tray menu first.
