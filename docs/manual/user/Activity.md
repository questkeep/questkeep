# Activity

Questkeep changes your library in many ways besides your own edits: store syncs add and remove
games, metadata and artwork arrive in the background, plugins can change games too. **Activity**
records all of it, so "why did this cover change?" or "what did that plugin do?" has an answer.

Open it from the **Questkeep menu → Activity** (or **Ctrl+Shift+A**). For one game, use the game's
[Recent activity card or its Activity… menu entry](#a-games-activity).

![The Activity page, Library part, with a bulk change and an edit opened](../images/activity-library.png)

## What an entry says

Every change is one line:

- **Who** made it, as a small label: **You**, a store (**Steam**, **GOG**, …, for a sync), a
  plugin (**Example Extension plugin**), or **Questkeep** itself (background downloads, automatic
  categories, work at start).
- **Which game**, as a link to its page. A game that has been removed since keeps its name in the
  log; clicking it says it is no longer in your library.
- **Why**, in one line: *Edited*, *Set the completion status*, *Refreshed metadata*, *Downloaded
  artwork*, *Created the category "Replay someday"*, …, sometimes with how it started
  (*after signing in*, *automatic, at start*).
- How many **fields** changed.

**Click a line** (or press Enter or Space on it) to see **what** changed: each field with its old
and new value (*Your score 91 → 85*), values added to or removed from a list (**+ Relaxing**,
genres, tags, categories, stores), or just *changed* for a cover, background or icon. Changes that
change nothing visible are not recorded at all, so the log stays readable.

### Batches

Changes made together are one line: a store sync, **Change all** on several games, a metadata
refresh of the whole library. The line says how much it touched (*5 games*, *3 added, 12 updated*)
and opens to the games it changed; each of those entries again opens to its fields and names what
changed in it (*Categories*). Each game's own log shows just its part of the batch.

### Combining

Combining two entries of the same game writes two lines: **Combined entries** on the game that
stays (with the store copy it gained), and **Combined into "…"** on the entry that went into it.
The second one keeps the old entry's history findable after it is gone.

### Play sessions

Sessions appear in the timeline as their own lines (*Session · Ran for 1h 12m*, with the store
they ran under), between the changes. The **Sessions** switch hides them when you only want
changes. Sessions are read from the game's session list, so they stay as long as the game does
(the limits below don't remove them); changing a session with **Edit sessions…** is recorded like
any other change.

## Library and System

The switch at the top has two parts.

**Library** is what happened to your games, newest first, grouped by day. Filters:

| Filter | Choices |
|---|---|
| **Search games…** | Only entries of games whose name matches |
| **Who** | **Everyone**, **You**, **Questkeep**, each store, each plugin |
| **What** | **All changes**, or one kind: Added, Removed, Metadata, Edits, Artwork, Install state, Combined and separated, Categories, Session changes, Launch profiles, Scripts, Completion status, Other |
| **When** | **Any time**, **Today**, **Last 7 days**, **Last 30 days**, **Last 90 days** |
| **Sessions** | Show play sessions between the changes |

Coming from a game or a sync, a filter shows as a chip above the list (**Only Hollow Crown**,
**Only Steam · 8:15 PM**); its **x** removes it.

**System** is what Questkeep and its plugins did behind the scenes, each line with its level
(**Info**, **Warning**, **Error**), its source and a message that opens to its details:

- plugins **installed**, **updated** (from version to version), **turned on**, **turned off**,
  **reloaded**, **removed**, and plugins that **failed** to load;
- **network requests** of store plugins, one line per plugin and website: the host name and how
  many requests (with how many failed and how much was received). Never the address in full and
  never what was sent. Turn this off with **Record plugin network requests** in
  [Settings → Activity](./Settings-Reference.md#activity);
- **warnings and errors** a store plugin logged;
- **syncs** (*Synced: 3 added, 12 updated*) and failed syncs, and **expired sign-ins**;
- **backups** written or failed, backups **restored**;
- **update checks** (*Questkeep is up to date*, *Questkeep 0.8.0 is available*);
- the errors and warnings that went to the [notification bell](./Notifications.md).

Filters: **Search messages…**, **Source** (**Everything**, **Questkeep**, **All stores** or one,
**All plugins** or one), **Level** (**Info and above**, **Warnings and errors**, **Errors only**),
**Kind** (backups, syncs, plugin changes, network requests, …) and **When**.

![The System part](../images/activity-system.png)

The list fills as you scroll (or **Load more**); the button at the top right refreshes it. Open
lists update by themselves when something new is recorded.

## Ways in

| From | Opens |
|---|---|
| **Questkeep menu → Activity**, or **Ctrl+Shift+A** | The Activity page |
| The [notification bell](./Notifications.md): **Show all activity** at the bottom | The Activity page |
| The message after a sync you started: **Details** | The Library part, filtered to that sync (for one store; for several, the whole list with the syncs on top) |
| **Settings → Plugins**, a plugin's **Activity** button | Both parts filtered to that plugin |
| A game: **Show all** on the **Recent activity** card, **Manage** → **Activity…** in **More actions** or in its right-click menu | The game's activity drawer (below) |

### A game's activity

The game page has a **Recent activity** card with the last three changes and sessions.
**Show all** opens the game's whole log in a panel from the right. **Manage** → **Activity…** in the page's
**More actions** menu and in the game's right-click menu open the same panel.

![The Recent activity card](../images/activity-card.png)

The panel has the **Who** and **What** filters and the **Sessions** switch, and the lines open like
on the page. Entries of games that were combined into this one are included and name their old
entry. **Open in the Activity page** at the bottom takes the same filters to the full page.
**Esc** or **Close** closes it.

![A game's activity panel with its combine entries opened](../images/activity-drawer.png)

## How much is kept

The log is its own file, `activity.sqlite` in the [data folder](./Backups-and-Data.md#the-data-folder),
so it never slows down or bloats the library. [Settings → Activity](./Settings-Reference.md#activity)
shows how big each part is and sets the limits:

- the **library** part is kept up to a size (**50 MB** by default); when it grows larger, the oldest
  entries go first;
- the **system** part is kept for a number of days (**30** by default);
- **Clear activity…** empties the library part, the system part or both. Your library itself is not
  changed.

**Backups** include the log. Restoring a backup brings back the history that belongs to that
library, and the first start afterwards adds **Restored the backup from …** to it. A backup made
before the activity log existed restores with an empty log (today's history wouldn't match the old
library). See [Backups and data](./Backups-and-Data.md).

## Good to know

- **The log is not an undo.** It shows what changed and the old value, so you can put it back by
  hand, but nothing in it reverts a change.
- **Plugin names are informational.** Changes a plugin makes through Questkeep's commands are
  labeled with the plugin. A plugin's code could get around that and look like **You**; the log
  helps you understand what happened, it is not proof.
- **Everything stays on your PC.** The log is never sent anywhere.
- Changes Questkeep makes for its own bookkeeping (checks that change nothing, running time
  counted while a game runs) are not entries; the running time shows up as the session instead.
