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

/// Longest answer the command line reads (a whole library as JSON stays far below it).
const MAX_RESPONSE: u64 = 256 * 1024 * 1024;
/// Longest request the app reads (review finding L12): requests are small, a game list at most.
pub const MAX_REQUEST: u64 = 4 * 1024 * 1024;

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
        Connection::new(self.inner.accept()?, MAX_REQUEST)
    }
}

/// Ends a connection's waiting read from another thread, e.g. for a client that did not say
/// hello in time: the read ends at once (with an error or as a hang-up). On Windows only a read
/// already waiting is ended, so call [`Closer::close`] again until the reading side has stopped.
pub struct Closer(platform::Closer);

impl Closer {
    pub fn close(&self) {
        self.0.close();
    }
}

/// One client connection: lines of JSON both ways. Reading and writing happen in turn, never at
/// the same time from two threads (synchronous pipes would block each other).
pub struct Connection {
    reader: BufReader<Stream>,
    writer: Stream,
    /// Longest message read from the other side.
    max_line: u64,
}

impl Connection {
    pub(crate) fn new(stream: Stream, max_line: u64) -> io::Result<Self> {
        let writer = stream.try_clone()?;
        Ok(Self {
            reader: BufReader::new(stream),
            writer,
            max_line,
        })
    }

    pub(crate) fn connect(endpoint: &Endpoint) -> io::Result<Self> {
        Self::new(platform::connect(endpoint)?, MAX_RESPONSE)
    }

    /// A handle that closes this connection from another thread.
    pub fn closer(&self) -> io::Result<Closer> {
        platform::Closer::new(&self.writer).map(Closer)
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
        let read = (&mut self.reader)
            .take(self.max_line)
            .read_line(&mut line)?;
        if read == 0 {
            return Ok(None);
        }
        if !line.ends_with('\n') && read as u64 >= self.max_line {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("the message is larger than {} bytes", self.max_line),
            ));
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
    fn requests_are_capped_and_a_closer_ends_a_waiting_read() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = Endpoint::for_data_root(dir.path());
        let mut listener = Listener::claim(&endpoint).unwrap();
        let server = std::thread::spawn(move || {
            let mut conn = listener.accept().unwrap();
            let too_big = conn.receive::<Value>().unwrap_err();
            // Like the server after an error: the connection ends, the writer stops waiting.
            drop(conn);
            // The second client says nothing: closing it from another thread ends the read.
            let mut silent = listener.accept().unwrap();
            let closer = silent.closer().unwrap();
            let (done, wait) = std::sync::mpsc::sync_channel::<()>(1);
            let closing = std::thread::spawn(move || {
                while wait.recv_timeout(std::time::Duration::from_millis(50))
                    == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                {
                    closer.close();
                }
            });
            let ended = silent.receive::<Value>();
            drop(done);
            closing.join().unwrap();
            (too_big, ended.map(|v| v.is_none()))
        });
        let mut client = Connection::connect(&endpoint).unwrap();
        let big = "x".repeat(MAX_REQUEST as usize + 10);
        // The server may hang up before everything is written.
        let _ = client.send(&json!({ "big": big }));
        let _silent = Connection::connect(&endpoint).unwrap();
        let (too_big, ended) = server.join().unwrap();
        assert_eq!(too_big.kind(), io::ErrorKind::InvalidData);
        assert!(too_big.to_string().contains("larger than"), "{too_big}");
        // An error (Windows) or a hang-up (Unix), but never a wait.
        assert!(ended.is_err() || ended.is_ok_and(|none| none));
    }

    #[test]
    fn nobody_listening_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = Endpoint::for_data_root(dir.path());
        let err = Connection::connect(&endpoint).err().unwrap();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }
}
