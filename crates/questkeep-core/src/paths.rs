//! Data directory layout and resolution (app-data or portable mode).

use std::path::{Path, PathBuf};

use crate::error::{CoreError, Result};

/// Name of the marker file that enables portable mode when placed next to the executable.
pub const PORTABLE_MARKER: &str = questkeep_ipc::paths::PORTABLE_MARKER;

/// All on-disk locations used by Questkeep, derived from one root directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataPaths {
    root: PathBuf,
    portable: bool,
}

impl DataPaths {
    /// Uses `root` directly (tests, custom locations).
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            portable: false,
        }
    }

    /// Resolves the data root: `<exe dir>/data` when `portable.txt` sits next to the executable,
    /// otherwise the OS app-data directory (`%APPDATA%\questkeep`, `~/.local/share/questkeep`).
    /// The rule is shared with the command line (`questkeep_ipc::paths`).
    pub fn resolve() -> Result<Self> {
        let exe_dir = questkeep_ipc::paths::current_exe_dir();
        let root = questkeep_ipc::paths::resolve(exe_dir.as_deref()).map_err(CoreError::Invalid)?;
        Ok(Self {
            root: root.path,
            portable: root.portable,
        })
    }

    /// The pipe the command line reaches this data folder's app on.
    pub fn endpoint(&self) -> questkeep_ipc::Endpoint {
        questkeep_ipc::Endpoint::for_data_root(&self.root)
    }

    /// Creates the root, images and logs directories if missing.
    pub fn ensure_dirs(&self) -> Result<()> {
        std::fs::create_dir_all(&self.root)?;
        std::fs::create_dir_all(self.images_dir())?;
        std::fs::create_dir_all(self.logs_dir())?;
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn is_portable(&self) -> bool {
        self.portable
    }

    pub fn database_file(&self) -> PathBuf {
        self.root.join("library.sqlite")
    }

    /// The activity log (see [`crate::activity`]).
    pub fn activity_file(&self) -> PathBuf {
        self.root.join(crate::activity::FILE_NAME)
    }

    /// Left by a restore for the first start after it: when the restored backup was made.
    pub fn restored_marker(&self) -> PathBuf {
        self.root.join("restored-backup.json")
    }

    pub fn images_dir(&self) -> PathBuf {
        self.root.join("images")
    }

    /// Icons of the shortcuts Questkeep made (they must outlive the image cache).
    pub fn tool_icons_dir(&self) -> PathBuf {
        self.images_dir().join("tool-icons")
    }

    pub fn shortcut_icons_dir(&self) -> PathBuf {
        self.root.join("shortcut-icons")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    /// Store answers kept between runs (e.g. the Epic catalog); safe to delete.
    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }

    /// Browser profiles of store sessions (one folder per store; Steam keeps its sign-in there).
    pub fn webview_dir(&self) -> PathBuf {
        self.root.join("webview")
    }

    /// Installed plugins: one folder per plugin and `plugins.json`, the list of them.
    pub fn plugins_dir(&self) -> PathBuf {
        self.root.join("plugins")
    }

    /// What plugins store themselves (one folder per plugin); survives updates of the plugin.
    pub fn plugin_data_dir(&self) -> PathBuf {
        self.root.join("plugin-data")
    }

    /// Plugin zips downloaded from the plugin registry: `<id>/<version>.zip`. The installed
    /// registry plugin's `source` points here, so Reload works offline.
    pub fn plugin_cache_dir(&self) -> PathBuf {
        self.root.join("plugin-cache")
    }

    /// Plugins' WebAssembly compiled to machine code (one folder per plugin), so starting the app
    /// does not compile them again. Safe to delete: it is rebuilt on the next load.
    pub fn plugin_compiled_dir(&self) -> PathBuf {
        self.root.join("plugin-compiled")
    }

    /// Copies of a plugin's data taken before an update or downgrade replaced it:
    /// `<id>/<old version>/`.
    pub fn plugin_data_backup_dir(&self) -> PathBuf {
        self.root.join("plugin-data-backup")
    }

    /// Themes made in the theme editor, one JSON file each (see [`crate::user_themes`]).
    pub fn themes_dir(&self) -> PathBuf {
        self.root.join("themes")
    }

    /// Where the main window was last placed.
    pub fn window_file(&self) -> PathBuf {
        self.root.join("window.json")
    }

    /// When Questkeep started and ended lately (see [`crate::safe_mode`]).
    pub fn starts_file(&self) -> PathBuf {
        self.root.join("starts.log")
    }

    /// What the window showed before an update restart (see [`crate::resume`]).
    pub fn resume_file(&self) -> PathBuf {
        self.root.join("resume.json")
    }

    /// Errors and warnings kept for the notification bell (see [`crate::notifications`]).
    pub fn notifications_file(&self) -> PathBuf {
        self.root.join("notifications.json")
    }

    /// Script files of game scripts written in Questkeep or imported (see [`crate::scripts`]).
    pub fn scripts_dir(&self) -> PathBuf {
        self.root.join("scripts")
    }

    /// Output of script runs, one file per run, the newest kept.
    pub fn script_logs_dir(&self) -> PathBuf {
        self.logs_dir().join("scripts")
    }

    /// Turns a path stored relative to the data root into an absolute path.
    pub fn absolute(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_is_relative_to_root() {
        let paths = DataPaths::new("/tmp/qk");
        assert_eq!(paths.database_file(), Path::new("/tmp/qk/library.sqlite"));
        assert_eq!(paths.images_dir(), Path::new("/tmp/qk/images"));
        assert_eq!(
            paths.absolute("images/a.jpg"),
            Path::new("/tmp/qk/images/a.jpg")
        );
        assert!(!paths.is_portable());
    }

    #[test]
    fn ensure_dirs_creates_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = DataPaths::new(tmp.path().join("data"));
        paths.ensure_dirs().unwrap();
        assert!(paths.images_dir().is_dir());
        assert!(paths.logs_dir().is_dir());
    }
}
