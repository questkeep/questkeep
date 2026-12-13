# Connecting your stores

Questkeep finds the games of these stores by itself:

| Store | Windows | Linux | Installed games | Owned games (not installed) | Running time imported |
|---|:-:|:-:|---|---|:-:|
| [Steam](#steam) | ✔ | ✔ | Automatic | Sign in, or a Steam Web API key | ✔ |
| [Epic Games](#epic-games) | ✔ | ✔ (Heroic, Legendary) | Automatic | Sign in (Linux: also from Heroic) | ✔ (signed in) |
| [GOG](#gog) | ✔ | ✔ (Heroic) | Automatic | Sign in (Linux: also from Heroic) | ✔ (GOG Galaxy, Windows) |
| [Xbox / Microsoft Store](#xbox--microsoft-store) | ✔ | | Automatic | Sign in | ✔ (signed in) |
| [Ubisoft Connect](#ubisoft-connect) | ✔ | | Automatic | Option (from Ubisoft Connect's list) | |
| [EA app](#ea-app) | ✔ | | Automatic | Sign in | ✔ (signed in) |
| [Battle.net](#battlenet) | ✔ | | Automatic | Sign in | |
| [Amazon Games](#amazon-games) | ✔ | ✔ (Heroic) | Automatic | Sign in (Linux: from Heroic) | |
| [Meta Horizon Link](#meta-horizon-link) (PC VR) | ✔ | | Automatic | Automatic (from the Meta app, no sign-in) | ✔ |
| [Lutris](#lutris) | | ✔ | Automatic | Lutris' service libraries | ✔ |
| [Heroic (sideloaded)](#heroic-sideloaded) | | ✔ | Games added by hand in Heroic | — | |

Games from anywhere else can be [added by hand](./Managing-Games.md#adding-a-game-by-hand), and
[plugins](./Using-Plugins.md) can add more stores, for example [Prism Launcher](#prism-launcher-minecraft)
for Minecraft.

## How it works

- **Installed games** are read from the stores' own files on your PC. No sign-in, no internet
  needed. A store whose app is not on your PC shows "Not installed on this PC".
- **Owned games** that aren't installed need access to your account: you **sign in** in a
  window that shows the store's own login page, or (Steam) enter a key. They appear in your
  library with an **Install** button instead of Play.
- **Install and uninstall** are always handed to the store's app, which asks you to confirm.
  Questkeep never downloads or deletes games itself. After an install started from Questkeep, it
  notices when the game is ready.
- **Syncing** reads every store again: new games are added, changed ones updated. A game that is
  no longer installed is marked as not installed; Questkeep **never deletes** games from your
  library by itself, so your running time, favorites and categories are safe.

## Settings → Stores and accounts

![Stores and accounts](../images/settings-stores.png)

Each store has a row with:

- its status: "Signed in as …", "Not signed in", "Imports the games installed on this PC",
  "Not installed on this PC", "API key", …
- **Sign in** / **Sign out**,
- **Sync {store}** to sync just this store,
- **Show settings**: the store's options, if it has any,
- a handle to **reorder** the stores (drag, or Alt+Up/Down). Every list of stores in Questkeep
  follows this order, and for games in several stores it is the order in which copies are
  preferred.

### Signing in

**Sign in** opens a window with the store's own login page. Sign in as usual (including two-factor
authentication); the window closes by itself and Questkeep imports your library ("Signed in to
{store}. Importing your library…").

- The login window is a private browser window: it has no access to Questkeep, and nothing you
  type there is seen by Questkeep. Questkeep only receives the sign-in code the store hands out at
  the end.
- **Sign out** of Amazon Games or Epic Games also ends the sign-in at the store (for Amazon, the PC
  is removed from your devices). That is done on a best-effort basis: if the store can't be
  reached, you are still signed out in Questkeep.
- Sign-in tokens are stored in your **system's credential store** (Windows Credential Manager, the
  Linux keyring), not in Questkeep's data folder.
- Steam, Battle.net and EA only offer a website sign-in. For these, Questkeep keeps the browser
  session in its data folder and renews it before each sync; **Sign out** deletes it.
- **Sign in with a code instead** (Epic, GOG, Xbox, Amazon): if the window doesn't work for you,
  open the sign-in page in your normal browser, sign in, copy the code (or the whole address of the
  final page) and paste it into Questkeep.

If a store signs you out on its side, the sync panel shows **Accounts signed out** with a **Sign
in…** button, and the sync button gets a yellow dot.

### Syncing

- Questkeep syncs when it starts and then every 15 minutes in the background (it waits while a
  game is running). Change this in [Settings → General](./Settings-Reference.md#general).
- It also notices when a store installs or uninstalls a game and syncs that store.
- To sync by hand: the **Sync** button in the title bar → **Sync all**, or a store's own button
  there or in Settings.

![The sync panel](../images/sync-panel.png)

After a sync, a message sums up what changed ("Sync finished: 3 added, 12 updated"). Its
**Details** button opens [Activity](./Activity.md) at that sync: the games it added, removed or changed,
each with what changed. Covers and details are then downloaded in the background; the sync button
shows what's going on.

### Excluded games

A store game you remove with **Don't import again when syncing** ticked (see
[Managing games](./Managing-Games.md#favorites-hiding-and-removing)) is listed under **Excluded games**
at the bottom of Settings → Stores and accounts, with its store and the day you removed it. Syncs
skip it. **Import again** takes it off the list and syncs its store right away, so it comes back as
a new entry (without its old running time, categories or notes).

![Excluded games in Settings → Stores and accounts](../images/excluded-games.png)

### Closing a store's launcher after playing

Store apps like Steam or the Epic launcher keep running after you quit a game. Stores that can be
closed show a setting in their row (**Show settings**): **Close {store} after playing**.

| Choice | Meaning |
|---|---|
| **Never** | The default: Questkeep leaves the launcher alone |
| **Always** | Close the launcher after the game |
| **Only if it wasn't running when the game started** | Close it only when Questkeep's launch is what started it |

How each launcher is closed:

| Store | How |
|---|---|
| Steam, GOG Galaxy, Battle.net | Told to shut down with the launcher's own clean shutdown command, so cloud saves can finish. Never ended by force. |
| Ubisoft Connect, Amazon Games, EA app | Asked to close. If it is still running after 2 minutes, it is ended by force. |
| Epic Games | Ended right away: the Epic launcher has no clean way to quit. |
| Xbox, Meta Horizon Link, games added by hand | No setting. |

Good to know:

- This only happens for games **started from Questkeep**, and only when the game really ran. If it
  never started (a failed launch, a timeout), the launcher stays open: you may still be signing
  in or updating.
- Questkeep waits a little after the game closes, and skips short sessions. Both are set in
  [Settings → Window and tray → After playing](./Settings-Reference.md#window-and-tray): **Wait before closing store
  launchers** (60 seconds) and **Don't close launchers after sessions shorter than** (2 minutes).
- The launcher is **never closed while another game of the same store is running**, whether you
  started it from Questkeep or not. A game of that store starting during the wait cancels the
  closing.
- [Post scripts](./Game-Scripts.md) run before the wait starts.
- If closing fails, a warning lands in the [notification bell](./Notifications.md).

## Links a store game opens

A store game's actions (Play, Install, Show in the store) open only the kinds of links that store
uses, and `https:` links. Anything else is refused with **Could not open '&lt;link&gt;': &lt;reason&gt;**.
See [Links that open](./Managing-Games.md#links-that-open) for the full rules.

---

## Steam

**Windows and Linux.** Finds installed games in every Steam library folder (also the Flatpak
Steam on Linux). Tools and runtimes (Proton, Steam Linux Runtime, Steamworks redistributables,
SteamVR) are left out; software is marked as an app.

- **Owned games:** either **Sign in** (works with private profiles too), or **Use a Steam Web
  API key instead**: create a key at [steamcommunity.com/dev/apikey](https://steamcommunity.com/dev/apikey),
  enter it and optionally your SteamID64 (empty: the account last signed in to the Steam client).
  A key only works if your profile's **game details are public**.
- **Running time and last started** are read from Steam's own playtime.
- **Categories:** your Steam collections become Questkeep categories of the same name
  (see [Categories](./Categories.md#categories-from-your-stores)).
- **Game details:** description, genres, tags, features (controller support, cloud saves, …),
  Steam review score, Metacritic score, covers and backgrounds.
- **On the game page:** how many people are playing right now, the latest news, and your
  achievements.
- Games start through Steam; **Install** and **Uninstall** use Steam's own dialogs; **Show in
  Steam** opens the game in your Steam library.
- Launch profiles can pass extra arguments through Steam (Steam asks once to allow it).

## Epic Games

**Windows** (Epic Games Launcher) and **Linux** (Heroic Games Launcher or Legendary).

- **Owned games and running time:** **Sign in**. On Linux, the libraries Heroic and Lutris have
  cached are used even without signing in.
- **Covers, backgrounds and descriptions** come from Epic's catalog, also without signing in.
  Epic has no genres; with an IGDB key, IGDB fills them in.
- **Uninstall:** Epic has no way to uninstall a single game from outside, so Questkeep opens the
  launcher's library, where you choose Uninstall. (Standalone Legendary on Linux uninstalls
  directly.)
- Game ids are the same on Windows and Linux.
- Installed games are read from the launcher's install records. Newer launchers keep a second
  list, which Questkeep also reads, so games are found even when the launcher couldn't write its
  usual one.

## GOG

**Windows** (GOG Galaxy or offline installers) and **Linux** (Heroic).

- Installed games are found with or without GOG Galaxy, including offline installers.
- **Owned games:** **Sign in**. On Linux, Heroic's cached library works without signing in.
- **Running time** and **tags**: read from GOG Galaxy's local database (Windows, with Galaxy). Your
  Galaxy tags become categories.
- **Game details** from GOG's catalog: description, genres, tags, age ratings, developers.
- **Option: Launch GOG games through GOG Galaxy.** Galaxy adds cloud saves, its overlay and
  playtime tracking. Off by default: games start directly.
- **Install** opens Galaxy's install dialog; **Uninstall** runs the game's own uninstaller.
- A game that starts through a link in its game folder opens that link only if it is a web
  (https) address. Any other link opens the game's page in GOG Galaxy, which starts it.

## Xbox / Microsoft Store

**Windows only.** Finds installed PC Game Pass and Microsoft Store games (the Xbox app doesn't
need to be running).

- **Owned games, running time and achievements:** **Sign in** with your Microsoft account. Questkeep
  lists the PC games in your Xbox title history, which includes Game Pass games you've played.
- **Covers, backgrounds and details** come from the Microsoft Store, without signing in.
- **Option: Don't import Game Pass games from my Xbox account.** Xbox can't tell a bought game
  from a Game Pass one, so with this on, games you bought that are also in Game Pass are left out
  too. Installed games are always kept.
- **Install** opens the Microsoft Store page; **Uninstall** opens Windows' "Installed apps",
  where you pick the game.
- Older UWP games in the protected `WindowsApps` folder can't be read and are skipped.

## Ubisoft Connect

**Windows only.** Finds installed games. Ubisoft has no sign-in for other apps.

- **Option: Import Ubisoft Connect games that are not installed.** Uses the list Ubisoft Connect
  keeps on your PC. It can include games you only looked at, played in a free weekend, or test
  versions. Off by default.
- Ubisoft provides no game details: add an IGDB key for descriptions and genres, and a SteamGridDB
  key for better covers (Ubisoft's are small).
- No running time import.

## EA app

**Windows only.** Finds installed games.

- **Owned games:** **Sign in** (EA's website sign-in; tick "Remember me").
- EA provides no details or artwork: IGDB and SteamGridDB fill in.
- Games start from their own executable (they may hand over to the EA app). **Install** goes
  through the EA app; **Uninstall** runs EA's uninstaller, which asks for administrator rights
  (Windows shows its usual prompt).
- **Running time and last started** are imported from your EA account (the EA app's own "time played"),
  for owned games, once you sign in.
- Games EA lists as several offers or editions (e.g. "Mass Effect 2 (2010)" twice) are imported
  once.

## Battle.net

**Windows only.** Finds installed games.

- **Owned games:** **Sign in** (Battle.net's website sign-in). Classic games with CD keys are left
  out. Battle.net signs you out after a while (the store's row in Settings says so too): sign in
  again when newly bought games are missing.
- Box art comes from Battle.net; details from IGDB if you have a key.
- **Install** opens the game in Battle.net; **Uninstall** runs Blizzard's uninstaller.
- No running time import.

## Amazon Games

**Windows** (Amazon Games app) and **Linux** (Heroic).

- **Owned games:** on Windows **Sign in** (this registers your PC as an Amazon Games device);
  on Linux Heroic's library is used. Prime Gaming in-game loot is left out. Questkeep sends Amazon
  only a value derived from your PC's Windows ID, so after an update of Questkeep, signing in again
  registers your PC as a new device.
- No game details from Amazon: IGDB and SteamGridDB fill in.
- **Uninstall** runs the game's own Amazon uninstaller, which asks to confirm (if it can't be
  found, Questkeep opens the Amazon Games app instead).

## Meta Horizon Link

**Windows only.** The Meta Quest PC app (formerly the Oculus app). Finds the PC VR games and apps
installed in all of its library folders; the app's own parts (the runtime, Home, Dash) are left
out.

- **Owned games:** found automatically in the data the Meta app keeps on your PC for offline use.
  No sign-in, but the list is as current as the Meta app's last time online: open it once after
  buying something. Only PC (Rift) titles are listed; Quest-only games can't run on the PC.
- **Names, square covers, wide backgrounds, icons and details** (description, genres, developer,
  store rating) come from the Meta app too. Its covers are square, so with a SteamGridDB key,
  SteamGridDB's portrait covers come first.
- The **running time** the Meta app counted on this PC is imported.
- Games start from their own executable, as the Meta app does; the VR runtime starts by itself.
  **Install** and **Show in Meta Horizon Link** open the game's page in the Meta app. The Meta app
  has no way to uninstall a game from outside: uninstall it in the Meta app's library.
- Titles the Meta store doesn't file under games (Bigscreen, for example) are marked as apps.

## Lutris

**Linux only.** Finds the games installed in Lutris, with running time, last started, categories and
local covers. Games using Lutris' Steam runner are left to the Steam store. Games from Lutris'
service libraries (other than Steam, Epic, GOG and Amazon, which go to their own stores) are
added as owned games.

## Heroic (sideloaded)

**Linux only.** Games you added to Heroic by hand ("Add a game"). Epic, GOG and Amazon games in
Heroic appear under their own stores.

---

## Prism Launcher (Minecraft)

Prism Launcher is no longer built into Questkeep: it is the **Prism Launcher** plugin
([questkeep/plugin-prism](https://github.com/questkeep/plugin-prism)). Install it from
**Settings → Plugins → Browse plugins…** once it is listed there, or from the zip of its
[latest release](https://github.com/questkeep/plugin-prism/releases) (see
[Using plugins](./Using-Plugins.md)). With the plugin, every Prism instance is a game in Questkeep
again, with its icon, running time and last started date.

- **Prism games already in your library stay** and still start without the plugin; they just
  don't sync. Once the plugin is installed, they sync again, with their running time, categories
  and combines kept.
- If your library has Prism games and the plugin isn't installed, the
  [notification bell](./Notifications.md) says **Prism Launcher is now a plugin** once; its **Install
  plugin** button opens the plugin browser at the plugin.
- **New Minecraft instance** is no longer in the **+** menu. To create an instance, open Prism
  (with the plugin installed, from **Open launcher** in the title bar) and press **Ctrl+N**; the
  new instance appears with the next sync.

## Buying games, activating keys and price comparison

The **+** (Add game) menu has a submenu for each kind of entry:

- **Add**: **Manual game…** and the ways to add games that stores and plugins offer.
- **Compare on**: the price comparison sites you add in
  [Settings → Price comparison](./Settings-Reference.md#price-comparison), each with its own icon (its
  favicon) once Questkeep has fetched it.
- **Buy from**: each store's shop.
- **Activate on**: where each store redeems a product key (a code you bought elsewhere, got in a
  bundle or as a gift). Questkeep only opens that page or dialog; you paste the key there yourself,
  and Questkeep never sees it.

Submenus without entries are left out. The entries you use most can sit at the top of the menu,
above the submenus: choose them under
[Settings → Window and tray → Title bar](./Settings-Reference.md#window-and-tray). By default that's
**Add a game…**.

![The + menu with its submenus](../images/add-game-menu.png)

Where each store's entries open:

| Store | Buy from | Activate on |
|---|---|---|
| Steam | The store in the Steam client | Steam's **Activate a Product on Steam** dialog |
| Epic Games | The store in the Epic Games Launcher | The redeem page on the Epic Games website |
| GOG | gog.com | The redeem page on gog.com |
| Ubisoft Connect | The Ubisoft Store website | Ubisoft Connect (then **Menu → Activate a key**); only when it is installed |
| EA app | ea.com | The redeem page on ea.com |
| Xbox | xbox.com | The Microsoft redeem page |
| Battle.net | The Battle.net shop | Your Battle.net account overview (**Redeem a code**) |
| Meta | The Meta store website | The Meta redeem page |
| Amazon Games | Prime Gaming | none: Prime Gaming codes are redeemed at the store the offer names |

Steam and Epic open in their launcher only while it is installed; otherwise, and when you tick
**Open the store and key activation in the browser** (Steam) or **Open the store in the browser**
(Epic) in the store's row of [Settings → Stores and accounts](./Settings-Reference.md#stores-and-accounts),
they open on the website.
