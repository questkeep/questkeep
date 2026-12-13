# Browsing your library

## Views

A **view** is a saved way of looking at your library: which games it shows (filters), in which
order (sort), how they are laid out (grid, list or details), how they are grouped, and which
columns the list has. Views are listed in the sidebar, in sections, each with the number of games
it holds.

A fresh library has:

| Section | View | Shows |
|---|---|---|
| Library | **All games** | Every game, as a grid |
| | **Favorites** | Your favorites |
| | **Installed** | Installed games, as a list |
| | **Recently started** | Games you've started, most recent first |
| Other | **Hidden** | Games you've hidden |

Apps (tools, emulators, mod managers) and hidden games are left out of views unless a view's
filters ask for them.

### Changing a view, and saving it

Change anything in a view (filters, sort, grouping, layout, columns) and the change applies at
once, as **unsaved changes**: the view gets a dot in the sidebar, and the toolbar shows
**Unsaved** with two buttons:

- **Reset** goes back to the saved view.
- **Save view** → **Update "{name}"** keeps the changes; **Save as new view…** makes a new view
  from them, with a name, an icon and a section.

Unsaved changes are kept while Questkeep runs, so you can switch between views and come back. The
filter box (the quick name filter) is never part of a view.

### Explore

**Explore** at the bottom of the sidebar is a scratch view: the whole library as a list, games and
apps alike, hidden games included, nothing filtered. Try anything; nothing is saved unless you click **Save as view…**.
Clicking a genre, tag, developer or similar on a game page opens Explore filtered to that value.

When you find a game that no saved view contains (for example through
[Find a game](./Search-and-Filters.md#find-a-game-ctrlk)), Questkeep opens it in Explore, with Explore's
filters reset, so the game is always in the list.

### Organizing views

Right-click a view for **Rename**, **Change icon**, **Duplicate** and **Delete view**, or choose
**Edit views** (also in the Questkeep menu) to:

- drag views and sections to reorder them, or move views between sections (Alt+Up/Down with the
  keyboard),
- rename views and sections in place,
- add a **New section**, delete views and sections,
- move the pages Home, Statistics and those of plugins: they sit in the main section at the top
  (the one without a title, which can't be moved, renamed or deleted and holds pages only), and you
  can drag each of them into any other section, next to the views, and rename them in place.
  Typing the page's own title again brings the original name back.

Click **Done** when you're finished. Every change is saved right away. The last view can't be
deleted.

![Editing views](../images/sidebar-edit.png)

## Layouts

The three buttons at the right of the toolbar switch the open view's layout:

![Grid layout](../images/layout-grid.png)

![List layout](../images/layout-list.png)

![Details layout](../images/layout-detail.png)

| Layout | What you see |
|---|---|
| **Grid view** | Covers. Each card shows the store and state icons (favorite, hidden, running, not installed) above the cover; the name, other stores and a Play/Install button appear on hover or selection. |
| **List view** | A table: one row per game with icon, name, a Play/Install button and the columns you choose. |
| **Details view** | A compact list on the left and the selected game's full page on the right. |

Games that are not installed are dimmed.

In grid and list layout, clicking a game opens the **details panel** on the right. In a wide
window it is docked beside the list (drag its edge to resize it); the pin button switches between
**Dock** (always there) and **Unpin** (only while a game is selected, over the list). In a narrow
window it always floats over the list; Esc closes it.

Questkeep remembers per view which game was selected, whether the panel was open, which groups
were collapsed and how wide panels were.

## Sorting

**Sort** in the toolbar: **Name**, **Last started**, **Running time**, **Date added**,
**Release date**, and under **More**: Times started, Critic score, Community score, Your score, Time to beat,
Install size, Completion status, Developer, Publisher, Series. Then **Ascending** or
**Descending**.

In list layout, clicking a column header sorts by that column; clicking it again flips the
direction.

Names sort without a leading "The", "A" or "An" ("The Witcher" sorts under W). The words are set
in [Settings → General](./Settings-Reference.md#general), and you can give any game its own sorting
name ([Editing games](./Managing-Games.md#general)).

## Grouping

**Group by** splits the view into groups:

- **Store**, **Category**, **Genre**, **Completion status**,
- **About the game**: Tag, Feature, Series, Platform, Region, Age rating, Developer, Publisher, Game mode,
  Theme, Perspective,
- **Time and numbers**: Release year, Running time (Never started, Under 1 hour, 1–10 hours, …),
  Last started (Today, This week, This month, This year, Over a year ago), Install size, Critic score.

A game with several values (two stores, three genres) appears in each of its groups. Games without
a value are collected at the end ("None", "No category", "Never started", …). Stores follow your
store order, categories and completion statuses the order you gave them in Settings.

- Click a group's header to collapse or expand it. The header of the group you're in stays at
  the top while you scroll.
- **Jump to group** (**Ctrl+G**) finds a group by typing, and has **Collapse all** / **Expand
  all**.
- **Show groups as a list** (in the Group by menu) puts the groups in a list on the left: click a
  group to see only its games.

### Combining groups

Several groups can be shown as one, e.g. **Shooters** for the genres FPS and TPS. Right-click a
group's header or its entry in the group list (or press the **Menu** key / **Shift+F10** on it)
and choose **Combine with other groups…**. **Combine groups…** in the Group by menu lists every
combined group of the current grouping, with **Edit…** and **Split up** for each and a button to
combine more. Tick the groups, give the combined group a name and save. A game in several of them is listed
once.

A combination belongs to the grouping, not to the view: every view grouped by genre shows
"Shooters", which the dialog points out. Right-click a combined group for **Edit combined
group…** (rename it, add or remove groups) or **Split up**. All combined groups, of every
grouping, are also listed in [Settings → Organizing → Combined groups](./Settings-Reference.md#combined-groups).

![The Combine groups dialog](../images/combine-groups.png)

![A view grouped by store](../images/grouped-by-store.png)

## Columns (list layout)

The name column always comes first. The default columns are Source, Install state, Running time,
Last started and Release year; available are also Release date, Date added, Times started, Completion
status, Your score, Critic score, Community score, Time to beat, Install size, Favorite,
Categories, Developers, Publishers, Series, Genres, Tags, Features, Platforms, Regions, Version, Game modes, Themes,
Perspectives, Age ratings and Install folder.

- **Right-click the column header** (or Shift+F10 on it) to choose columns, reorder them, or
  **Reset to default columns**.
- **Drag a header** to move a column; **drag its right edge** to resize it.

Columns are part of the view.

## The start page

**Home** in the sidebar shows:

- **Recently started** and **Recently added**: up to 15 games each, as covers. Click to open a game,
  double-click (or its button) to play or install. Scroll the shelves with the mouse wheel or the
  arrow keys.
- **Running time, last 7 days**: a bar per day.
- **Installed by store**: how much of each store's library is installed.

In [Settings → General](./Settings-Reference.md#general) you choose what Questkeep shows when it opens
(the start page, a view, or the page you had open last), and whether the start page and the
statistics page appear at all.

## A random game

Can't decide what to play? The dice in the toolbar (or **Pick a random game** in
[Find a game](./Search-and-Filters.md#find-a-game-ctrlk), Ctrl+K) picks a game from what the open view
shows: its filters and the filter box apply, so filter first ("RPG", "Not played") to narrow it
down. The dialog shows the game's cover, store, running time and when you last started it:

- **Play** (or **Install**) starts it, **Open page** shows its page.
- **Pick another** picks again; it shows every game once before one comes up a second time.
- **Only installed games** is on at first; untick it to pick from all the view's games. Questkeep
  remembers your choice until it closes.

In a narrow window the dice moves into the toolbar's **…** menu.

![A random game](../images/random-game.png)

## Back and forward

The arrows in the title bar (and **Alt+Left/Alt+Right** or your mouse's back and forward buttons)
take you back to the pages, views and game pages you had open, like in a browser.

## Selecting games

| | |
|---|---|
| Click | Select a game (and open its details) |
| Double-click | Play, or install if it isn't installed |
| Ctrl+click / Shift+click | Add to the selection / select a range |
| Ctrl+A | Select all games in the view |
| Arrow keys, Home, End, Page Up/Down | Move; with Shift: extend the selection |
| Enter | Open the details panel |
| Ctrl+Enter or F5 | Play or install |
| Right-click, Menu key or Shift+F10 | The game's menu |
| Del | Hide (or unhide) the selected games |

With several games selected, the details panel turns into a panel for all of them; see
[Managing games](./Managing-Games.md#many-games-at-once).

All keys are listed under [Keyboard shortcuts](./Keyboard-Shortcuts.md).
