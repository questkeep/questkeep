# Notifications

Questkeep does a lot while its window is closed or a game is running: syncing, running scripts,
closing launchers. When something goes wrong there, you'd never see a short pop-up. So problems
are collected in the **notification bell**, at the top right of the title bar.

![The notification bell](../images/notification-bell.png)

## The bell

- A **badge** counts the notifications you haven't seen yet. It is colored when one of them is an
  error, and calm when they are only information.
- Click the bell, press **Ctrl+Shift+N**, or choose **Show notifications** in the command bar to
  open the list. Opening it marks the entries as read. The exception is a pending plugin update:
  the badge keeps counting it, in a calm color rather than red, until you install the updates or
  dismiss the entry (see [What goes in](#what-goes-in)).
- The newest entry is on top. Each one shows its time, its message and where it came from
  (Launch, Scripts, Launchers, Sync, Plugins or App).
- **Dismiss** (the small button on an entry) removes one entry; **Clear all** empties the list.
- **Show all activity** at the bottom opens the [Activity](./Activity.md) page: everything that changed
  in your library and what Questkeep did in the background, not only the problems.

## What goes in

Errors and warnings: a game that couldn't start, a script that failed or whose runtime is
missing, a store launcher that couldn't be closed, a sync that failed. Messages that only report
success ("Synced 12 games") are shown briefly and don't enter the list.

One information entry is not a problem: when the [plugin update check](./Using-Plugins.md#updates)
finds newer versions of your plugins, the bell gets **N plugin updates available** with a
**View updates** button. Nothing is installed by it. This entry lists the updates that are pending
and stays until you install them or dismiss it (the **x** on the entry, or **Clear all**). Opening
the bell marks it read, but the badge keeps counting it, so the bell still shows that something needs
attention; screen readers announce it as needing attention rather than as unread.

Another one appears once when a store that used to be built in moved to a plugin while your
library still has its games: **Prism Launcher is now a plugin**, with an **Install plugin**
button (see [Prism Launcher](./Stores.md#prism-launcher-minecraft)).

Entries you can act on have a button:

| Button | Opens |
|---|---|
| **Open log** | The log of a failed [script](./Game-Scripts.md#when-a-script-fails) |
| **Edit script** | The script, to fix it |
| **Store settings** | The store's row in Settings → Stores and accounts |
| **Open file** | A file the message is about |
| **View updates** | The Plugin updates dialog ([Using plugins](./Using-Plugins.md#updates)) |
| **Install plugin** | The plugin browser, at the plugin to install ([Using plugins](./Using-Plugins.md#plugin-browser)) |

The last **100** entries are kept, also when you quit Questkeep.

## System notifications

When Questkeep's window is **minimized or hidden in the tray**, errors and warnings also appear as
notifications of your system (a Windows toast, a Linux notification). Clicking one opens Questkeep
with the bell open. Plugin update entries never produce a system notification, so nothing pops up
over a game because a plugin has a new version.

Turn this off in **Settings → General → Notifications → Show system notifications while Questkeep
is in the background**. It is on by default. The entries stay in the bell either way.

Questkeep does nothing special for fullscreen games: whether Windows shows a toast over a game is
up to Windows (Focus Assist).
