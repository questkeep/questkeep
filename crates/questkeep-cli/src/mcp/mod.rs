//! `qk mcp`: the library as an MCP server on stdin/stdout, for AI agents.
//!
//! Hand-written, synchronous, tools only. Speaks MCP 2026-07-28 (stateless: `server/discover`,
//! the protocol version in each request's `_meta`) and the 2025 handshake (`initialize`) older
//! clients use. Every tool is a call to the running Questkeep, like any other `qk` command; when
//! Questkeep isn't running, the tool says so (the server itself keeps running).

mod tools;

use std::io::{self, BufRead, Write};

use serde_json::{Value, json};

use crate::{Context, Fail};

/// The stateless protocol: version and capabilities travel with every request.
const MODERN: &str = "2026-07-28";
/// Versions with the `initialize` handshake, newest first.
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const SERVER_INFO_KEY: &str = "io.modelcontextprotocol/serverInfo";

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const UNSUPPORTED_VERSION: i64 = -32022;

/// How long clients may keep a discover or tools/list answer: the tools never change while the
/// server runs.
const TTL_MS: u64 = 3_600_000;

const INSTRUCTIONS: &str = "Tools for the game library of the running Questkeep app (a game \
launcher for Steam, Epic, GOG and other stores). Name games by the id from list_games (or by \
their exact name). list_games returns compact entries; get_game has all details. Changes show in \
Questkeep's activity log under Command line. play_game, install_game and uninstall_game act on \
the user's PC, not only on the library: they open the game or the store's app in front of the \
user, so call them only when the user asked for that. If a tool says Questkeep is not running, \
ask the user to start it.";

/// Which protocol a request speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Era {
    Modern,
    Legacy,
}

pub fn serve(ctx: &mut Context, read_only: bool) -> Result<(), Fail> {
    eprintln!(
        "qk mcp: Questkeep library of {}{}",
        ctx.endpoint.data_root().display(),
        if read_only { " (read-only tools)" } else { "" }
    );
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| Fail::new(crate::exit::FAILED, "io", e.to_string()))?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(message) => handle(ctx, read_only, &message),
            Err(err) => Some(error(
                &Value::Null,
                PARSE_ERROR,
                &format!("Parse error: {err}"),
                None,
            )),
        };
        if let Some(reply) = reply {
            // One message per line: serde_json's compact form has no newlines.
            let written = writeln!(out, "{reply}").and_then(|()| out.flush());
            if written.is_err() {
                // The client went away.
                return Ok(());
            }
        }
    }
    Ok(())
}

/// The answer to one message; `None` for notifications and stray responses.
fn handle(ctx: &mut Context, read_only: bool, message: &Value) -> Option<Value> {
    let id = message.get("id")?.clone();
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        // A response from the client (we never send requests) or garbage with an id.
        if message.get("result").is_some() || message.get("error").is_some() {
            return None;
        }
        return Some(error(&id, INVALID_REQUEST, "Not a request", None));
    };
    let params = message.get("params").cloned().unwrap_or_else(|| json!({}));
    if method == "initialize" {
        return Some(initialize(&id, &params));
    }
    if method == "ping" {
        return Some(success(&id, json!({})));
    }
    let era = match era(&params) {
        Ok(era) => era,
        Err(requested) => {
            return Some(error(
                &id,
                UNSUPPORTED_VERSION,
                "Unsupported protocol version",
                Some(json!({ "supported": supported(), "requested": requested })),
            ));
        }
    };
    let result = match method {
        "server/discover" => discover(),
        "tools/list" => {
            let tools: Vec<Value> = tools::all()
                .into_iter()
                .filter(|t| !read_only || t.hints.read_only)
                .map(|t| t.describe())
                .collect();
            let mut result = json!({ "tools": tools });
            if era == Era::Modern {
                result["ttlMs"] = json!(TTL_MS);
                result["cacheScope"] = json!("private");
            }
            result
        }
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(error(&id, INVALID_PARAMS, "Missing tool name", None));
            };
            let offered = tools::all()
                .into_iter()
                .any(|t| t.name == name && (!read_only || t.hints.read_only));
            if !offered {
                return Some(error(
                    &id,
                    INVALID_PARAMS,
                    &format!("Unknown tool: {name}"),
                    None,
                ));
            }
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            tool_result(tools::call(ctx, name, &arguments))
        }
        _ => {
            return Some(error(
                &id,
                METHOD_NOT_FOUND,
                &format!("Method not found: {method}"),
                None,
            ));
        }
    };
    Some(success(&id, finish(result, era)))
}

/// The protocol a request speaks: 2026-07-28 when its `_meta` says so; no version means a client
/// of the `initialize` era. `Err` carries an unsupported version.
fn era(params: &Value) -> Result<Era, String> {
    match params
        .get("_meta")
        .and_then(|m| m.get(VERSION_KEY))
        .and_then(Value::as_str)
    {
        None => Ok(Era::Legacy),
        Some(MODERN) => Ok(Era::Modern),
        Some(version) if LEGACY.contains(&version) => Ok(Era::Legacy),
        Some(version) => Err(version.to_string()),
    }
}

fn supported() -> Vec<&'static str> {
    std::iter::once(MODERN).chain(LEGACY).collect()
}

fn server_info() -> Value {
    json!({
        "name": "questkeep",
        "title": "Questkeep",
        "version": env!("CARGO_PKG_VERSION"),
        "description": "The game library of the running Questkeep",
        "websiteUrl": "https://github.com/questkeep/questkeep"
    })
}

fn initialize(id: &Value, params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    // Echo a version we speak, else offer the newest of that era.
    let version = requested
        .filter(|v| LEGACY.contains(v))
        .unwrap_or(LEGACY[0]);
    success(
        id,
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": {} },
            "serverInfo": server_info(),
            "instructions": INSTRUCTIONS,
        }),
    )
}

fn discover() -> Value {
    json!({
        "supportedVersions": supported(),
        "capabilities": { "tools": {} },
        "instructions": INSTRUCTIONS,
        "ttlMs": TTL_MS,
        "cacheScope": "private",
    })
}

/// Adds what 2026-07-28 results carry (`resultType`, the server in `_meta`).
fn finish(mut result: Value, era: Era) -> Value {
    if era == Era::Modern
        && let Some(map) = result.as_object_mut()
    {
        map.insert("resultType".into(), json!("complete"));
        map.insert("_meta".into(), json!({ SERVER_INFO_KEY: server_info() }));
    }
    result
}

/// A tool's answer: the data as `structuredContent` and as text; a failure as a tool error the
/// agent can read (not a protocol error).
fn tool_result(outcome: Result<Value, Fail>) -> Value {
    match outcome {
        Ok(data) => json!({
            "content": [{ "type": "text", "text": data.to_string() }],
            "structuredContent": data,
            "isError": false,
        }),
        Err(fail) => {
            let mut text = fail.message.clone();
            if let Some(data) = &fail.data {
                text.push_str(&format!("\n{data}"));
            }
            json!({
                "content": [{ "type": "text", "text": text }],
                "structuredContent": { "error": { "code": fail.kind, "message": fail.message, "data": fail.data } },
                "isError": true,
            })
        }
    }
}

fn success(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error(id: &Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut error = json!({ "code": code, "message": message });
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": error })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eras_by_meta_version() {
        assert_eq!(era(&json!({})), Ok(Era::Legacy));
        let modern = json!({"_meta": {VERSION_KEY: MODERN}});
        assert_eq!(era(&modern), Ok(Era::Modern));
        let old = json!({"_meta": {VERSION_KEY: "2025-06-18"}});
        assert_eq!(era(&old), Ok(Era::Legacy));
        let unknown = json!({"_meta": {VERSION_KEY: "1900-01-01"}});
        assert_eq!(era(&unknown), Err("1900-01-01".to_string()));
    }

    #[test]
    fn initialize_echoes_a_known_version_else_the_newest() {
        let known = initialize(&json!(1), &json!({"protocolVersion": "2025-06-18"}));
        assert_eq!(known["result"]["protocolVersion"], "2025-06-18");
        let unknown = initialize(&json!(1), &json!({"protocolVersion": "2099-01-01"}));
        assert_eq!(unknown["result"]["protocolVersion"], LEGACY[0]);
        assert!(unknown["result"]["capabilities"]["tools"].is_object());
    }

    #[test]
    fn modern_results_say_they_are_complete() {
        let result = finish(json!({"tools": []}), Era::Modern);
        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["_meta"][SERVER_INFO_KEY]["name"], "questkeep");
        let legacy = finish(json!({"tools": []}), Era::Legacy);
        assert!(legacy.get("resultType").is_none());
    }

    #[test]
    fn failures_are_tool_errors() {
        let result = tool_result(Err(Fail::new(3, "notRunning", "Questkeep is not running")));
        assert_eq!(result["isError"], true);
        assert_eq!(result["content"][0]["text"], "Questkeep is not running");
    }
}
