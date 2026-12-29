# Categories and completion statuses

## Categories

Categories are your own labels for games: "Couch co-op", "Comfort games", "With the kids",
"Finish this year". A game can be in any number of categories.

**Assigning categories**

- On the game page, **Library** card: **Add a category** opens a picker. Type to find a
  category, or type a new name and press Enter to **create** it.
- Game menu → **Categories** (tick as many as you like).
- With several games selected: **Change all** → Categories, to add or take off one category for
  all of them.
- Edit game → General.

**Using them:** filter by category (Filters → Category, also "No category"), group by category
(**Group by → Category**), or add the **Categories** column to a list.

### Managing categories

**Settings → Organizing** lists all categories:

- **Add category** creates one.
- Drag a row by its handle (or Alt+Up/Down) to set the **order**: grouped views and the
  category filter follow it.
- Each row can be **renamed**, **merged into** another category (its games move over), or
  **deleted** (the games stay; they just lose the category).

![Settings → Organizing](../images/settings-categories.png)

### Categories from your stores

Your groupings in the stores come along:

| Store | Becomes categories |
|---|---|
| Steam | Your collections (not dynamic collections, and not "Favorites" / "Hidden") |
| GOG Galaxy | Your tags |
| Lutris | Your categories |
| Store plugins | Whatever the plugin reports |

Each one syncs into a Questkeep category of the same name, marked "Synced with {store}". To
combine store groupings, **merge** their categories: "Couch" from Steam and "couch co-op" from GOG
can both feed your "Couch co-op". **Separate {store}'s "…"** gives a store grouping its own
category again. A deleted synced category comes back with the next sync.

#### Writing your categories back

Steam and GOG Galaxy can also receive your Questkeep categories. Edit your categories as you like,
then press **Write categories to Steam** (or **GOG Galaxy**) under Settings → Stores and accounts →
the store. Steam's collections or GOG Galaxy's tags then match your categories.

A category synced with the store keeps the store's name there: if your "RPG" is synced with
Steam's "Role-Playing", Steam gets "Role-Playing", not a new "RPG" collection. A category merged
from several of the store's groupings writes all of them, so a game in your "Couch co-op" lands in
both "Couch" and "couch co-op". Categories not synced with the store are written under their own
name.

- The store's app must be **closed** (Steam and GOG Galaxy rewrite their files while they run). If
  it is running, Questkeep asks you to close it; press **Try again** afterwards.
- Before each change Questkeep keeps a copy of the store's data as it was, replacing the copy of
  the previous write (`cloud-storage-namespace-1.json.questkeep-backup` for Steam,
  `galaxy-2.0.db.questkeep-backup` for GOG Galaxy). **Restore backup**, next to the button, puts
  that copy back after asking, so the store's collections or tags are as they were before the
  last write; what you changed in the store since then is lost. Your Questkeep categories stay as
  they are. The store's app must be closed for this too.
- Steam's dynamic collections, "Favorites" and "Hidden" are never touched. Collections that don't
  exist yet are created. Steam uploads the changed collections to Steam Cloud the next time it
  starts, so your other PCs get them too; restoring the backup is uploaded the same way, and
  collections the last write created are deleted.
![The Write categories to Steam and Restore backup buttons in Settings](../images/write-categories.png)

- Nothing is written automatically. From a terminal: `qk store write-categories steam` and
  `qk store restore-categories steam`.
  Store plugins can offer the button too.

## Automatic categories

A category can fill itself: give it a **filter**, and every game that matches gets the category.

1. Settings → Organizing, click the **wand** button of a category.
2. Set the filters, exactly as in a [view's filter panel](./Search-and-Filters.md#filters). The list on
   the right shows which games match, live.
3. **Save and apply**.

![An automatic category](../images/auto-category.png)

- Matching games get the category **now**, and **later** whenever games are added or updated (a
  new purchase, new metadata).
- A game **loses** the category again when it stops matching, unless you added it **by hand**.
  Turn on **Keep games in the category when they stop matching** in the dialog to keep them.
- You can still add games **by hand**.
- A game you **take the category off** is not given it again.

The category is marked **Auto**. Examples: "Short games" (Time to beat < 5 h), "Roguelikes" (Tags:
any of Roguelike, Roguelite), "VR" (Features: any of VR Support, VR Only).

## Completion statuses

A completion status says how far you got with a game: by default **Not Played**, **Played** and
**Beaten**. Each game has one (apps have none).

**Setting it:** the **Status** in the game page's header, the game menu → **Completion status**,
**Change all** for several games, or Edit game → General.

**Using it:** sort by it, group by it, filter by it, or show it as a column.

**Settings → Organizing → Completion statuses:**

- **Add status** ("Abandoned", "On hold", "100 %", "Endless"), rename, remove (Questkeep asks which
  status the affected games get instead).
- Drag to reorder: the order is also the sort order, and when combining games the status further
  down the list wins.
- **New games get**: the status new games start with (Not Played).
- **When a game is started for the first time**: set it to a status (Played), or leave the status
  alone. Only games that still have the status new games get are changed.
