# Managing games

## The game menu

Right-click a game (or press the Menu key or Shift+F10) for everything you can do with it. The
game page's **More actions** menu and the menu of several selected games have the same order:

1. **Play** (or **Install**), **Play with** (other profiles; **Start** and **Start with** for an app)
2. **Add to favorites**, **Hide** (Del), **Completion status**, **Categories**, **Edit…** (F2)
3. **Open install folder**, **Open manual** (only when the game has one), **Show in {store}** (a
   **Show in store** submenu when several of its stores can show it), **Create shortcut** (a submenu)
4. **Actions** (your [scripts](./Game-Scripts.md#actions)), entries of plugins, and **Manage**: the
   rarely needed **Refresh metadata**, **Refetch artwork**, **Edit sessions…**, **Activity…** (the
   game's [activity](./Activity.md#a-games-activity)), **Combine with another game…** and **Mark as app**
5. **Uninstall…**, **Remove from library…**

## Adding a game by hand

For games that don't come from a store: **+** in the title bar → **Add a game…** (or **Add →
Manual game…** when you took it out of the menu's quick access). The dialog is
the [Edit game dialog](#editing-a-game) with one more section first, **Setup**:

![The Add game dialog](../images/add-game.png)

| Field | |
|---|---|
| **Choose from installed programs…** | Lists the programs on this PC that aren't in your library yet (the Windows Apps list and the Start menu); picking one fills in the fields below. |
| **Executable** | The program to start (required). **Choose executable…** |
| **Name** | Filled in from the program, the file name or the chosen match; change it as you like. |
| **Arguments** | Command line arguments, e.g. `-windowed` |
| **Working directory** | Optional; the executable's folder if empty. |
| **Metadata** | Search for the game on IGDB (with an IGDB key), in the Steam store or in the GOG catalog and pick it. Description, details, cover and background then come from there, also when you refresh metadata later. The choice is shown in **Setup** (for games added by hand) and can be removed there. Each result shows the year, the platforms and the developer ("Game Boy Advance port · Pocket Studios"), PC games first, so same-named versions can be told apart. |

The other sections (details, categories, launch profiles, images…) can be filled in before the
game exists. Nothing is added until you press **Add game**; **Cancel** just closes the dialog.

Games added by hand can't be installed or uninstalled through Questkeep. Without a chosen match
and with an IGDB key, they get descriptions and genres by name like store games. When IGDB knows several games of that name, the PC version is preferred over consoles, phones and ports. For many such games, a
[Shelf-like store plugin](../developer/Tutorial-Store-Plugin.md) can be easier.

Store plugins can offer their own way to add games in the **+** menu's **Add** submenu.

## Editing a game

**Edit** on the game page, **F2**, or **Edit…** in the game menu. The dialog has seven sections: General, Details, Links, Launch profiles (with the game's tools), Running time tracking, Images
and Scripts (games added by hand also have **Setup**: executable, arguments, working directory and
the metadata match; games from a store have a **Metadata** section instead, to pick the right IGDB
game when the details on the game page are from the wrong one: the details IGDB provides then come
from that game, what the store provides stays as it is). Every change, images and launch profiles included, is applied when you press
**Save**.

**Unsaved changes.** **Cancel** drops them without asking. **Esc** and a click outside the dialog
ask first: **Save**, **Discard** or **Keep editing**. Without changes, they just close the dialog.

![The Edit game dialog](../images/edit-game.png)

### General

Name, **Sorting name** (how it sorts; automatic unless you set one: leading words like "The" are
left out and numbers sort by value, also roman ones and "Chapter One", so "Final Fantasy XII"
comes after "Final Fantasy 9"), **Name for metadata** (see below), release date (`YYYY-MM-DD`,
`YYYY-MM` or `YYYY`), **Type** (Game or App), description, and under **You**: completion status,
**Your score** (0–100), **Running time** (hours and minutes), categories and **Notes** (anything you
want to remember; searchable with a "Notes" filter).

**Name for metadata** is the name that metadata (IGDB, HowLongToBeat) and artwork (SteamGridDB, the
[image picker](#images)) are searched by. Changing it refreshes the metadata. Leave it empty and
Questkeep searches by the name; a trailing release year in brackets, like "Mass Effect 2 (2010)",
is then dropped from the search and used as the year.

**Running time** is how long the game has been running. A store only replaces it when the total it reports is
larger, so a time you set stays until the store passes it; set it to 0 and sync to take the store's
time back. Later sessions add to it. For a game combined from several
stores, the whole value goes on the combined entry.

### Details

Critic and community score, time to beat, install size, and the lists: developers, publishers,
genres, series, tags, features, platforms, **Region**, age ratings, game modes, perspectives, themes.
Below them are **Version** (text, e.g. "1.2.3") and **Manual**: a file path or a web link, with
**Browse…** for a file. The game page's **Open manual** opens it (see [The header](./Game-Page.md#the-header)).
A relative path starts in the game's folder.

Every field shows where its value comes from ("from Steam", "from IGDB", "edited by you", …).
**Whatever you change stays**, also through every metadata refresh. **Use {source} value** goes
back to the automatic value.

### Links

The store's links (each can be hidden) and your own (**Link name**, **Link address**, **Add
link**).

### Launch profiles

Profiles are ways to start the game. The **default** one runs on Play (Start for an app) and from
the tray; all of them are in the menu next to Play. Each profile has a name and is based on a **store copy** (with
optional extra arguments, if the store can pass them; Steam can), on **the executable** (path,
arguments, working directory) or on a **Link**: a web address or URI (`https://…`, `steam://…`)
that Play opens instead of starting a program. The running time of a link profile is tracked
through the game's folder, as for games started through a store. Drag to reorder, **Make default**, **Duplicate**, or **Use
automatic** to let Play start the first installed store again.

Examples: a "Windowed" profile with `-windowed`, a "Modded" profile that starts a mod loader's
executable, a "VR" profile.

#### Links that open

Questkeep opens a link (a link profile, a link tool, a store's play action) only after one check:

- These are **never opened as links**: `file:`, `javascript:`, `vbscript:`, `data:`,
  `search-ms:`, `search:`, `ms-msdt:`, `ms-appinstaller:`, `ms-officecmd:`, network paths
  (`\\host\…`) and plain file paths. To start a program, use an executable profile or a
  **Program** tool instead.
- `shell:` links open only as `shell:AppsFolder\<app>` entries (a Store app's start entry).
- A **store game** opens only its own store's kinds of links (`steam://…` for Steam, say) and
  `https:` links.
- Links you type yourself (a game added by hand, a link profile, a link tool) may use any other
  scheme, except Windows pages (`ms-…`).

A refused link starts nothing and shows **Could not open '&lt;link&gt;': &lt;reason&gt;**.

A profile without a name of its own is named after its store copy. For a combined game with two
copies from the same store, that name carries the copy's qualifier (*Steam · Half-Life 2: Episode
One*, see [A game in several stores](#a-game-in-several-stores)); names you typed stay as they
are. The [tray popup](./Tray-and-Startup.md#the-tray-menu) offers every profile on a game's
right-click menu.

#### Tools

Under the profiles, **Tools** lists programs and links that are shown as buttons next to **Play** on
the game page: a config tool, a mod manager, a wiki. They start without running time tracking and
without scripts. **Add tool** opens a form:

- **Tool name**: empty means the program's file name, or the link's site.
- **Type**: **Program** (with arguments and working directory; a relative path starts in the game's
  folder) or **Link**.
- **Icon**: **From a file…** picks a picture (PNG, JPG, WebP, GIF, ICO or SVG) or a program, whose
  icon is used; **Search the web…** opens the image search with the tool's name. **Use default** goes back to the automatic icon: a program's own icon (Windows), or the
  website's icon for a link. Until a tool is saved, a new tool shows a program or globe symbol.

Drag the grip to reorder (Alt+Up / Alt+Down on a focused tool does too). The **…** menu has
**Edit**, **Duplicate** and **Delete**. A link tool opens under the [rules for links](#links-that-open). A program that Windows says needs administrator rights is
started elevated, so the UAC prompt appears.

![The Tools list in Edit > Launch with a link tool's form open, showing its icon](../images/edit-game-tools.png)

### Running time tracking

- **Record running time when started outside Questkeep**, per game.
- **Running time** under General sets the game's total by hand (see [General](#general)).
- **Ignored programs**: one per line, `*` as wildcard. While only these run, the game doesn't
  count as running. Useful for launchers and crash reporters that keep running after a game
  closes.

### Images

**Cover** (grid and game page), **Background** (behind the game page's header), **Logo** (the game's
title as artwork; the game page's header shows it instead of the name) and **Icon** (list,
tray and Find a game). For each: **Pick image…**, **Choose file…** (PNG, JPG, WebP; icons also ICO,
EXE or DLL), **Reset**, **Remove**. Your images are never replaced by downloads. Questkeep fetches covers, backgrounds and logos from
Steam, and from SteamGridDB with a key.

**Pick image…** opens a picker with images from all sources: the game's stores, IGDB,
SteamGridDB (with a key) and a **Web** image search. Choose one and **Use this image**.

![The image picker](../images/image-picker.png)

### Scripts

The scripts that belong to this game ([pre, post and action scripts](./Game-Scripts.md)), with **Add script**.

- **Run global scripts for this game** (on by default): turn it off to keep the global and filtered
  scripts from running for this game. Its own scripts still run.
- **Scripts that apply** lists every script that runs for the game, in the order they run, the
  game's own scripts among them.
- **Open in Settings** opens Settings → Scripts. With unsaved changes, Questkeep asks first: **Save
  and open**, **Discard and open** or **Cancel**.

## Shortcuts

**Create shortcut** in a game's menu has a submenu: **On the desktop**, **In the Start menu** or
**Both**. For many games, select them (Ctrl+A for all), then press **Create shortcuts** on the
multi-select page, or use the same submenu in their context menu.

A shortcut runs Questkeep with `--start <game id>` (see [Links and Command
Line](./Links-and-Command-Line.md)), so it works like **Play**: running time tracking, scripts and the
default profile. Start menu shortcuts go in a folder called **Questkeep Games**. On Linux, the Start
menu means the applications menu (`~/.local/share/applications`) and the desktop is your desktop
folder. Creating a shortcut again updates the one Questkeep made instead of making a second.

The icon is the game's executable icon when the game starts a program directly, otherwise its icon
image.

Questkeep can also do this for new installs: **Settings → General → Shortcuts for newly installed
games** (see [Settings](./Settings-Reference.md#general)). Shortcuts are removed when the game is removed
from the library, but only if they still point at that game; ones you renamed, moved or changed stay.

![A game's menu with the Create shortcut submenu open](../images/create-shortcut-menu.png)

## Favorites, hiding and removing

- **Favorite** (the star, or the game menu): favorites have their own view and appear in the tray.
- **Hide** (the eye, the game menu or **Del**): the game disappears from your views, the start page
  and the tray. It's still in the **Hidden** view and in **Find a game**. Hide demos, tools you
  never use, or games you finished for good.
- **Remove from library…** deletes the entry from Questkeep, with its running time, categories and
  notes, and every store copy of a combined game. The game itself stays installed. For store games
  the confirmation has **Don't import again when syncing**, ticked by default: syncs then skip the
  game until you bring it back under [Settings → Stores and accounts → Excluded games](./Stores.md#excluded-games).
  Untick it and the game comes back with the next sync, as a new entry. To keep a game's running
  time and notes but not see it, hide it instead.
- **Uninstall…** hands the uninstall to the store's app, which asks to confirm.

## Games and apps

Software that isn't a game (tools, emulators, mod managers, benchmarks) can be marked **as an
app** (game menu → **Manage** → **Mark as app**, or Edit → General → Type). Apps:

- are left out of views (unless a view's **Type** filter includes them), the start page and the
  statistics,
- appear in the **Apps** launcher in the title bar (most used first, with **Show all apps**; hiding
  one from its right-click menu removes it from the open launcher at once),
- are still found by **Find a game** and listed in the tray, marked "(App)".

Steam's software is marked as apps automatically.

## A game in several stores

Own a game on Steam and GOG? **Combine** the two entries into one: the combined game shows every
store, **Play** starts the installed copy, and the running time of all copies adds up.

- **Automatically suggested:** after a sync, Questkeep may say "N games look like they're in more
  than one store" with a **Review** button. **Questkeep menu → Games in several stores…** shows the
  same list any time. **Combine** one group, **Combine all**, or **Not the same** to stop the
  suggestion. Names match when they differ only in case, symbols, a trailing edition ("Game of
  the Year Edition", "GOTY", "Definitive Edition", "Director's Cut", …) or how a number is
  written ("Final Fantasy VII" and "Final Fantasy 7"). Subtitles count: "Batman" and "Batman:
  Arkham City" are not suggested.
- **By hand:** **Combine with another game…** under **Manage** in the game menu or on the game page, then pick the
  other game. For several selected games: **Combine into one game…**.

![Combining games](../images/combine-dialog.png)

When the entries differ, a dialog lets you choose what the combined game keeps: name, images,
edited details, completion status, score, favorite, categories, notes, links and launch profiles.
It suggests sensible defaults (the entry with the longest running time as the base, the most advanced status, all
categories and notes kept).

On the game page's **Library** card, each store copy has a menu: **Use this store first** (which
copy Play starts) and **Separate** (make it its own game again; it keeps the combined game's categories). The same choices are in the game
page's **More actions** menu, under **Stores**: one submenu per copy.

Two copies from the same store are told apart as **Store · qualifier**: the copy's own name (e.g.
*Steam · Half-Life 2: Episode One*), or, if the names are the same, the install folder's name, or
the game's ID in the store. You see this label in the Play menu, the store list, these menus and
the default names of launch profiles.

## Many games at once

Select several games (Ctrl+click, Shift+click, Ctrl+A). The details panel becomes a panel for all
of them, with their covers, how many are installed, their total running time and size, and:

- **Change all**: completion status, favorite, type, hidden, and categories (add or take off one
  category for all),
- **Install all**, **Refresh metadata**, **Combine into one game…**, **Create shortcuts**, **Remove from library…**.

The game menu works on the whole selection too, with the same **Create shortcut** submenu and
**Manage** (**Refresh metadata**, **Combine into one game…**, **Mark all as apps**), and **Del**
hides (or unhides) all of them.

![Several games selected](../images/multi-select.png)
