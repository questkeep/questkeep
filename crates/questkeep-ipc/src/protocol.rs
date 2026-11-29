//! The messages on the pipe: one JSON object per line.
//!
//! The client sends [`Request`]s and gets one [`Response`] per request, in order. The first
//! request of a connection is [`HELLO`]. After [`WATCH`] the connection only carries
//! [`Notification`]s from the app until the client hangs up.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Changes whenever a request or answer changes shape. `qk` and the app must agree exactly: the
/// protocol is internal, so neither side keeps old versions working.
pub const PROTOCOL_VERSION: u32 = 1;

/// The first request: [`Hello`] in, [`HelloReply`] out.
pub const HELLO: &str = "hello";
/// Turns the connection into a stream of `event` notifications (one per core event).
pub const WATCH: &str = "events.watch";
/// Name of the notifications [`WATCH`] sends.
pub const EVENT: &str = "event";
/// Sent while watching when nothing happened for a while, so a closed client is noticed.
pub const PING: &str = "ping";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl Response {
    pub fn ok(id: u64, result: Value) -> Self {
        Self {
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: u64, error: RpcError) -> Self {
        Self {
            id,
            result: None,
            error: Some(error),
        }
    }
}

/// A message from the app without a request: see [`WATCH`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notification {
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

/// What the app sends: an answer, or a notification while watching.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ServerMessage {
    Response(Response),
    Notification(Notification),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcError {
    pub code: ErrorCode,
    /// Readable by users as it is.
    pub message: String,
    /// Details for the caller, e.g. the matching games of an ambiguous name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    /// The library refused or could not do it.
    Failed,
    /// The request's parameters were wrong.
    Invalid,
    /// No game, category, session, ... with that id or name.
    NotFound,
    /// A name matched several entries (`data` lists them).
    Ambiguous,
    /// The app has no such method.
    UnknownMethod,
    /// No `hello` first, or a different protocol version.
    Protocol,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    /// The client's version, for the app's log.
    pub client: String,
}

/// Who answers: also what the app shows when a second copy finds the library taken.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelloReply {
    pub protocol: u32,
    /// The app's version.
    pub version: String,
    /// The app's executable, when known.
    #[serde(default)]
    pub executable: Option<String>,
    pub data_dir: String,
    pub pid: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn server_messages_tell_answers_from_notifications() {
        let answer: ServerMessage =
            serde_json::from_value(json!({"id": 3, "result": [1]})).unwrap();
        assert_eq!(answer, ServerMessage::Response(Response::ok(3, json!([1]))));
        let event: ServerMessage =
            serde_json::from_value(json!({"method": "event", "params": {"type": "x"}})).unwrap();
        assert!(matches!(event, ServerMessage::Notification(n) if n.method == EVENT));
    }

    #[test]
    fn errors_round_trip() {
        let error = RpcError::new(ErrorCode::NotFound, "No game").with_data(json!(["a"]));
        let text = serde_json::to_string(&Response::err(1, error.clone())).unwrap();
        assert!(text.contains("\"notFound\""));
        let back: Response = serde_json::from_str(&text).unwrap();
        assert_eq!(back.error, Some(error));
    }
}
