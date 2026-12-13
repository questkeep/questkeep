//! `qk`: Questkeep's command line. A thin client of the running app (see `questkeep-ipc`); it
//! never opens the library itself and never starts Questkeep.

#![allow(clippy::print_stdout, clippy::print_stderr)]

mod cli;
mod commands;
mod mcp;
mod output;

use std::io::IsTerminal;
use std::process::ExitCode;

use clap::Parser;
use questkeep_ipc::protocol::{ErrorCode, RpcError};
use questkeep_ipc::{CallError, Client, ConnectError, Endpoint, paths};
use serde_json::{Value, json};

use crate::cli::Cli;

/// Exit codes (documented in `qk --help` and the manual).
pub mod exit {
    pub const FAILED: u8 = 1;
    pub const USAGE: u8 = 2;
    pub const NOT_RUNNING: u8 = 3;
    pub const VERSION: u8 = 4;
    pub const NOT_FOUND: u8 = 5;
    pub const AMBIGUOUS: u8 = 6;
    pub const CONFIRM: u8 = 7;
}

/// Why a command failed: exit code, message, and details for `--json`.
#[derive(Debug)]
pub struct Fail {
    pub code: u8,
    pub kind: &'static str,
    pub message: String,
    pub data: Option<Value>,
}

impl Fail {
    pub fn new(code: u8, kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            kind,
            message: message.into(),
            data: None,
        }
    }

    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(exit::USAGE, "usage", message)
    }

    fn print(&self, json: bool) {
        if json {
            let mut error =
                json!({"code": self.kind, "message": self.message, "exitCode": self.code});
            if let Some(data) = &self.data {
                error["data"] = data.clone();
            }
            eprintln!("{}", json!({ "error": error }));
            return;
        }
        eprintln!("qk: {}", self.message);
        // Candidates of a name that matched none or several.
        if let Some(Value::Array(items)) = &self.data {
            let named: Vec<&Value> = items.iter().filter(|i| i.get("name").is_some()).collect();
            if !named.is_empty() {
                eprintln!(
                    "{}",
                    if self.code == exit::AMBIGUOUS {
                        "Matches:"
                    } else {
                        "Did you mean:"
                    }
                );
                for item in named {
                    eprintln!(
                        "  {}  {} ({})",
                        output::text(&item["id"]),
                        output::text(&item["name"]),
                        output::text(&item["source"])
                    );
                }
            }
        }
    }
}

impl From<CallError> for Fail {
    fn from(err: CallError) -> Self {
        match err {
            CallError::Rpc(RpcError {
                code,
                message,
                data,
            }) => {
                let (exit_code, kind) = match code {
                    ErrorCode::NotFound => (exit::NOT_FOUND, "notFound"),
                    ErrorCode::Ambiguous => (exit::AMBIGUOUS, "ambiguous"),
                    ErrorCode::Invalid => (exit::USAGE, "invalid"),
                    ErrorCode::UnknownMethod | ErrorCode::Protocol => (exit::VERSION, "version"),
                    ErrorCode::Failed => (exit::FAILED, "failed"),
                };
                Fail {
                    code: exit_code,
                    kind,
                    message,
                    data,
                }
            }
            CallError::NotSent(err) | CallError::Io(err) => Fail::new(
                exit::FAILED,
                "connection",
                format!("Lost the connection to Questkeep: {err}"),
            ),
        }
    }
}

/// What every command gets: the flags, and the connection (made on first use).
pub struct Context {
    pub json: bool,
    pub yes: bool,
    pub endpoint: Endpoint,
    /// How the data folder was found, for `qk where`.
    pub found_by: &'static str,
    client: Option<Client>,
}

impl Context {
    pub fn client(&mut self) -> Result<&mut Client, Fail> {
        if self.client.is_none() {
            self.client = Some(self.connect()?);
        }
        self.client
            .as_mut()
            .ok_or_else(|| Fail::new(exit::FAILED, "connection", "No connection"))
    }

    /// A new connection (`qk watch` needs a second one for names).
    pub fn connect(&self) -> Result<Client, Fail> {
        Client::connect(&self.endpoint, env!("CARGO_PKG_VERSION")).map_err(|err| match err {
            ConnectError::NotRunning => Fail::new(
                exit::NOT_RUNNING,
                "notRunning",
                format!(
                    "Questkeep is not running (data folder: {}). Start it, then try again.",
                    self.endpoint.data_root().display()
                ),
            ),
            ConnectError::VersionMismatch { .. } => {
                Fail::new(exit::VERSION, "version", err.to_string())
            }
            ConnectError::Io(_) => Fail::new(exit::FAILED, "connection", err.to_string()),
        })
    }

    /// Calls Questkeep. A connection that went stale (Questkeep restarted since it was made, which
    /// a long-running `qk mcp` or `qk watch` sees) is replaced: a request that could not be sent
    /// never ran, so it is sent once more on a new connection. A connection that breaks after the
    /// request went out is only dropped (the request may have run; repeating it could, e.g.,
    /// add a game twice), and the next call connects again.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, Fail> {
        let first = self.client()?.call(method, params.clone());
        let outcome = match first {
            Err(CallError::NotSent(_)) => {
                self.client = None;
                self.client()?.call(method, params)
            }
            other => other,
        };
        if matches!(outcome, Err(CallError::NotSent(_) | CallError::Io(_))) {
            self.client = None;
        }
        Ok(outcome?)
    }

    /// Asks before something destructive. Without a terminal it needs `--yes`.
    pub fn confirm(&self, question: &str) -> Result<(), Fail> {
        if self.yes {
            return Ok(());
        }
        if !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
            return Err(Fail::new(
                exit::CONFIRM,
                "confirm",
                format!("{question} Add --yes to confirm."),
            ));
        }
        eprint!("{question} [y/N] ");
        let mut answer = String::new();
        std::io::stdin()
            .read_line(&mut answer)
            .map_err(|e| Fail::new(exit::FAILED, "io", e.to_string()))?;
        if matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
            Ok(())
        } else {
            Err(Fail::new(exit::CONFIRM, "cancelled", "Cancelled."))
        }
    }

    /// Prints `value` as JSON (one document) when `--json` is on; returns whether it did.
    pub fn printed_json(&self, value: &Value) -> bool {
        if self.json {
            println!(
                "{}",
                serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
            );
        }
        self.json
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let (root, found_by) = match &cli.data_dir {
        Some(dir) => (paths::explicit(dir), "--data-dir / QUESTKEEP_DATA_DIR"),
        None => match paths::resolve(paths::current_exe_dir().as_deref()) {
            Ok(root) if root.portable => (root, "portable.txt next to qk"),
            Ok(root) => (root, "the app-data folder"),
            Err(err) => {
                let fail = Fail::new(exit::FAILED, "dataDir", err);
                fail.print(cli.json);
                return ExitCode::from(fail.code);
            }
        },
    };
    let mut context = Context {
        json: cli.json,
        yes: cli.yes,
        endpoint: Endpoint::for_data_root(&root.path),
        found_by,
        client: None,
    };
    let result = match cli.command {
        cli::Command::Mcp { read_only } => mcp::serve(&mut context, read_only),
        command => commands::run(&mut context, command),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(fail) => {
            fail.print(context.json);
            ExitCode::from(fail.code)
        }
    }
}
