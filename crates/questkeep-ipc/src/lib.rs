//! The local pipe between a running Questkeep and its command line (`qk`).
//!
//! - [`paths`]: which data folder a program works on (the app and `qk` share the rule).
//! - [`Endpoint`]: the pipe of a data folder (one per folder, see `docs/DECISIONS.md`).
//! - [`Listener`]: the app's side. Claiming it is also the lock: one process per data folder.
//! - [`Client`]: the command line's side.
//! - [`protocol`]: the messages, one JSON object per line. Internal: only `qk --json` is stable.

mod client;
mod endpoint;
pub mod paths;
pub mod protocol;
mod transport;

pub use client::{CallError, Client, ConnectError};
pub use endpoint::Endpoint;
pub use transport::{ClaimError, Closer, Connection, Listener, MAX_REQUEST};
