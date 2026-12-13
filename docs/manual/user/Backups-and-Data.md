# Backups and data

## Automatic backups

Questkeep backs up your library by itself: **once a week** by default, a minute after it starts,
in the background. It keeps the **last 5** backups.

A backup holds:

- the **library** (games, running time and sessions, favorites, categories, notes, views, your edits),
- the [activity log](./Activity.md) (`activity.sqlite`), so a restored library comes back with its own
  history,
- the **settings**,
- the **downloaded images** (covers, backgrounds, icons).

Not included: API keys and store sign-ins (they are in your system's credential store), store
browser sessions, plugins and their data, your own themes, caches and logs.

**Settings → Backups:**

| Setting | Default |
|---|---|
| Back up the library automatically | On |
| How often | Every time Questkeep starts / Once a day / **Once a week** |
| Backups to keep | 5 |
| Folder | `backups` in the data folder; **Change…** to pick another, e.g. a cloud-synced folder or another drive |

**Back up now** makes one right away. **Import backup…** restores a backup zip from anywhere
(see [Importing a backup from elsewhere](#importing-a-backup-from-elsewhere)). The list below shows
the backups in the folder.

If you quit Questkeep while a backup is being written, it asks whether to wait, keep Questkeep
open or quit now (which deletes the unfinished backup).

![Settings → Backups](../images/settings-backups.png)

## Restoring a backup

1. **Settings → Backups**, find the backup, **Restore…**.
2. Confirm with **Restore and restart**.

Questkeep first backs up your current library (so a restore can be undone), then replaces the
library, its activity log, settings and images with the backup and restarts. The activity log then
starts with **Restored the backup from …**; a backup from before the activity log existed
restores with an empty one. Your backup settings stay as they are.
API keys and sign-ins are not touched. A backup from a newer Questkeep version can't be restored
into an older one.

A restore is crash-safe. If Questkeep or the PC stops halfway, the next start finishes the
restore, or puts your library back as it was. The data a restore replaces is kept until the
restore has finished. While an unfinished restore remains, Questkeep does not open the library
(it shows the error instead of starting with an empty library); start it again and it goes on.

Separately, before an update changes the library's database format, Questkeep saves a copy of the
database next to the backups (`library-<date>-schema<N>.sqlite`, the last 5 kept).

### Importing a backup from elsewhere

A backup doesn't have to be in the backup folder: **Settings → Backups → Import backup…** lets you
pick any Questkeep backup `.zip` (from a USB stick, a cloud folder, another PC).

1. Questkeep checks the file first. A file that isn't a Questkeep backup is refused ("… is not a
   Questkeep backup."), and so is a backup made by a newer Questkeep version ("This backup was
   made by Questkeep X.Y, which is newer than this version. Update Questkeep, then restore it.").
   Nothing changes in either case.
2. **Import this backup?** shows the backup's date and the Questkeep version that made it. Confirm
   with **Import and restart**.
3. Questkeep backs up your current library first, then restarts to finish the import.

A backup from an older Questkeep version is brought up to date when the restored library opens.

You can also restore a backup right from the [first-run setup](./First-Steps.md#coming-from-another-pc-or-a-reinstall): **Restore
from a backup…** on the welcome step.

## Moving to a new PC

1. On the old PC: **Back up now**, and copy the newest backup zip to the new PC.
2. On the new PC: install Questkeep and, on the first-run setup's welcome step, choose **Restore
   from a backup…** and pick the zip. (Later: **Settings → Backups → Import backup…**.)
3. Sign in to your stores again and re-enter your API keys (they are not part of backups).
4. Reinstall your plugins.

## The data folder

| System | Folder |
|---|---|
| Windows | `%APPDATA%\questkeep` |
| Linux | `~/.local/share/questkeep` |
| [Portable](./Installation.md#portable-mode) | `data` next to the exe |

**Settings → About** shows it and opens it. Inside:

| Item | What it is |
|---|---|
| `library.sqlite` | The library database |
| `activity.sqlite` | The [activity log](./Activity.md) |
| `settings.json` | Your settings (no keys or passwords) |
| `images/` | Downloaded covers, backgrounds and icons |
| `backups/` | Automatic backups (unless you chose another folder) |
| `logs/` | Log files, one per day, the last 7 kept |
| `cache/` | Store answers kept between runs; safe to delete |
| `webview/` | The browser sessions of the Steam, Battle.net and EA sign-ins |
| `plugins/` | Installed plugins |
| `plugin-data/` | Plugins' own data and settings |
| `themes/` | Themes you made in the theme editor |
| `window.json` | The window's last position and size |

API keys and store sign-in tokens are kept in the system's credential store (Windows Credential
Manager or the Linux keyring) under `dev.masch0212.questkeep`, never in this folder.
