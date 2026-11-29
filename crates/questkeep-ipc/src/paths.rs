//! Which data folder a program works on. `questkeep` and `qk` use the same rule, so a `qk` next to
//! a portable `questkeep.exe` reaches that copy without any flag.

use std::path::{Path, PathBuf};

/// Name of the marker file that enables portable mode when placed next to the executable.
pub const PORTABLE_MARKER: &str = "portable.txt";
/// The data folder of a portable copy, next to its executable.
pub const PORTABLE_DATA_DIR: &str = "data";
const APP_DIR_NAME: &str = "questkeep";

/// A data folder and how it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRoot {
    pub path: PathBuf,
    /// Found through `portable.txt`.
    pub portable: bool,
}

/// The rule of the app: `<exe dir>/data` when `portable.txt` sits in `exe_dir`, otherwise the OS
/// app-data folder (`%APPDATA%\questkeep`, `~/.local/share/questkeep`).
pub fn resolve(exe_dir: Option<&Path>) -> Result<DataRoot, String> {
    if let Some(dir) = exe_dir
        && dir.join(PORTABLE_MARKER).is_file()
    {
        return Ok(DataRoot {
            path: dir.join(PORTABLE_DATA_DIR),
            portable: true,
        });
    }
    let base = dirs::data_dir()
        .ok_or_else(|| "Could not determine the user's app-data directory".to_string())?;
    Ok(DataRoot {
        path: base.join(APP_DIR_NAME),
        portable: false,
    })
}

/// The folder of the running executable.
pub fn current_exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
}

/// A folder the user named (`qk --data-dir`): a portable copy's folder (with `portable.txt`)
/// means its data folder, anything else is the data folder itself.
pub fn explicit(path: &Path) -> DataRoot {
    if path.join(PORTABLE_MARKER).is_file() {
        DataRoot {
            path: path.join(PORTABLE_DATA_DIR),
            portable: true,
        }
    } else {
        DataRoot {
            path: path.to_path_buf(),
            portable: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_marker_next_to_the_executable_wins() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(PORTABLE_MARKER), "").unwrap();
        let root = resolve(Some(dir.path())).unwrap();
        assert_eq!(root.path, dir.path().join("data"));
        assert!(root.portable);
    }

    #[test]
    fn without_marker_it_is_the_app_data_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = resolve(Some(dir.path())).unwrap();
        assert!(!root.portable);
        assert!(root.path.ends_with(APP_DIR_NAME));
    }

    #[test]
    fn explicit_folder_of_a_portable_copy_means_its_data_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(explicit(dir.path()).path, dir.path());
        std::fs::write(dir.path().join(PORTABLE_MARKER), "").unwrap();
        assert_eq!(explicit(dir.path()).path, dir.path().join("data"));
    }
}
