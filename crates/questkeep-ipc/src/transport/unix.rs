//! Unix domain sockets in the data folder. The claim happens under a lock file next to the socket
//! (`<socket>.lock`), held while the app runs: two starts can't both find the socket stale and
//! replace each other's (review finding I9). A socket file nobody answers on is left from a crash
//! and gets replaced. On quit the socket is deleted only while it is still ours (same inode).

use std::fs::{File, OpenOptions};
use std::io;
use std::net::Shutdown;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

use super::ClaimError;
use crate::Endpoint;

pub(crate) type Stream = UnixStream;

pub(crate) struct Listener {
    inner: UnixListener,
    path: PathBuf,
    /// Device and inode of the socket file this listener bound.
    identity: (u64, u64),
    /// Held (locked) as long as the listener lives.
    _lock: File,
}

/// The lock file of a socket.
fn lock_path(socket: &Path) -> PathBuf {
    let mut name = socket.as_os_str().to_owned();
    name.push(".lock");
    PathBuf::from(name)
}

impl Listener {
    pub(crate) fn claim(endpoint: &Endpoint) -> Result<Self, ClaimError> {
        let path = endpoint.socket_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(ClaimError::Io)?;
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(lock_path(path))
            .map_err(ClaimError::Io)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => return Err(ClaimError::InUse),
            Err(std::fs::TryLockError::Error(err)) => return Err(ClaimError::Io(err)),
        }
        let inner = match UnixListener::bind(path) {
            Ok(listener) => listener,
            Err(err) if err.kind() == io::ErrorKind::AddrInUse => {
                // An app from before the lock file may still answer on it.
                if UnixStream::connect(path).is_ok() {
                    return Err(ClaimError::InUse);
                }
                std::fs::remove_file(path).map_err(ClaimError::Io)?;
                UnixListener::bind(path).map_err(ClaimError::Io)?
            }
            Err(err) => return Err(ClaimError::Io(err)),
        };
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            .map_err(ClaimError::Io)?;
        let meta = std::fs::symlink_metadata(path).map_err(ClaimError::Io)?;
        Ok(Self {
            inner,
            path: path.to_path_buf(),
            identity: (meta.dev(), meta.ino()),
            _lock: lock,
        })
    }

    pub(crate) fn accept(&mut self) -> io::Result<UnixStream> {
        self.inner.accept().map(|(stream, _)| stream)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // Only our own socket: another app may have replaced it meanwhile.
        if let Ok(meta) = std::fs::symlink_metadata(&self.path)
            && (meta.dev(), meta.ino()) == self.identity
        {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Closes a server connection from another thread: a read waiting on it ends at once.
pub(crate) struct Closer(UnixStream);

impl Closer {
    pub(crate) fn new(stream: &UnixStream) -> io::Result<Self> {
        stream.try_clone().map(Self)
    }

    pub(crate) fn close(&self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

pub(crate) fn connect(endpoint: &Endpoint) -> io::Result<UnixStream> {
    UnixStream::connect(endpoint.socket_path()).map_err(|err| {
        // A leftover socket file of a crashed app: nobody is running.
        if err.kind() == io::ErrorKind::ConnectionRefused {
            io::Error::new(io::ErrorKind::NotFound, err)
        } else {
            err
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_lock_is_in_use_and_a_stale_socket_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = Endpoint::for_data_root(dir.path());
        let first = Listener::claim(&endpoint).unwrap();
        // The lock decides, even with the socket file gone.
        std::fs::remove_file(endpoint.socket_path()).unwrap();
        assert!(matches!(Listener::claim(&endpoint), Err(ClaimError::InUse)));
        drop(first);

        // A socket file nobody answers on (a crash) is replaced.
        let stale = UnixListener::bind(endpoint.socket_path()).unwrap();
        drop(stale);
        let second = Listener::claim(&endpoint).unwrap();
        drop(second);
        assert!(!endpoint.socket_path().exists());
    }

    #[test]
    fn quitting_leaves_a_socket_that_is_not_ours() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = Endpoint::for_data_root(dir.path());
        let listener = Listener::claim(&endpoint).unwrap();
        // Another socket took the place of ours (another app, after ours was removed).
        std::fs::remove_file(endpoint.socket_path()).unwrap();
        let other = UnixListener::bind(endpoint.socket_path()).unwrap();
        drop(listener);
        assert!(endpoint.socket_path().exists(), "not ours: kept");
        drop(other);
    }
}
