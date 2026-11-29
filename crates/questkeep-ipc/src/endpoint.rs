//! The pipe of a data folder. Its name depends on the folder only, so whichever program owns a
//! library is reachable under one name, and two programs can never both own it.

use std::path::{Path, PathBuf};

/// Where the app of a data folder listens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    #[cfg(windows)]
    name: String,
    #[cfg(not(windows))]
    path: PathBuf,
    data_root: PathBuf,
}

impl Endpoint {
    /// The endpoint of `data_root`. Windows: `\\.\pipe\questkeep-<hash>` of the canonical,
    /// lowercased folder. Elsewhere: `<data_root>/questkeep.sock`.
    pub fn for_data_root(data_root: &Path) -> Self {
        let canonical = std::fs::canonicalize(data_root).unwrap_or_else(|_| data_root.into());
        Self::from_canonical(data_root, &canonical)
    }

    fn from_canonical(data_root: &Path, canonical: &Path) -> Self {
        #[cfg(windows)]
        {
            // Paths are case-insensitive on Windows.
            let key = canonical.to_string_lossy().to_lowercase();
            Self {
                name: format!(r"\\.\pipe\questkeep-{:016x}", fnv1a(key.as_bytes())),
                data_root: data_root.to_path_buf(),
            }
        }
        #[cfg(not(windows))]
        {
            Self {
                path: canonical.join("questkeep.sock"),
                data_root: data_root.to_path_buf(),
            }
        }
    }

    /// The pipe name (Windows) or socket path, for messages.
    pub fn address(&self) -> String {
        #[cfg(windows)]
        {
            self.name.clone()
        }
        #[cfg(not(windows))]
        {
            self.path.display().to_string()
        }
    }

    /// The data folder it belongs to.
    pub fn data_root(&self) -> &Path {
        &self.data_root
    }

    #[cfg(windows)]
    pub(crate) fn pipe_name(&self) -> &str {
        &self.name
    }

    #[cfg(not(windows))]
    pub(crate) fn socket_path(&self) -> &Path {
        &self.path
    }
}

/// 64-bit FNV-1a: stable across Rust versions and builds (unlike `DefaultHasher`).
#[cfg(any(windows, test))]
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_is_stable() {
        // Reference values of 64-bit FNV-1a.
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn same_folder_same_endpoint_other_folder_other_endpoint() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        assert_eq!(
            Endpoint::for_data_root(a.path()),
            Endpoint::for_data_root(a.path())
        );
        assert_ne!(
            Endpoint::for_data_root(a.path()).address(),
            Endpoint::for_data_root(b.path()).address()
        );
    }

    #[cfg(windows)]
    #[test]
    fn case_does_not_matter_on_windows() {
        let upper = Endpoint::from_canonical(Path::new("C:\\Q"), Path::new("C:\\Data\\Q"));
        let lower = Endpoint::from_canonical(Path::new("c:\\q"), Path::new("c:\\data\\q"));
        assert_eq!(upper.address(), lower.address());
        assert!(upper.address().starts_with(r"\\.\pipe\questkeep-"));
    }
}
