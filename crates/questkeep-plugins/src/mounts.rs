//! The one gate every folder a plugin's stores see goes through.
//!
//! Questkeep's data folder holds the library, the settings, every plugin's code and data and the
//! compiled plugins (machine code the app loads). A plugin that could write there could run code
//! in the app; one that could read it would see what other plugins keep. So a folder mount
//! (`permissions.read`, a chosen folder or a folder default) that is, contains or lies in the data
//! folder, `plugins/` or `plugin-compiled/` is never mounted: it is skipped, logged and shown in
//! the plugin's details. The drive mounts of `permissions.filesystem` are the declared exception
//! (see DECISIONS "Plugin trust"): read-only, never writable.
//!
//! A [`Mount`] can only be made here, so the sandbox cannot be handed a folder that was not
//! checked.

use std::path::{Component, Path, PathBuf};

use questkeep_core::paths::DataPaths;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A host folder the sandbox may preopen, and where the plugin sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mount {
    host: PathBuf,
    guest: String,
    writable: bool,
    /// Made by [`MountPolicy::check`] (checked again when an instance starts); `false` only for
    /// the drives of `permissions.filesystem`.
    checked: bool,
}

impl Mount {
    pub fn host(&self) -> &Path {
        &self.host
    }

    pub fn guest(&self) -> &str {
        &self.guest
    }

    pub fn writable(&self) -> bool {
        self.writable
    }

    /// A mount for tests of the path translation, which never mounts anything.
    #[cfg(test)]
    pub fn for_tests(host: impl Into<PathBuf>, guest: &str, writable: bool) -> Self {
        Self {
            host: host.into(),
            guest: guest.to_string(),
            writable,
            checked: true,
        }
    }
}

/// Why a folder was not mounted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SkipReason {
    /// The folder is Questkeep's data folder or lies in it (or in its plugin folders).
    InsideData,
    /// The folder contains Questkeep's data folder (a drive, the home folder, ...).
    ContainsData,
    /// The path is not a full path, so it is unclear where it points.
    NotAbsolute,
}

/// A folder permission that was not mounted, for the plugin's details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkippedMount {
    /// Where the stores would have seen it (`/store`).
    pub mount: String,
    /// The host path it pointed to.
    pub path: String,
    pub reason: SkipReason,
}

/// The folders no folder mount may touch.
#[derive(Debug, Clone)]
pub(crate) struct MountPolicy {
    /// Normalized (see [`normal`]): the data folder, `plugins/` and `plugin-compiled/`.
    forbidden: Vec<String>,
}

impl MountPolicy {
    pub fn new(paths: &DataPaths) -> Self {
        Self {
            forbidden: [
                paths.root().to_path_buf(),
                paths.plugins_dir(),
                paths.plugin_compiled_dir(),
            ]
            .iter()
            .map(|dir| normal(&resolved(dir)))
            .collect(),
        }
    }

    /// `host` mounted at `guest`, unless it is, contains or lies in one of the forbidden folders
    /// (compared after resolving links, without case on Windows), or is not a full path.
    pub fn check(&self, host: PathBuf, guest: &str, writable: bool) -> Result<Mount, SkippedMount> {
        match self.refusal(&host) {
            Some(reason) => Err(SkippedMount {
                mount: guest.to_string(),
                path: host.display().to_string(),
                reason,
            }),
            None => Ok(Mount {
                host,
                guest: guest.to_string(),
                writable,
                checked: true,
            }),
        }
    }

    /// Why `host` may not be mounted, if it may not.
    pub fn refusal(&self, host: &Path) -> Option<SkipReason> {
        if !host.is_absolute() {
            return Some(SkipReason::NotAbsolute);
        }
        let path = normal(&resolved(host));
        self.forbidden.iter().find_map(|folder| {
            if is_below(&path, folder) {
                Some(SkipReason::InsideData)
            } else if is_below(folder, &path) {
                Some(SkipReason::ContainsData)
            } else {
                None
            }
        })
    }

    /// Whether a mount may still be preopened now (a folder can change into a link after the
    /// plugin loaded). The drives of `permissions.filesystem` always may.
    pub fn still_allowed(&self, mount: &Mount) -> bool {
        !mount.checked || self.refusal(&mount.host).is_none()
    }

    /// The drives (or the root) of `permissions.filesystem`, read-only. They contain the data
    /// folder by design: the plugin declared reading every file (DECISIONS "Plugin trust").
    pub fn whole_file_system(roots: Vec<(PathBuf, String)>) -> Vec<Mount> {
        roots
            .into_iter()
            .map(|(host, guest)| Mount {
                host,
                guest,
                writable: false,
                checked: false,
            })
            .collect()
    }
}

/// `path` with `.` and `..` resolved by name, then links resolved as far as it exists (a folder
/// that is not there yet is judged by where its existing parent really is).
fn resolved(path: &Path) -> PathBuf {
    let mut lexical = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                lexical.pop();
            }
            other => lexical.push(other),
        }
    }
    let mut existing = lexical.as_path();
    let mut missing = Vec::new();
    loop {
        if let Ok(mut real) = std::fs::canonicalize(existing) {
            real.extend(missing.iter().rev());
            return real;
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                missing.push(name.to_os_string());
                existing = parent;
            }
            _ => return lexical,
        }
    }
}

/// A path for comparing: `/` separators, no `\\?\` prefix, no trailing separator, lowercase on
/// Windows.
fn normal(path: &Path) -> String {
    let text = path.to_string_lossy();
    let text = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_string(),
    };
    let text = text.replace('\\', "/");
    let text = text.trim_end_matches('/');
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.to_string()
    }
}

/// `path` is `folder` or below it (both normalized).
fn is_below(path: &str, folder: &str) -> bool {
    path == folder
        || path
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
        // A root (`/`, `c:`) contains everything.
        || folder.is_empty()
        || (folder.ends_with(':') && path.starts_with(folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        _tmp: tempfile::TempDir,
        outside: PathBuf,
        paths: DataPaths,
    }

    fn fixture() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let outside = tmp.path().join("games");
        std::fs::create_dir_all(&outside).unwrap();
        let paths = DataPaths::new(tmp.path().join("data"));
        std::fs::create_dir_all(paths.plugins_dir()).unwrap();
        std::fs::create_dir_all(paths.plugin_compiled_dir()).unwrap();
        std::fs::create_dir_all(paths.plugin_data_dir().join("other")).unwrap();
        Fixture {
            outside,
            paths,
            _tmp: tmp,
        }
    }

    #[test]
    fn folders_outside_the_data_folder_are_mounted() {
        let fx = fixture();
        let policy = MountPolicy::new(&fx.paths);
        for writable in [false, true] {
            let mount = policy
                .check(fx.outside.clone(), "/games", writable)
                .unwrap();
            assert_eq!(mount.host(), fx.outside);
            assert_eq!(mount.guest(), "/games");
            assert_eq!(mount.writable(), writable);
            assert!(policy.still_allowed(&mount));
        }
        // A folder that does not exist yet is judged by its name.
        let later = fx.outside.join("later/sub");
        assert!(policy.check(later, "/later", true).is_ok());
        // A name that only starts like the data folder is another folder.
        let sibling = fx.paths.root().with_file_name("data-other");
        assert!(policy.check(sibling, "/x", true).is_ok());
    }

    #[test]
    fn the_data_folder_and_what_contains_it_are_skipped() {
        let fx = fixture();
        let policy = MountPolicy::new(&fx.paths);
        let root = fx.paths.root().to_path_buf();
        for (path, reason) in [
            (root.clone(), SkipReason::InsideData),
            (fx.paths.plugins_dir(), SkipReason::InsideData),
            (fx.paths.plugins_dir().join("p"), SkipReason::InsideData),
            (fx.paths.plugin_compiled_dir(), SkipReason::InsideData),
            (
                fx.paths.plugin_compiled_dir().join("p/x"),
                SkipReason::InsideData,
            ),
            (
                fx.paths.plugin_data_dir().join("other"),
                SkipReason::InsideData,
            ),
            // Missing folders inside it, and paths that walk into it.
            (root.join("library.db.d"), SkipReason::InsideData),
            (fx.outside.join("../data/plugins"), SkipReason::InsideData),
            (
                root.parent().unwrap().to_path_buf(),
                SkipReason::ContainsData,
            ),
            (PathBuf::from("relative/dir"), SkipReason::NotAbsolute),
        ] {
            for writable in [false, true] {
                let skipped = policy
                    .check(path.clone(), "/m", writable)
                    .expect_err(&path.display().to_string());
                assert_eq!(skipped.reason, reason, "{}", path.display());
                assert_eq!(skipped.mount, "/m");
            }
        }
        // A drive or the root contains everything.
        let top = root
            .ancestors()
            .last()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        assert_eq!(policy.refusal(&top), Some(SkipReason::ContainsData));
    }

    #[cfg(windows)]
    #[test]
    fn case_and_separators_do_not_matter_on_windows() {
        let fx = fixture();
        let policy = MountPolicy::new(&fx.paths);
        let shouted = PathBuf::from(
            fx.paths
                .plugins_dir()
                .display()
                .to_string()
                .to_uppercase()
                .replace('\\', "/"),
        );
        assert_eq!(policy.refusal(&shouted), Some(SkipReason::InsideData));
    }

    #[test]
    fn the_whole_file_system_is_the_declared_exception_and_read_only() {
        let fx = fixture();
        let policy = MountPolicy::new(&fx.paths);
        let mounts =
            MountPolicy::whole_file_system(vec![(fx.paths.root().to_path_buf(), "/host/c".into())]);
        assert!(!mounts[0].writable());
        assert!(policy.still_allowed(&mounts[0]));
    }

    #[test]
    fn a_folder_that_became_a_forbidden_one_is_not_opened_any_more() {
        let fx = fixture();
        let policy = MountPolicy::new(&fx.paths);
        let mount = Mount {
            host: fx.paths.plugins_dir(),
            guest: "/x".into(),
            writable: false,
            checked: true,
        };
        assert!(!policy.still_allowed(&mount));
    }
}
