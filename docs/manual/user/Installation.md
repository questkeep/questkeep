# Installation

Questkeep runs on **Windows 10 and 11** (64-bit) and **Linux** (64-bit). Download it from the
[latest release](https://github.com/questkeep/questkeep/releases/latest).

## Which file to download

| System | File | Notes |
|---|---|---|
| Windows | `Questkeep_X.Y.Z_x64-setup.exe` | **Recommended.** The installer. Updates itself. |
| Windows | `Questkeep_X.Y.Z_x64_en-US.msi` | The same as an MSI package, for managed PCs. Updates itself. |
| Windows | `Questkeep_X.Y.Z_x64_portable.exe` | No installation. See [portable mode](#portable-mode). Doesn't update itself. |
| Linux | `Questkeep_X.Y.Z_amd64.AppImage` | Runs on most distributions. Make it executable (`chmod +x`) and start it. Updates itself. |
| Linux | `Questkeep_X.Y.Z_amd64.deb` | Debian, Ubuntu, Mint, Pop!_OS: `sudo apt install ./Questkeep_….deb` |
| Linux | `Questkeep-X.Y.Z-1.x86_64.rpm` | Fedora, openSUSE: `sudo dnf install ./Questkeep-….rpm` |

The `.sig` files and `latest.json` next to them are for the automatic updates; you don't need
them.

The Windows installers and the portable exe are **not signed with a code-signing certificate**, so
Windows SmartScreen may show "Windows protected your PC" the first time you start one. Click
**More info**, then **Run anyway**, if you downloaded the file from the release page above.
Questkeep's own updates are still verified: the app only installs an update that is signed with
the project's update key.

### Linux: the keyring

Questkeep keeps store sign-ins and API keys in your system's **credential store**, never in plain
files. On Linux that is the Secret Service, provided by GNOME Keyring or KWallet, which almost
every desktop has. Without one, signing in to a store or saving a key fails with "Could not store
the API key in the system keyring".

## First start

On the very first start Questkeep looks for your installed stores and imports their games right
away, and a short setup dialog helps you sign in to stores and add optional keys. See
[First steps](./First-Steps.md).

## Updates

Installed copies keep themselves up to date:

- About five seconds after every start, Questkeep checks for a new version.
- When one is out, an **Update to X.Y.Z** button appears in the title bar (and in the tray). It
  opens the update dialog with the release notes.
- **Install and restart** downloads the update, installs it without further questions and reopens
  Questkeep where you were.
- **Settings → Updates → Check for updates** checks on demand.

Updates are signed: Questkeep only installs an update that carries the project's signature.

![The update dialog](../images/update-dialog.png)

## Portable mode

The portable exe can run from any folder, including a USB stick:

1. Put `Questkeep_X.Y.Z_x64_portable.exe` into a folder of its own.
2. Create an **empty file named `portable.txt`** next to it.
3. Start the exe. All of Questkeep's data (library, settings, covers, logs, backups) now lives in a
   `data` folder next to it.

Without `portable.txt`, even the portable exe uses the normal data folder.

Good to know:

- A portable copy **doesn't update itself**. It tells you when a new version is out and links to
  the release page; replace the exe with the new one.
- Store sign-ins and API keys are still kept in the system's credential store, so they are shared
  with an installed copy on the same PC. The website sign-ins of Steam, Battle.net and EA are an
  exception: they live in the data folder, so a portable copy needs its own sign-in for those.
- `portable.txt` works with every copy, not just the portable exe.

## Command line

The installers also install `qk`, Questkeep's [command line](./Command-Line-qk.md); the Windows
installer adds it to your PATH. For a portable copy, put `qk.exe` from the release's
`qk_<version>_windows_x64.zip` next to the portable exe.

## Where Questkeep keeps its data

| System | Folder |
|---|---|
| Windows | `%APPDATA%\questkeep` (`C:\Users\<you>\AppData\Roaming\questkeep`) |
| Linux | `~/.local/share/questkeep` |
| Portable | `data` next to the exe |

**Settings → About** shows the folder and opens it. What's inside is described in
[Backups and data](./Backups-and-Data.md).

## Uninstalling

- **Windows:** Settings → Apps → Installed apps → Questkeep → Uninstall.
- **Linux:** remove the package (`sudo apt remove questkeep`, `sudo dnf remove questkeep`) or
  delete the AppImage.

Uninstalling leaves your data folder in place, so a reinstall picks up where you left off. Delete
the folder if you want everything gone. Sign-ins and keys are in the system's credential store
under `dev.masch0212.questkeep`; signing out of the stores before uninstalling removes them.
Questkeep never touches your games themselves.
