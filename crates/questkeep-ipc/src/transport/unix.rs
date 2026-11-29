//! Unix domain sockets in the data folder. A socket file nobody answers on is left from a crash
//! and gets replaced.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};

use super::ClaimError;
use crate::Endpoint;

pub(crate) type Stream = UnixStream;

pub(crate) struct Listener {
    inner: UnixListener,
}

impl Listener {
    pub(crate) fn claim(endpoint: &Endpoint) -> Result<Self, ClaimError> {
        let path = endpoint.socket_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(ClaimError::Io)?;
        }
        let inner = match UnixListener::bind(path) {
            Ok(listener) => listener,
            Err(err) if err.kind() == io::ErrorKind::AddrInUse => {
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
        Ok(Self { inner })
    }

    pub(crate) fn accept(&mut self) -> io::Result<UnixStream> {
        self.inner.accept().map(|(stream, _)| stream)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        if let Ok(address) = self.inner.local_addr()
            && let Some(path) = address.as_pathname()
        {
            let _ = std::fs::remove_file(path);
        }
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
