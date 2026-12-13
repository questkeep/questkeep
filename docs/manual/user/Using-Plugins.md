# Using plugins

> Plugins need **Questkeep 0.6 or newer**.

Plugins add to Questkeep:

| Kind | Adds |
|---|---|
| **Store** | Games from another store or launcher |
| **Extension** | Features: buttons in the title bar, menu entries, pages in the sidebar, settings, dialogs |
| **Theme** | New looks for Settings → Appearance |

One plugin can bring any combination. The easiest way to get a plugin is the
[plugin browser](#plugin-browser) (**Settings → Plugins → Browse plugins…**), which lists the
plugins of the Questkeep plugin registry. You can also install a plugin from a folder or a
`.zip` file, for example one you downloaded from its author's GitHub page.

## Plugin browser

**Settings → Plugins → Browse plugins…** opens the plugin browser. It lists the plugins of the
registry at [github.com/questkeep/plugins](https://github.com/questkeep/plugins). Every listed
plugin was reviewed before it was added.

![The plugin browser](../images/plugin-browser.png)

- **Search** box: finds plugins by name, author or tag. **Esc** clears the search.
- **Filter chips**: **Store**, **Extension** and **Theme** (what a plugin brings), **Installed**
  and **Updates** (only plugins with an update). Chips combine with the search.
- Each card shows the plugin's summary, its kinds, **Installed v…** if it is installed,
  **Pinned** and **Update available**. A card greyed out with "Not compatible" means no version
  of it runs in this Questkeep. Arrow keys move between the cards, Enter opens one.

![A plugin in the plugin browser, with its versions](../images/plugin-browser-detail.png)

A plugin's page shows its description, license, repository and homepage, and its **Versions**,
newest first. Each version shows its release date, download size and **What changed** notes, and
a badge **Installed** for the version you have and **Newest** for the latest one. Its button says
**Install**, **Update**, **Downgrade** or **Reinstall**, depending on what you have. **Back to the
list** (or Esc) returns to the list.

- Only versions that work in this Questkeep are listed. Withdrawn versions (**Withdrawn by the
  author**) and versions that need a newer Questkeep or plugin API (shown with the reason) are
  greyed out and cannot be installed.
- **Show all versions** lists the hidden ones too, so you can see why they are not offered.

**Installing from the browser**: click the version's button. Questkeep downloads the plugin and
checks its file against the hash in the registry; a file that does not match is refused. Then the
usual install dialog appears, with what the plugin brings, its permissions, the folders to choose, the release date, the
download size and its notes. Click **Install** to confirm.

**Updates**: if a newer version of an installed registry plugin is available, the plugin shows
**Update available**, the **Browse plugins…** button shows a badge with the number of updates, and
the plugin's row in Settings → Plugins has an **Update to vX** button. The **Updates** chip shows
only those plugins. How Questkeep finds new versions is described under [Updates](#updates).

**Downgrading and pinning**: you can install an older version from **Versions**. The dialog then
says that your data for the plugin is backed up first. An older version you choose is **Pinned**:
Questkeep does not update it automatically, and the card and the plugin's row show the **Pinned**
badge. Installing the newest version lifts the pin.

**Data backups**: before Questkeep switches a registry plugin to another version, it copies the
plugin's own data folder to a backup folder (`<data>/plugin-data-backup/<id>/<old version>/`). It
keeps the last 3 backups per plugin. The same backup is made before an install from a file or folder replaces a plugin. These are plugin data copies, separate from Questkeep's own
backups described in [Backups and data](./Backups-and-Data.md).

**Offline**: if the registry cannot be reached, the browser shows the last list it received, with
the notice **Offline: showing the list from** the date of that list. Installs need the internet
connection to download the plugin.

Plugins you installed from a folder or a file are shown as **Installed from a folder**. The
browser never updates them on its own, and only an install from the browser replaces them.

## Updates

Questkeep checks your installed plugins for new versions by itself: about 20 seconds after it
starts, and then every 12 hours while it runs. The check asks the registry only when at least one
installed plugin came from the registry. If the registry cannot be reached, the automatic check
stays silent.

When updates are found:

- The notification bell gets one entry, **N plugin updates available**, with a **View updates**
  button. It lists the updates that are pending and stays in the bell, across restarts, until you
  install them or dismiss it (the **x** on the entry, or **Clear all**); opening the bell or the
  dialog does not remove it. When another update appears the entry is updated, and it is marked
  as new again. A dismissed entry stays away until an update you have not seen shows up. See
  [Notifications](./Notifications.md).
- **Settings → Plugins → Updates** (with the number of updates) opens the **Plugin updates** dialog.
  It has one row per plugin, with its icon, its name, the version change (for example
  `0.1.0 → 0.2.0`), its **What changed** notes and an **Update** button.

![The Plugin updates dialog](../images/plugin-updates.png)

- **Update all** installs every update that asks for nothing new. Questkeep downloads and checks
  each update first, then asks you once to confirm, and installs them one after the other. A failure
  does not stop the others, and the dialog lists the result for each plugin.
- An update that asks for more than the version you have installed is marked **Needs your review:
  asks for …**. It asks for a new web address, a link type it may open, a folder you choose, an extension or another store.
  **Update all** leaves it out. Its own **Update** button opens the normal install dialog, which
  shows the new permissions.
- A plugin that **Needs your review** is skipped by **Update all**. Its row has its own **Update**
  button, which is also in the results after **Update all**. That button opens the normal install
  dialog, where you can see the new permissions and choose any folder the plugin asks for. Use it
  instead of **Update all** for that plugin.

Nothing is installed without your go-ahead. Plugins you pinned to an older version, and plugins you
installed from a folder or a file, are never offered updates.

- **Check for plugin updates** in Settings → Plugins turns the automatic check on and off (on by
  default).
- **Check now** runs the check at once, also when the switch is off, and tells you what it found,
  that everything is up to date, or that the registry cannot be reached. If no installed plugin came
  from the registry, it says so.
- Before Questkeep updates a plugin, it copies the plugin's data folder to a backup. See **Data
  backups** above.

## Installing a plugin from a file or folder

1. **Settings → Plugins**.
2. **Install from file…** for a `.zip`, or **Install from folder…** for a folder.
3. The dialog shows what the plugin is: its name, version, author, what it brings, and the
   folders and websites a store may access. If the plugin asks for a folder, choose it there
   (see [Folders a plugin asks for](#folders-a-plugin-asks-for)). Read it, then click **Install**.

The dialog's permission lists can include **Talks to programs on this PC or your local network**
(the plugin may contact programs on your own PC or network, not the internet) and **May open these
kinds of links** (for example `curseforge://`: the plugin's games may start or install through
that launcher's links; ordinary web links need no permission).

If the plugin has the **same id as one you already have**, from the plugin registry or the other
way round, the dialog says *"This replaces {name} {version} from the plugin registry. It keeps that
plugin's data and saved sign-ins. A backup of its data is made first."* (for a plugin installed
from a file or folder it says which one it replaces instead). Folders the old plugin could change
are listed under **Approve again**: tick them to keep them, otherwise the folder goes back to the
plugin's default. The install button then says **Replace and install**.

A **store** or **extension** plugin that does not come from the plugin registry has not been
reviewed by anyone, so the dialog shows a warning (theme-only plugins do not get one): *"This plugin does not come from the plugin registry, so nobody has
reviewed it. Only install plugins from authors and sources you trust."* Plugins installed from
the [plugin browser](#plugin-browser) do not show it.

![Installing a plugin](../images/plugin-install.png)

The plugin starts right away, no restart needed:

- a **store** is synced at once, and appears in Settings → Stores and accounts with its options;
- an **extension** adds its buttons, menu entries and pages, and its settings appear in Settings
  under the plugin's name;
- **themes** appear in Settings → Appearance.

Questkeep copies the plugin into its data folder, so you can delete the downloaded file afterwards.

## Managing plugins

![Settings → Plugins](../images/settings-plugins.png)

Each plugin's row shows what it is (Store, Extension, Theme) and its state (**Loaded**,
**Disabled**, **Failed to load** with the reason). A plugin's icon, if it has one, shows at the start of its row
and in the install dialog.

| Button | Does |
|---|---|
| **Details** | Where it was installed from, its stores, and the folders and websites they may access. **Folders the plugin does not get** lists folders it asked for that Questkeep refuses: its own data folder, or one that contains it. |
| **Disable** / **Enable** | Turns the plugin off and on. Its files and settings are kept. |
| **Reload** | Copies the plugin from where it was installed from again and restarts it |
| **Reload on change** | For plugin authors: reloads whenever the source folder changes |
| **Activity** | The [Activity](./Activity.md) page filtered to this plugin: the changes it made to your games, and what it did behind the scenes (installs, updates, errors, the websites it contacted) |
| **Remove…** | Unloads and deletes the plugin. Optionally also its own data. |

**Updating** a plugin: install the new version the same way, use the browser's version list, or
update it from the **Updates** dialog (see [Updates](#updates)). The dialog says which version it
replaces. Settings and data are kept.

**When a plugin goes away** (disabled or removed): games a store plugin imported **stay in your
library** (like the games of any store that isn't available); a theme you had chosen is replaced
by the default theme until the plugin is back.

## Folders a plugin asks for

Some store plugins read files that live wherever you keep them, such as a game manager's instances
folder or a library of ROMs. Such a plugin asks for a folder and leaves the place to you.

- **At the install**, the dialog has a **Choose the folders** block with a row for each such folder:
  - what the folder is (the label and the hint);
  - the path it points to now: the path you chose, **Default: &lt;path&gt;** while the plugin's default
    applies, or **Not set**;
  - **This folder was not found, so the plugin cannot see it.** in red when that folder does not exist;
  - **Choose…** to pick the folder, and **Use default** (shown once you have chosen a folder).

  You can install without choosing: a row that is not set or not found then shows **You can install
  anyway and choose this folder later in the plugin's settings.** The plugin starts with the folders
  you chose, so its first scan already sees them. If a folder is still not set and its default does
  not exist, Questkeep does not scan the plugin's stores right away and shows **Choose &lt;label&gt; in
  Settings > Plugins > &lt;plugin&gt; > Folders to list its games.**

  Before anything is installed, Questkeep checks the chosen folders. A folder it refuses (see below)
  stops the install with the reason, and an installed copy of the plugin stays as it was.

![Choosing a plugin's folders while installing it](../images/plugin-folders-install.png)

- **Later**, go to **Settings → Plugins**. The plugin's row has a **Folders** block with
  one entry per folder:
  - what the folder is (the label and the hint);
  - the path it points to now: the path you chose, **Default: &lt;path&gt;** while the plugin's default
    applies, or **Not set** when there is neither;
  - **This folder was not found, so the plugin cannot see it.** when that folder does not exist;
  - **Choose…** to pick the folder. The plugin's stores are then scanned again;
  - **Use default** (shown once you have chosen a folder) to go back to the default.

![A plugin's folders in Settings → Plugins](../images/plugin-folders.png)

The plugin can only **read** such a folder, never write to it, and it cannot choose or change the
folder itself. It sees only what you gave it.

Questkeep refuses some folders: its own data folder (where the library database, the settings and
every plugin's data are kept), a folder inside it, a folder that contains it (such as your home
folder or a drive root), and the plugin's own installed folder. The message is "That folder is
Questkeep's own data folder, or contains it. Choose another folder." The reason is that a plugin
reading such a folder could reach your library and settings, and read-only access would not stop
that.

Your choice is kept when the plugin is updated, reinstalled (also from another source) or switched
to another version from the plugin browser; the update dialog shows it already selected.
**Remove** deletes it along with the plugin.

## Is it safe?

Plugins are written by other people. What each kind can do:

- **Stores** run in a **sandbox**: they can only read the folders and reach the websites they
  declare (shown in the install dialog and under Details), and can't touch anything else on your
  PC. But the games they report are started as programs on your computer, like any game.
  A store can also declare that it **can read every file on the PC** or **the Windows registry**
  (read-only, never write): many launchers keep their library in places that differ per PC. Such a
  store could in theory send what it reads to the websites it lists, so look at those websites in
  the install dialog: they should be the store's own. Stores from the plugin browser are reviewed
  first; the install dialog warns when a plugin comes from a folder or a file instead. Stores with
  an account open a sign-in window that can only visit the sign-in domains listed in the install
  dialog.
- **Extensions** are JavaScript running inside Questkeep **with Questkeep's own rights**: they can
  do anything Questkeep can, including starting and removing games. There is no sandbox.
- **Themes** are only CSS. They can't run code, but they can change how everything looks, including
  hiding parts of the app.

**Only install plugins from people you trust**, as you would with any program.

To see what a plugin did, use its **Activity** button in Settings → Plugins. Changes an extension
makes to your games are listed under its name, and a store's web requests are listed per website
(host names and counts only; turn this off in [Settings → Activity](./Settings-Reference.md#activity)).
This helps you understand what happened, but it is not proof: an extension runs with Questkeep's
rights and could make a change look like your own.

## Making plugins

Want to make your own? The [Developer Manual](../developer/Developer-Manual.md) has step-by-step tutorials for
themes, extensions and stores.
