# Search and filters

Three ways to find games, from quickest to most powerful:

| | Searches | Use it to |
|---|---|---|
| [Find a game](#find-a-game-ctrlk) (**Ctrl+K**) | The whole library, by name | Jump to or start one game |
| [The filter box](#the-filter-box-ctrlf) (**Ctrl+F**) | The open view, by name | Narrow the view you're looking at |
| [Filters](#filters) | The open view, by anything | Build views: "installed co-op games under 10 hours I've never started" |

All name searches ignore upper and lower case and match anywhere in the name ("witch" finds
"The Witcher 3"). There is no special search syntax: for anything beyond names, use filters.

## Find a game (Ctrl+K)

The **Find a game…** box in the middle of the title bar searches your **entire library**: every
view, hidden games and apps included. Press **Ctrl+K** from anywhere to jump into it.

- Empty, it lists your five most recently started games and apps.
- Type, and it shows up to seven matches, each with its store and whether it is installed (and
  "Hidden" or "App" where that applies).
- **Enter** opens the game's page, **Ctrl+Enter** starts it (or installs it), **Esc** closes. Up
  and Down move through the results.
- A game that no saved view contains opens in [Explore](./Browsing-Your-Library.md#explore) instead,
  with Explore's filters reset.

### Commands

Under the games, up to three **commands** that match what you type, so the box also runs app
actions without the mouse. The games always come first.

- **Go to …**: Home, Statistics, Explore, each saved view and each plugin page.
- **Settings › …**: every settings page ("Settings › Appearance") and the parts of a page with
  several ("Settings › Organizing › Categories").
- Everything in the Questkeep menu, with its submenu in front: **Sync all**, **Sync › Steam**,
  **Open launcher › GOG**, **Add game › Compare on › …**, **Edit views**, **Activity**, plugin
  entries, **Exit Questkeep**.
- **Pick a random game** (see [A random game](./Browsing-Your-Library.md#a-random-game)).
- **Show notifications**, and **Run: {name}** for the action scripts of the selected game.

Every word you type has to appear in a command, so "sync steam" finds **Sync › Steam**. Up and
Down move from the games into the commands; **Enter** runs the chosen one.

In a narrow window the box becomes a magnifier button that opens it as a popup.

![Find a game](../images/find-a-game.png)

## The filter box (Ctrl+F)

The magnifier at the left of the toolbar narrows the **open view** to games whose name contains
what you type. Open it with **Ctrl+F**, **/**, a click, or simply **start typing** while the game
list has focus. The count at the right then reads "12 of 340 games". **Esc** clears it.

The filter box is never saved with a view and is cleared when you switch to another view.

## Filters

**Filters** in the toolbar opens the filter panel. A number on the button tells how many filters
are active. Every change applies at once, as an unsaved change to the view
([saving views](./Browsing-Your-Library.md#changing-a-view-and-saving-it)).

![The filter panel](../images/filters-panel.png)

### Quick filters

| Filter | Choices |
|---|---|
| **Store** | Any, or one or more stores. A game in several stores matches if any of its copies does. |
| **Category** | Any, or one or more categories (also "No category"). |
| **Type** | Games, Apps or Both |
| **Installed** | Any, Yes, No |
| **Favorite** | Any, Yes, No |
| **Started** | Any, Started, Never |
| **Hidden games** | Leave out, Include, Only |

**Clear filters** removes all filters (but keeps sorting, grouping and layout).

### More filters

Below the quick filters: **Games must match all / any of these**, then your own filters.
**+ Add filter** offers:

| Section | Filters |
|---|---|
| **Text** | Any text (name, description, notes), Name, Sorting name, Description, Notes, Developer, Publisher, Series, Genre, Tags, Feature, Platform, Region, Version, Age rating, Game mode, Theme, Perspective, Install folder, Store game ID, Launch path or link, Launch arguments |
| **About the game** | Genre, Tags, Features, Series, Developer, Publisher, Platform, Region, Age rating, Game mode, Theme, Perspective, Release year |
| **Scores & length** | Critic score, Community score, Time to beat |
| **You** | Store, Category, Completion status, Your score, Running time, Times started, Last started, Date added, Install size |

**Text filters** compare with **contains**, **starts with**, **ends with**, **equals** or **matches
(regex)** (a regular expression), or check whether the field **is empty** or **has a value**. They
ignore case unless you turn on **Aa** (Match case).

**List filters** (genres, tags, developers, …) match **any of**, **all of** or **none of** the
values you pick. The picker lists every value in your library with how many games have it, plus a
"No …" entry for games without any.

**Range filters** (scores, years, hours, sizes, dates) take a minimum, a maximum or both, typed in
the unit shown (hours, GB, `YYYY-MM-DD`). Presets cover the common cases: "Last 7 days", "Never",
"< 5 h", "90 +", "50 GB +", ….

### Groups and "Not"

- **Add group** nests filters with their own **all / any**: "installed **and** (co-op **or**
  multiplayer)".
- Every filter and group has a **Not** switch that turns it into its opposite: "not developed by
  …", "no tag Early Access". Games without a value count as not matching the original, so they
  match the opposite.
- Drag filters and groups by their grip to reorder them or move them into and out of groups;
  clicking the grip offers the same moves in a menu.

Active filters appear as **pills** under the toolbar. Click a pill's × to remove that filter, or
**Clear all**.

### Examples

| You want | Filters |
|---|---|
| Your backlog | Installed: Yes · Started: Never |
| Short games for tonight | Installed: Yes · Time to beat: < 5 h |
| Co-op games | Features: any of *Co-op*, *Online Co-op*, *Local Co-op* |
| Everything by one studio | Developer: any of *Supergiant Games* |
| Games you noted something about | Notes: has a value |
| Big games you haven't touched in a year | Install size: 50 GB + · Last started: Over a year ago |
| Games from a series, any spelling | Name: matches (regex) `^(the )?legend of zelda` |

Save a filter combination you use often as a view. The same filter editor gives
[automatic categories](./Categories.md#automatic-categories) their rules.
