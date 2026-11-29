//! Pipes (Windows) and Unix domain sockets behind one API.

use std::io::{self, BufRead, BufReader, Read, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;

#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
use unix as platform;
#[cfg(windows)]
use windows as platform;

pub(crate) use platform::Stream;

use crate::Endpoint;

/// Longest line read from the other side (a whole library as JSON stays far below it).
const MAX_LINE: u64 = 256 * 1024 * 1024;

/// The app's end of an endpoint. While it lives, no other process can claim the endpoint: it is
/// the lock that keeps two programs off one library.
pub struct Listener {
    inner: platform::Listener,
}

#[derive(Debug)]
pub enum ClaimError {
    /// Another process holds the endpoint.
    InUse,
    Io(io::Error),
}

impl std::fmt::Display for ClaimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClaimError::InUse => f.write_str("another program is using this library"),
            ClaimError::Io(err) => write!(f, "could not open the command line pipe: {err}"),
        }
    }
}

impl std::error::Error for ClaimError {}

impl Listener {
    /// Claims `endpoint` for this process.
    pub fn claim(endpoint: &Endpoint) -> Result<Self, ClaimError> {
        platform::Listener::claim(endpoint).map(|inner| Self { inner })
    }

    /// Waits for the next client. The endpoint stays claimed meanwhile.
    pub fn accept(&mut self) -> io::Result<Connection> {
        Connection::new(self.inner.accept()?)
    }
}

/// One client connection: lines of JSON both ways. Reading and writing happen in turn, never at
/// the same time from two threads (synchronous pipes would block each other).
pub struct Connection {
    reader: BufReader<Stream>,
    writer: Stream,
}

impl Connection {
    pub(crate) fn new(stream: Stream) -> io::Result<Self> {
        let writer = stream.try_clone()?;
        Ok(Self {
            reader: BufReader::new(stream),
            writer,
        })
    }

    pub(crate) fn connect(endpoint: &Endpoint) -> io::Result<Self> {
        Self::new(platform::connect(endpoint)?)
    }

    /// Writes one message as a line.
    pub fn send<T: Serialize>(&mut self, message: &T) -> io::Result<()> {
        let mut line = serde_json::to_vec(message).map_err(io::Error::other)?;
        line.push(b'\n');
        self.writer.write_all(&line)?;
        self.writer.flush()
    }

    /// Reads the next message; `None` when the other side hung up.
    pub fn receive<T: DeserializeOwned>(&mut self) -> io::Result<Option<T>> {
        let mut line = String::new();
        let read = (&mut self.reader).take(MAX_LINE).read_line(&mut line)?;
        if read == 0 {
            return Ok(None);
        }
        serde_json::from_str(&line)
            .map(Some)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn claim_is_exclusive_and_messages_flow() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = Endpoint::for_data_root(dir.path());
        let mut listener = Listener::claim(&endpoint).unwrap();
        assert!(matches!(Listener::claim(&endpoint), Err(ClaimError::InUse)));

        let server = std::thread::spawn(move || {
            // On Unix the failed claim above probes the socket: that connection is accepted
            // first and hangs up without a message. Skip such connections.
            let (mut conn, got) = loop {
                let mut conn = listener.accept().unwrap();
                if let Some(got) = conn.receive::<Value>().unwrap() {
                    break (conn, got);
                }
            };
            conn.send(&json!({"echo": got})).unwrap();
            // The endpoint stays claimed while the listener lives.
            listener
        });
        let mut client = Connection::connect(&endpoint).unwrap();
        client.send(&json!({"hi": 1})).unwrap();
        let answer: Value = client.receive().unwrap().unwrap();
        assert_eq!(answer, json!({"echo": {"hi": 1}}));
        let listener = server.join().unwrap();
        assert!(matches!(Listener::claim(&endpoint), Err(ClaimError::InUse)));
        drop(listener);
        // Released with the listener (a crash releases it too: the OS closes the handles).
        let _again = Listener::claim(&endpoint).unwrap();
    }

    #[test]
    fn nobody_listening_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = Endpoint::for_data_root(dir.path());
        let err = Connection::connect(&endpoint).err().unwrap();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }
}
