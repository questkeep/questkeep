//! The command line's side: connect, say hello, call methods, follow events.

use std::io;

use serde_json::Value;

use crate::Endpoint;
use crate::protocol::{
    ErrorCode, HELLO, Hello, HelloReply, Notification, PROTOCOL_VERSION, Request, RpcError,
    ServerMessage,
};
use crate::transport::Connection;

pub struct Client {
    connection: Connection,
    next_id: u64,
    app: HelloReply,
}

#[derive(Debug)]
pub enum ConnectError {
    /// No Questkeep runs for this data folder.
    NotRunning,
    /// The app speaks another protocol version.
    VersionMismatch {
        app_version: String,
    },
    Io(io::Error),
}

impl std::fmt::Display for ConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConnectError::NotRunning => f.write_str("Questkeep is not running"),
            ConnectError::VersionMismatch { app_version } => write!(
                f,
                "This qk can't talk to Questkeep {app_version}: update one of them so their versions match"
            ),
            ConnectError::Io(err) => write!(f, "Could not reach Questkeep: {err}"),
        }
    }
}

impl std::error::Error for ConnectError {}

#[derive(Debug)]
pub enum CallError {
    /// The app answered with an error.
    Rpc(RpcError),
    /// The request could not be sent: Questkeep never saw it (it restarted or quit since the
    /// connection was made), so sending it again on a new connection is safe.
    NotSent(io::Error),
    /// The connection broke or carried garbage after the request went out: it may have run.
    Io(io::Error),
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CallError::Rpc(err) => f.write_str(&err.message),
            CallError::NotSent(err) | CallError::Io(err) => {
                write!(f, "Lost the connection to Questkeep: {err}")
            }
        }
    }
}

impl std::error::Error for CallError {}

impl From<io::Error> for CallError {
    fn from(err: io::Error) -> Self {
        CallError::Io(err)
    }
}

impl Client {
    /// Connects and says hello. `client_version` goes to the app's log.
    pub fn connect(endpoint: &Endpoint, client_version: &str) -> Result<Self, ConnectError> {
        let connection = Connection::connect(endpoint).map_err(|err| {
            if err.kind() == io::ErrorKind::NotFound {
                ConnectError::NotRunning
            } else {
                ConnectError::Io(err)
            }
        })?;
        let mut client = Self {
            connection,
            next_id: 1,
            app: HelloReply {
                protocol: 0,
                version: String::new(),
                executable: None,
                data_dir: String::new(),
                pid: 0,
            },
        };
        let hello = Hello {
            protocol: PROTOCOL_VERSION,
            client: client_version.to_string(),
        };
        let params =
            serde_json::to_value(hello).map_err(|e| ConnectError::Io(io::Error::other(e)))?;
        match client.call(HELLO, params) {
            Ok(reply) => {
                client.app = serde_json::from_value(reply)
                    .map_err(|e| ConnectError::Io(io::Error::new(io::ErrorKind::InvalidData, e)))?;
                Ok(client)
            }
            Err(CallError::Rpc(err)) if err.code == ErrorCode::Protocol => {
                let app_version = err
                    .data
                    .as_ref()
                    .and_then(|d| d.get("version"))
                    .and_then(Value::as_str)
                    .unwrap_or("of another version")
                    .to_string();
                Err(ConnectError::VersionMismatch { app_version })
            }
            Err(CallError::Rpc(err)) => Err(ConnectError::Io(io::Error::other(err.message))),
            Err(CallError::NotSent(err) | CallError::Io(err)) => Err(ConnectError::Io(err)),
        }
    }

    /// The app that answered.
    pub fn app(&self) -> &HelloReply {
        &self.app
    }

    /// Calls `method` and waits for its answer.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, CallError> {
        let id = self.next_id;
        self.next_id += 1;
        self.connection
            .send(&Request {
                id,
                method: method.to_string(),
                params,
            })
            .map_err(CallError::NotSent)?;
        loop {
            match self.connection.receive::<ServerMessage>()? {
                None => {
                    return Err(CallError::Io(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "Questkeep closed the connection",
                    )));
                }
                Some(ServerMessage::Response(response)) if response.id == id => {
                    return match (response.result, response.error) {
                        (_, Some(error)) => Err(CallError::Rpc(error)),
                        (Some(result), None) => Ok(result),
                        (None, None) => Ok(Value::Null),
                    };
                }
                // Stray answers or notifications before ours are skipped.
                Some(_) => {}
            }
        }
    }

    /// After a `WATCH` call: the next notification, `None` when the app closed the connection.
    pub fn next_notification(&mut self) -> Result<Option<Notification>, CallError> {
        loop {
            match self.connection.receive::<ServerMessage>()? {
                None => return Ok(None),
                Some(ServerMessage::Notification(n)) => return Ok(Some(n)),
                Some(ServerMessage::Response(_)) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Response;
    use crate::transport::Listener;
    use serde_json::json;

    fn hello_reply(protocol: u32) -> Value {
        json!({"protocol": protocol, "version": "9.9.9", "executable": null, "dataDir": "x", "pid": 1})
    }

    #[test]
    fn hello_then_call() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = Endpoint::for_data_root(dir.path());
        let mut listener = Listener::claim(&endpoint).unwrap();
        let server = std::thread::spawn(move || {
            let mut conn = listener.accept().unwrap();
            let hello: Request = conn.receive().unwrap().unwrap();
            assert_eq!(hello.method, HELLO);
            conn.send(&Response::ok(hello.id, hello_reply(PROTOCOL_VERSION)))
                .unwrap();
            let call: Request = conn.receive().unwrap().unwrap();
            conn.send(&Response::err(
                call.id,
                RpcError::new(ErrorCode::NotFound, "No game named 'x'"),
            ))
            .unwrap();
        });
        let mut client = Client::connect(&endpoint, "test").unwrap();
        assert_eq!(client.app().version, "9.9.9");
        let err = client.call("games.get", json!({"game": "x"})).unwrap_err();
        assert!(matches!(err, CallError::Rpc(e) if e.code == ErrorCode::NotFound));
        server.join().unwrap();
    }

    #[test]
    fn version_mismatch_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = Endpoint::for_data_root(dir.path());
        let mut listener = Listener::claim(&endpoint).unwrap();
        let server = std::thread::spawn(move || {
            let mut conn = listener.accept().unwrap();
            let hello: Request = conn.receive().unwrap().unwrap();
            conn.send(&Response::err(
                hello.id,
                RpcError::new(ErrorCode::Protocol, "other version")
                    .with_data(json!({"version": "0.9.0"})),
            ))
            .unwrap();
        });
        let err = Client::connect(&endpoint, "test").err().unwrap();
        assert!(
            matches!(err, ConnectError::VersionMismatch { app_version } if app_version == "0.9.0")
        );
        server.join().unwrap();
    }

    /// The app closed the connection (it restarted): the next request is not sent, so the caller
    /// knows it never ran. Unix sockets may accept that first write; there it is an `Io` error.
    #[cfg(windows)]
    #[test]
    fn a_closed_connection_is_reported_as_not_sent() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = Endpoint::for_data_root(dir.path());
        let mut listener = Listener::claim(&endpoint).unwrap();
        let server = std::thread::spawn(move || {
            let mut conn = listener.accept().unwrap();
            let hello: Request = conn.receive().unwrap().unwrap();
            conn.send(&Response::ok(hello.id, hello_reply(PROTOCOL_VERSION)))
                .unwrap();
            // The connection ends here; the listener lives on, like a restarted app.
            listener
        });
        let mut client = Client::connect(&endpoint, "test").unwrap();
        let _listener = server.join().unwrap();
        let err = client.call("games.list", json!({})).unwrap_err();
        assert!(matches!(err, CallError::NotSent(_)), "{err:?}");
    }

    #[test]
    fn not_running() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = Endpoint::for_data_root(dir.path());
        assert!(matches!(
            Client::connect(&endpoint, "test"),
            Err(ConnectError::NotRunning)
        ));
    }
}
