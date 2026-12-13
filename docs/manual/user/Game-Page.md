# Playing and the game page

## Playing

Start a game with any of these:

- the **Play** button on its page, in the details panel, or on its card or row (for an app the
  button says **Start**, as does its entry in the right-click menu and in Ctrl+K),
- a **double-click** on it, or **Ctrl+Enter** / **F5** when it is selected,
- **Ctrl+K**, type the name, **Ctrl+Enter**,
- the [tray](./Tray-and-Startup.md), the start page, or the Apps launcher for apps.

While a game runs, its Play button says **Running…** and a ring marks its card. When it stops,
Questkeep adds the session to its running time, times started and last started.
Starting a game that is already starting or running again does nothing but show
"&lt;name&gt; is already running."

A game that isn't installed has **Install** instead of Play: Questkeep hands the install to the
store's app, then notices when it's done ("{name} is installed").

### Playing with another store or profile

A game you own in several stores ([combined](./Managing-Games.md#a-game-in-several-stores)) or with
several [launch profiles](./Managing-Games.md#launch-profiles) gets a small arrow next to Play: choose
**Play with {store}** (**Start with {store}** for an app), another profile, or **Install with
{store}** for a copy that isn't installed.

When a combined game has two copies from the same store (say, two Steam versions), each is
labeled **Store · something** so you can tell them apart: the copy's own name if they differ
(e.g. *Steam · Half-Life 2: Episode One*), otherwise its install folder's name, otherwise its ID
in the store. The same label appears in the Play menu, the Library card's store list, **Show in**,
the More actions menu and the default names of launch profiles.

## Running time tracking

The running time counts how long a game or app runs, not how long you actually play: a game left
open in the background counts too.

- **Games started from Questkeep** are followed until they end: an executable together with
  everything it starts; a game started through its store (Steam, Epic, Ubisoft, …) by watching for
  a program in the game's install folder (Questkeep waits up to 90 seconds for it to appear).
- **Games started elsewhere** (from the store's app, a desktop shortcut, a mod manager) are counted
  too, as long as **Record running time of games started outside Questkeep** is on (Settings → General,
  on by default). A game counts as running while a program runs from its install folder or works
  in it, so Minecraft instances from Prism Launcher, Modrinth or CurseForge are recognized too.
  Sessions shorter than a minute are ignored, so a quick launcher update or settings tool doesn't
  count.
- **Playtime from the stores** (Steam, Epic, GOG Galaxy, Xbox, Lutris, and plugin stores that
  report it, such as Prism Launcher) is imported on every
  sync. Questkeep keeps whichever is higher, its own count or the store's, so time played on
  another PC or a Steam Deck shows up too.
- Sessions survive crashes: while a game runs, its play time is saved every 30 seconds. If
  Questkeep or your PC goes down while you play, the session is closed with the last time the game
  was seen running, so at most the last 30 seconds are lost.

If a game's running time isn't recorded, see
[Troubleshooting](./Troubleshooting.md#running-time-isnt-recorded) and the
[tracking settings](./Managing-Games.md#running-time-tracking) of the game.

## The game page

The game page shows everything about a game. You see it in the details panel, in the details
layout, or full size.

![A game page](../images/game-page.png)

### The header

- The **background image**, with the game's **store(s)** in its top left corner and, for Steam
  games, the number of players **playing now** in its top right corner.
- The **cover**, the **name** (the game's **Logo** instead, when it has one), first developer and
  release year. A logo that hardly shows on the page's background (a dark logo in a dark theme,
  a white one in a light theme) gets a light or dark glow around it; one in nearly the
  background's own color is replaced by the name.
- **Play** / **Install** (with the arrow for other stores and profiles).
- A strip with **Last started**, **Running time** and **Status** (the
  [completion status](./Categories.md#completion-statuses); click to change it).
- The buttons **Favorite** (star), **Hide** (eye), **Edit** (pencil, F2) and **More actions** (…).
  When the page is too narrow to keep them beside the strip, Favorite, Hide and Edit move into
  **More actions**.
- your [tools](./Managing-Games.md#tools) and [action scripts](./Game-Scripts.md#actions) as buttons right
  next to Play: tools first, then scripts. With room they show their icon and name; with less room
  only their icon (the name shows when you point at it); when even that doesn't fit, the last ones
  move into a **…** menu beside them.

More actions, in the same order as the [game menu](./Managing-Games.md#the-game-menu) (Play, the status
and, with room, Favorite, Hide and Edit are on the page already):

| More actions | Does |
|---|---|
| Add to favorites, Hide, Edit… | Only when the page is too narrow for their buttons |
| Categories | Tick or untick your categories, as in the Library card; the menu stays open |
| Open install folder | Opens the folder in your file manager. It opens only folders, never a program or a shortcut |
| Open manual | Opens the game's manual: a file (a relative path starts in the game's folder) or a web link. Documents (PDF, text, Markdown, HTML, RTF and pictures) open in their program; any other file is shown in File Explorer instead of being opened. Only when the game has one ([Edit → Details](./Managing-Games.md#details)) |
| Show in {store} | Opens the game in the store's app (a **Show in store** submenu when several of its stores can) |
| Create shortcut | A shortcut on the desktop, in the Start menu or both |
| Open all news ↗ | The store's news page for the game, as at the bottom of the News card (only when there is news) |
| **Stores** (combined games only) | One submenu per store copy (the first one marked *preferred*): **Use this store first** and **Separate** (*Its own game again*), the same as the copy's button in the Library card |
| Your tools and action scripts | Any beyond the first two buttons |
| **Manage** | The rarely needed ones, below |
| Uninstall… | Hands the uninstall to the store's app, which asks to confirm |
| Remove from library… | Removes the entry from Questkeep (the game stays installed); store games can be kept out of later syncs |

| Manage | Does |
|---|---|
| Refresh metadata | Fetches the game's details again |
| Refetch artwork | Replaces cover and background with new ones from SteamGridDB (needs a key) |
| Edit sessions… | The game's sessions, as from the Details card |
| Activity… | The game's [activity](./Activity.md#a-games-activity): every change and session, in a panel from the right |
| Combine with another game… | Combines it with the same game from another store |
| Mark as app | Makes it an [app](./Managing-Games.md#games-and-apps) (**Mark as game** for an app) |

The cards keep their own buttons for all of this; the menu just puts everything in one place,
reachable from the keyboard without scrolling.

![The More actions menu of a combined game, with the Stores section and the Manage submenu open](../images/game-page-more.png)

### Links

A row of links from the stores and IGDB (store page, website, wiki, community, news, …) plus your
own, each with the favicon of its site (fetched once per site and kept); hovering a link shows its address. Extra links collapse into **+N more**. For a game combined from several stores, the links of the first copy (and your own) are the chips; links that only another copy brings are in the **More links** menu, listed under that copy's name. Hide links or add your own in
[Edit → Links](./Managing-Games.md#links).

### The cards

| Card | Shows |
|---|---|
| **About** | The description (**Show more** for long ones), genres, features and tags. Click a genre, feature or tag to see all games with it. |
| **Scores** | Critic and player scores, with their source |
| **Time to beat** | Main story, main + extras and completionist, with a marker for your own running time. From IGDB or HowLongToBeat. |
| **Achievements** | How many you have, the newest ones and the rarest one you have (Steam, Xbox) |
| **Running time** | The **Running time per week** over the last 12 weeks, this week, and the number of sessions |
| **News** | The latest news items, from the store (Steam) |
| **Trailer** / **Trailers** | Only when the game has trailers. Steam trailers play in the page after you click the poster (**HD** for high quality, arrows for more trailers). For a game without Steam trailers, and with [IGDB set up](./Settings-Reference.md#metadata), IGDB's YouTube videos: on Windows they play in YouTube's privacy-enhanced player after a click, on Linux **Watch on YouTube** opens your browser. Nothing is loaded from YouTube before you click. Trailers are fetched while the page is open and remembered for a few hours. |
| **Details** | Release date, developers, publishers, series, platforms, **Region**, **Version**, **Manual**, game modes, perspectives, themes, age ratings, install size, date added, **Times started**, **Game ID** (its copy button copies the ID, the start link or the start command, see [Starting games from outside](./Links-and-Command-Line.md)). Click a value to see all games with it. **Edit sessions…** next to Times started opens the game's sessions: add one Questkeep did not record, change when one started or how many minutes it counts, or remove one. Running time, times started and last started follow. |
| **Library** | Your categories for the game (add or remove them right here), and each store copy with its install state and running time |
| **Recent activity** | The last three changes and sessions from the game's [activity log](./Activity.md): who changed what, and when. **Show all** opens the whole log in a panel from the right. |

Which cards appear depends on what is known about the game. Plugins can add entries to the game
page's **More actions** menu.

## Where the details come from

Questkeep collects details from several sources: the stores, **IGDB** and **HowLongToBeat** (with
a free key, see [Settings → Metadata](./Settings-Reference.md#metadata)), and **SteamGridDB** for
artwork (with a free key, see [Settings → Artwork](./Settings-Reference.md#artwork)). For every field,
the first source in your **source priority** that knows a value wins. Your own edits always come
first and survive every refresh.

Details are downloaded in the background after a sync, a little at a time. **Refresh metadata**
(per game, for several selected games, or **Refresh metadata for all games** in Settings →
Metadata) asks again.
