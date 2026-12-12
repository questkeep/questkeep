//! The command line's way in: serves the library's pipe (claimed at start, see `startup`).
//!
//! One thread waits for clients; each client gets a thread that answers its requests in order.
//! Every method is a library call like the matching Tauri command, made as the "Command line"
//! actor. The method names and shapes are internal: only `qk --json` output is a contract.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use questkeep_core::CoreError;
use questkeep_core::activity::{self, Actor};
use questkeep_core::events::CoreEvent;
use questkeep_core::model::{
    Category, Game, GameQuery, GameUpdate, HiddenFilter, KindFilter, LibraryView, MetadataLink,
    NewManualGame,
};
use questkeep_ipc::protocol::{
    EVENT, ErrorCode, HELLO, Hello, HelloReply, Notification, PING, PROTOCOL_VERSION, Request,
    Response, RpcError, WATCH,
};
use questkeep_ipc::{Connection, Listener};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::AppState;

/// While watching, how long the connection may stay silent before a ping checks the client.
const PING_INTERVAL: Duration = Duration::from_secs(15);
/// Clients served at once; more are turned away (review finding L12).
const MAX_CLIENTS: usize = 32;
/// How long a new client has to say hello before it is hung up on.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// Events waiting for one `events.watch` client; a client that falls this far behind is dropped
/// (review finding L11).
const WATCH_QUEUE: usize = 1000;

type Answer = Result<Value, RpcError>;

/// Starts serving `listener`.
pub fn spawn(mut listener: Listener, state: Arc<AppState>, app: tauri::AppHandle) {
    let watchers = Watchers::default();
    {
        let watchers = watchers.clone();
        state.library.events().subscribe(move |event| {
            if let Ok(value) = serde_json::to_value(event) {
                watchers.send(&value);
            }
            // `qk watch --json` printed one `gameRemoved` per game before removals came in one
            // event; scripts reading it keep getting them.
            if let CoreEvent::GamesRemoved { ids } = event {
                for id in ids {
                    watchers.send(&json!({ "type": "gameRemoved", "id": id }));
                }
            }
        });
    }
    let clients = Arc::new(AtomicUsize::new(0));
    let spawned = std::thread::Builder::new()
        .name("cli-pipe".into())
        .spawn(move || {
            loop {
                match listener.accept() {
                    Ok(connection) => {
                        let Some(slot) = ClientSlot::take(&clients) else {
                            tracing::warn!(
                                max = MAX_CLIENTS,
                                "command line pipe: too many clients, one turned away"
                            );
                            continue;
                        };
                        let state = state.clone();
                        let app = app.clone();
                        let watchers = watchers.clone();
                        let client = std::thread::Builder::new().name("cli-client".into()).spawn(
                            move || {
                                let _slot = slot;
                                serve(connection, &state, &app, &watchers);
                            },
                        );
                        if let Err(err) = client {
                            tracing::warn!(%err, "could not start a command line client thread");
                        }
                    }
                    Err(err) => {
                        tracing::warn!(%err, "command line pipe: accept failed");
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
            }
        });
    if let Err(err) = spawned {
        tracing::error!(%err, "could not start the command line pipe");
    }
}

/// One of the [`MAX_CLIENTS`] places; given back when dropped.
struct ClientSlot(Arc<AtomicUsize>);

impl ClientSlot {
    fn take(clients: &Arc<AtomicUsize>) -> Option<Self> {
        clients
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                (n < MAX_CLIENTS).then_some(n + 1)
            })
            .ok()
            .map(|_| Self(clients.clone()))
    }
}

impl Drop for ClientSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Clients following the core events (`events.watch`).
#[derive(Clone)]
struct Watchers {
    clients: Arc<Mutex<Vec<mpsc::SyncSender<Value>>>>,
    queue: usize,
}

impl Default for Watchers {
    fn default() -> Self {
        Self {
            clients: Arc::default(),
            queue: WATCH_QUEUE,
        }
    }
}

impl Watchers {
    fn add(&self) -> mpsc::Receiver<Value> {
        let (tx, rx) = mpsc::sync_channel(self.queue);
        self.clients
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(tx);
        rx
    }

    /// Runs on the publishing thread: only queues, never waits. Gone clients drop out, and so do
    /// clients that stopped reading: their queue is full, they are cut off.
    fn send(&self, event: &Value) {
        self.clients
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|tx| match tx.try_send(event.clone()) {
                Ok(()) => true,
                Err(mpsc::TrySendError::Full(_)) => {
                    tracing::warn!("a command line watch client stopped reading; it is dropped");
                    false
                }
                Err(mpsc::TrySendError::Disconnected(_)) => false,
            });
    }
}

/// Hangs up on a client that has not said hello within [`HELLO_TIMEOUT`]. Dropping the guard
/// (hello said, or the client gone) ends the wait.
struct HelloDeadline(Option<mpsc::SyncSender<()>>);

impl HelloDeadline {
    fn start(connection: &Connection, timeout: Duration) -> Self {
        let closer = match connection.closer() {
            Ok(closer) => closer,
            Err(err) => {
                tracing::debug!(%err, "no hello deadline for a command line client");
                return Self(None);
            }
        };
        let (done, wait) = mpsc::sync_channel::<()>(1);
        let spawned = std::thread::Builder::new()
            .name("cli-hello".into())
            .spawn(move || {
                if wait.recv_timeout(timeout) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
                tracing::info!("a command line client did not say hello in time");
                // Until the serving thread gives up (it drops the guard): a read that started
                // just after a close is ended by the next one.
                loop {
                    closer.close();
                    if wait.recv_timeout(Duration::from_millis(200))
                        != Err(RecvTimeoutError::Timeout)
                    {
                        return;
                    }
                }
            });
        match spawned {
            Ok(_) => Self(Some(done)),
            Err(err) => {
                tracing::debug!(%err, "no hello deadline for a command line client");
                Self(None)
            }
        }
    }

    fn met(&mut self) {
        self.0.take();
    }
}

fn serve(
    mut connection: Connection,
    state: &AppState,
    app: &tauri::AppHandle,
    watchers: &Watchers,
) {
    let mut greeted = false;
    let mut deadline = HelloDeadline::start(&connection, HELLO_TIMEOUT);
    loop {
        let request: Request = match connection.receive() {
            Ok(Some(request)) => request,
            Ok(None) => return,
            Err(err) => {
                tracing::debug!(%err, "command line client sent something unreadable");
                return;
            }
        };
        let id = request.id;
        if request.method == HELLO {
            let answer = hello(state, &request.params);
            greeted = answer.is_ok();
            if greeted {
                deadline.met();
            }
            if connection.send(&respond(id, answer)).is_err() {
                return;
            }
            continue;
        }
        if !greeted {
            let err = RpcError::new(ErrorCode::Protocol, "Say hello first");
            let _ = connection.send(&Response::err(id, err));
            return;
        }
        if request.method == WATCH {
            if connection.send(&Response::ok(id, Value::Null)).is_ok() {
                stream_events(&mut connection, watchers);
            }
            return;
        }
        tracing::info!(method = %request.method, "command line request");
        let answer = {
            let _acting = activity::acting_as(Actor::cli());
            let _requests = questkeep_core::traffic::begin_run();
            call(state, app, &request.method, &request.params)
        };
        if let Err(err) = &answer {
            tracing::info!(method = %request.method, error = %err.message, "command line request failed");
        }
        if connection.send(&respond(id, answer)).is_err() {
            return;
        }
    }
}

fn respond(id: u64, answer: Answer) -> Response {
    match answer {
        Ok(value) => Response::ok(id, value),
        Err(err) => Response::err(id, err),
    }
}

fn hello(state: &AppState, params: &Value) -> Answer {
    let version = questkeep_core::app_version();
    let hello: Hello = serde_json::from_value(params.clone())
        .map_err(|e| RpcError::new(ErrorCode::Protocol, format!("Bad hello: {e}")))?;
    if hello.protocol != PROTOCOL_VERSION {
        return Err(RpcError::new(
            ErrorCode::Protocol,
            format!(
                "qk {} and Questkeep {version} don't speak the same protocol ({} vs {PROTOCOL_VERSION})",
                hello.client, hello.protocol
            ),
        )
        .with_data(json!({ "version": version, "protocol": PROTOCOL_VERSION })));
    }
    tracing::debug!(client = %hello.client, "command line client connected");
    let reply = HelloReply {
        protocol: PROTOCOL_VERSION,
        version,
        executable: std::env::current_exe()
            .ok()
            .map(|p| p.display().to_string()),
        data_dir: state.library.paths().root().display().to_string(),
        pid: std::process::id(),
    };
    to_value(&reply)
}

fn stream_events(connection: &mut Connection, watchers: &Watchers) {
    let events = watchers.add();
    loop {
        let message = match events.recv_timeout(PING_INTERVAL) {
            Ok(event) => Notification {
                method: EVENT.into(),
                params: event,
            },
            Err(RecvTimeoutError::Timeout) => Notification {
                method: PING.into(),
                params: Value::Null,
            },
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if connection.send(&message).is_err() {
            return;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Methods

fn call(state: &AppState, app: &tauri::AppHandle, method: &str, p: &Value) -> Answer {
    let lib = &state.library;
    match method {
        "app.info" => to_value(&lib.app_info()),

        // Games
        "games.list" => {
            let query: GameQuery = opt(p, "query")?.unwrap_or_default();
            to_value(&lib.list_games(&query).map_err(core)?)
        }
        "games.count" => {
            let query: GameQuery = opt(p, "query")?.unwrap_or_default();
            let counts = lib.count_games(&[query]).map_err(core)?;
            Ok(json!(counts.first().copied().unwrap_or(0)))
        }
        "games.get" => to_value(&game(state, p, "game")?),
        "games.add" => {
            let input: NewManualGame = req(p, "game")?;
            let game = lib.add_manual_game(&input).map_err(core)?;
            state.queue_downloads();
            to_value(&game)
        }
        "games.update" => {
            let id = game(state, p, "game")?.id;
            let update: GameUpdate = opt(p, "update")?.unwrap_or_default();
            if let Some(status) = nullable::<String>(p, "completionStatus")? {
                lib.set_completion_status(&[id], status.as_deref())
                    .map_err(core)?;
            }
            let has_update = update != GameUpdate::default();
            let game = if has_update {
                lib.update_game(id, &update).map_err(core)?
            } else {
                lib.get_game(id).map_err(core)?
            };
            to_value(&game)
        }
        "games.remove" => {
            let ids = games(state, p, "games")?;
            let exclude: bool = opt(p, "exclude")?.unwrap_or(false);
            lib.remove_games(&ids, exclude).map_err(core)?;
            Ok(json!(ids.len()))
        }
        "games.categories" => {
            let game = game(state, p, "game")?;
            let mut ids: Vec<String> = match opt::<Vec<String>>(p, "set")? {
                Some(set) => category_ids(lib, &set)?,
                None => game.categories.clone(),
            };
            for id in category_ids(lib, &opt::<Vec<String>>(p, "add")?.unwrap_or_default())? {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            let remove = category_ids(lib, &opt::<Vec<String>>(p, "remove")?.unwrap_or_default())?;
            ids.retain(|id| !remove.contains(id));
            to_value(&lib.set_game_categories(game.id, &ids).map_err(core)?)
        }
        "games.play" => {
            let game = game(state, p, "game")?;
            let target = match copy(&game, p)? {
                Some(copy) => lib.play_target(game.id, Some(copy)).map_err(core)?,
                None => lib.launch_target(game.id, None).map_err(core)?,
            };
            state.launcher.launch(&target).map_err(core)?;
            Ok(Value::Null)
        }
        "games.install" => {
            let game = game(state, p, "game")?;
            lib.install_game(game.id, copy(&game, p)?).map_err(core)?;
            Ok(Value::Null)
        }
        "games.uninstall" => {
            let game = game(state, p, "game")?;
            lib.uninstall_game(game.id, copy(&game, p)?).map_err(core)?;
            Ok(Value::Null)
        }
        "games.running" => {
            let games: Vec<Game> = state
                .launcher
                .running()
                .into_iter()
                .filter_map(|id| lib.get_game(id).ok())
                .collect();
            to_value(&games)
        }
        "games.openFolder" => {
            let folder = lib
                .install_folder(game(state, p, "game")?.id)
                .map_err(core)?;
            crate::open::open_folder(app, &folder)
                .map_err(|e| failed(format!("Could not open the folder: {e}")))?;
            Ok(json!(folder.display().to_string()))
        }
        "games.combine" => {
            let into = game(state, p, "into")?.id;
            let others = games(state, p, "others")?;
            to_value(&lib.combine_games(into, &others).map_err(core)?)
        }
        "games.separate" => {
            let game = game(state, p, "game")?;
            let copy = copy(&game, p)?.ok_or_else(|| invalid("Name the copy to separate"))?;
            to_value(&lib.separate_copy(copy).map_err(core)?)
        }
        "games.preferCopy" => {
            let game = game(state, p, "game")?;
            let copy = copy(&game, p)?.ok_or_else(|| invalid("Name the copy to prefer"))?;
            to_value(&lib.prefer_copy(copy).map_err(core)?)
        }

        // Play sessions
        "sessions.list" => to_value(
            &lib.game_sessions(game(state, p, "game")?.id)
                .map_err(core)?,
        ),
        "sessions.add" => {
            let id = game(state, p, "game")?.id;
            lib.add_game_session(id, req(p, "startedAt")?, req(p, "durationSeconds")?)
                .map_err(core)?;
            Ok(Value::Null)
        }
        "sessions.update" => {
            lib.update_game_session(
                req(p, "session")?,
                req(p, "startedAt")?,
                req(p, "durationSeconds")?,
            )
            .map_err(core)?;
            Ok(Value::Null)
        }
        "sessions.delete" => {
            lib.delete_game_session(req(p, "session")?).map_err(core)?;
            Ok(Value::Null)
        }

        // Duplicates
        "duplicates.list" => to_value(&lib.find_duplicates().map_err(core)?),
        "duplicates.dismiss" => {
            lib.dismiss_duplicates(&games(state, p, "games")?)
                .map_err(core)?;
            Ok(Value::Null)
        }

        // Stores
        "stores.list" => {
            let mut stores = to_value(&lib.provider_infos())?;
            // The logos (SVG markup) are of no use in a terminal or a script.
            if let Value::Array(list) = &mut stores {
                for store in list {
                    if let Some(map) = store.as_object_mut() {
                        map.remove("icon");
                    }
                }
            }
            Ok(json!({"stores": stores, "accounts": to_value(&lib.account_statuses())?}))
        }
        "stores.scan" => {
            let store: Option<String> = opt(p, "store")?;
            let results = match store {
                Some(store) => vec![(store.clone(), lib.scan(&store))],
                None => lib.scan_all(),
            };
            state.queue_downloads();
            let results: Vec<Value> = results
                .into_iter()
                .map(|(store, result)| match result {
                    Ok(summary) => json!({"store": store, "ok": true, "summary": summary}),
                    Err(err) => json!({"store": store, "ok": false, "error": err.to_string()}),
                })
                .collect();
            Ok(Value::Array(results))
        }
        "stores.writeCategories" => {
            let store: String = req(p, "store")?;
            to_value(&lib.write_store_categories(&store).map_err(core)?)
        }
        "stores.restoreCategories" => {
            let store: String = req(p, "store")?;
            to_value(&lib.restore_store_categories(&store).map_err(core)?)
        }
        "exclusions.list" => to_value(&lib.import_exclusions().map_err(core)?),
        "exclusions.remove" => {
            let store: String = req(p, "store")?;
            let id: String = req(p, "storeGameId")?;
            lib.remove_import_exclusion(&store, &id).map_err(core)?;
            Ok(Value::Null)
        }

        // Categories
        "categories.list" => to_value(&lib.list_categories().map_err(core)?),
        "categories.create" => {
            let name: String = req(p, "name")?;
            to_value(&lib.create_category(&name).map_err(core)?)
        }
        "categories.rename" => {
            let id = category(lib, &req::<String>(p, "category")?)?.id;
            let name: String = req(p, "name")?;
            to_value(&lib.rename_category(&id, &name).map_err(core)?)
        }
        "categories.delete" => {
            let id = category(lib, &req::<String>(p, "category")?)?.id;
            lib.delete_category(&id).map_err(core)?;
            Ok(Value::Null)
        }
        "categories.merge" => {
            let from = category(lib, &req::<String>(p, "from")?)?.id;
            let into = category(lib, &req::<String>(p, "into")?)?.id;
            to_value(&lib.merge_categories(&from, &into).map_err(core)?)
        }

        // Completion statuses (for `game edit --status`)
        "completion.list" => to_value(&lib.completion_settings().map_err(core)?),

        // Metadata
        "metadata.refresh" => match opt::<String>(p, "game")? {
            Some(_) => {
                let jobs = lib
                    .metadata_jobs(game(state, p, "game")?.id)
                    .map_err(core)?;
                Ok(json!(state.metadata.enqueue(jobs)))
            }
            None => {
                let jobs = lib.all_metadata_jobs().map_err(core)?;
                Ok(json!(state.metadata.enqueue(jobs)))
            }
        },
        "metadata.sources" => to_value(&lib.metadata_search_sources()),
        "metadata.search" => {
            let source: String = req(p, "source")?;
            let query: String = req(p, "query")?;
            to_value(&lib.search_metadata(&source, &query).map_err(core)?)
        }
        "metadata.link" => {
            let id = game(state, p, "game")?.id;
            // null removes the link.
            let link: Option<MetadataLink> = nullable(p, "link")?
                .ok_or_else(|| invalid("Missing parameter 'link' (null removes the link)"))?;
            let (jobs, cover) = lib.set_metadata_link(id, link).map_err(core)?;
            state.metadata.enqueue(jobs);
            if let Some(cover) = cover {
                state.covers.forget(id);
                state.covers.enqueue([cover]);
            }
            to_value(&lib.get_game(id).map_err(core)?)
        }

        // Views
        "views.list" => to_value(&lib.list_views().map_err(core)?),
        "views.games" => {
            let mut query = view(lib, &req::<String>(p, "view")?)?.query;
            query.search = opt(p, "search")?;
            query.limit = opt(p, "limit")?;
            to_value(&lib.list_games(&query).map_err(core)?)
        }

        "stats" => to_value(&lib.statistics().map_err(core)?),

        _ => Err(RpcError::new(
            ErrorCode::UnknownMethod,
            format!("Questkeep has no method '{method}'"),
        )),
    }
}

// ---------------------------------------------------------------------------------------------
// Finding games, copies, categories and views by id or name

/// A game by id or by exact name (case-insensitive). No match or several fail; the error lists
/// the candidates (`data`: `[{id, name, source}]`).
fn find_game(state: &AppState, reference: &str) -> Result<Game, RpcError> {
    let lib = &state.library;
    let reference = reference.trim();
    if let Ok(id) = Uuid::parse_str(reference) {
        return lib.get_game(id).map_err(core);
    }
    let query = GameQuery {
        search: Some(reference.to_string()),
        hidden: HiddenFilter::All,
        kind: KindFilter::Both,
        ..GameQuery::default()
    };
    let found = lib.list_games(&query).map_err(core)?;
    let (exact, partial): (Vec<Game>, Vec<Game>) = found
        .into_iter()
        .partition(|g| g.name.to_lowercase() == reference.to_lowercase());
    let candidates = |games: &[Game]| -> Value {
        Value::Array(
            games
                .iter()
                .take(20)
                .map(|g| json!({"id": g.id, "name": g.name, "source": g.source}))
                .collect(),
        )
    };
    match exact.len() {
        1 => Ok(exact.into_iter().next().ok_or_else(|| failed("No game"))?),
        0 => Err(
            RpcError::new(ErrorCode::NotFound, format!("No game named '{reference}'"))
                .with_data(candidates(&partial)),
        ),
        n => Err(RpcError::new(
            ErrorCode::Ambiguous,
            format!("{n} games are named '{reference}': use an id"),
        )
        .with_data(candidates(&exact))),
    }
}

fn game(state: &AppState, p: &Value, key: &str) -> Result<Game, RpcError> {
    find_game(state, &req::<String>(p, key)?)
}

fn games(state: &AppState, p: &Value, key: &str) -> Result<Vec<Uuid>, RpcError> {
    let references: Vec<String> = req(p, key)?;
    if references.is_empty() {
        return Err(invalid("Name at least one game"));
    }
    references
        .iter()
        .map(|r| find_game(state, r).map(|g| g.id))
        .collect()
}

/// The `copy` parameter: a copy's id, or its store (`steam`) when the entry has one copy there.
fn copy(game: &Game, p: &Value) -> Result<Option<Uuid>, RpcError> {
    let Some(reference) = opt::<String>(p, "copy")? else {
        return Ok(None);
    };
    if let Ok(id) = Uuid::parse_str(&reference)
        && game.copies.iter().any(|c| c.id == id)
    {
        return Ok(Some(id));
    }
    let matching: Vec<_> = game
        .copies
        .iter()
        .filter(|c| c.source.eq_ignore_ascii_case(&reference))
        .collect();
    match matching.as_slice() {
        [one] => Ok(Some(one.id)),
        [] => Err(RpcError::new(
            ErrorCode::NotFound,
            format!("{} has no copy from '{reference}'", game.name),
        )),
        _ => Err(RpcError::new(
            ErrorCode::Ambiguous,
            format!(
                "{} has several copies from '{reference}': use the copy's id",
                game.name
            ),
        )
        .with_data(to_value(&game.copies)?)),
    }
}

fn category(lib: &questkeep_core::Library, reference: &str) -> Result<Category, RpcError> {
    let all = lib.list_categories().map_err(core)?;
    let matching: Vec<Category> = all
        .into_iter()
        .filter(|c| c.id == reference || c.name.to_lowercase() == reference.to_lowercase())
        .collect();
    match matching.len() {
        1 => matching
            .into_iter()
            .next()
            .ok_or_else(|| failed("No category")),
        0 => Err(RpcError::new(
            ErrorCode::NotFound,
            format!("No category named '{reference}'"),
        )),
        n => Err(RpcError::new(
            ErrorCode::Ambiguous,
            format!("{n} categories are named '{reference}': use an id"),
        )),
    }
}

fn category_ids(
    lib: &questkeep_core::Library,
    references: &[String],
) -> Result<Vec<String>, RpcError> {
    references
        .iter()
        .map(|r| category(lib, r).map(|c| c.id))
        .collect()
}

fn view(lib: &questkeep_core::Library, reference: &str) -> Result<LibraryView, RpcError> {
    let matching: Vec<LibraryView> = lib
        .list_views()
        .map_err(core)?
        .into_iter()
        .flat_map(|section| section.views)
        .filter(|v| v.id == reference || v.name.to_lowercase() == reference.to_lowercase())
        .collect();
    match matching.len() {
        1 => matching.into_iter().next().ok_or_else(|| failed("No view")),
        0 => Err(RpcError::new(
            ErrorCode::NotFound,
            format!("No view named '{reference}'"),
        )),
        n => Err(RpcError::new(
            ErrorCode::Ambiguous,
            format!("{n} views are named '{reference}': use an id"),
        )),
    }
}

// ---------------------------------------------------------------------------------------------
// Parameters and errors

fn req<T: DeserializeOwned>(p: &Value, key: &str) -> Result<T, RpcError> {
    let value = p
        .get(key)
        .filter(|v| !v.is_null())
        .ok_or_else(|| invalid(format!("Missing parameter '{key}'")))?;
    serde_json::from_value(value.clone()).map_err(|e| invalid(format!("Parameter '{key}': {e}")))
}

/// An optional parameter: missing and `null` both mean "not given" (`qk` and the MCP tools send
/// `null` for options left out).
fn opt<T: DeserializeOwned>(p: &Value, key: &str) -> Result<Option<T>, RpcError> {
    Ok(nullable(p, key)?.flatten())
}

/// A parameter where `null` means something (clear a status, remove a link): `None` when
/// missing, `Some(None)` when given as `null`.
fn nullable<T: DeserializeOwned>(p: &Value, key: &str) -> Result<Option<Option<T>>, RpcError> {
    match p.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(value) => serde_json::from_value(value.clone())
            .map(|v| Some(Some(v)))
            .map_err(|e| invalid(format!("Parameter '{key}': {e}"))),
    }
}

fn to_value<T: serde::Serialize>(value: &T) -> Answer {
    serde_json::to_value(value).map_err(|e| failed(e.to_string()))
}

fn core(err: CoreError) -> RpcError {
    let code = match err {
        CoreError::GameNotFound(_) | CoreError::UnknownProvider(_) => ErrorCode::NotFound,
        _ => ErrorCode::Failed,
    };
    RpcError::new(code, err.to_string())
}

fn invalid(message: impl Into<String>) -> RpcError {
    RpcError::new(ErrorCode::Invalid, message)
}

fn failed(message: impl Into<String>) -> RpcError {
    RpcError::new(ErrorCode::Failed, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_means_not_given() {
        let p = json!({ "search": null, "store": "steam" });
        assert_eq!(opt::<String>(&p, "search").unwrap(), None);
        assert_eq!(opt::<String>(&p, "missing").unwrap(), None);
        assert_eq!(opt::<String>(&p, "store").unwrap(), Some("steam".into()));
        assert!(opt::<String>(&json!({ "store": 3 }), "store").is_err());
    }

    #[test]
    fn nullable_tells_null_from_missing() {
        let p = json!({ "completionStatus": null, "link": "x" });
        assert_eq!(
            nullable::<String>(&p, "completionStatus").unwrap(),
            Some(None)
        );
        assert_eq!(nullable::<String>(&p, "missing").unwrap(), None);
        assert_eq!(
            nullable::<String>(&p, "link").unwrap(),
            Some(Some("x".into()))
        );
    }

    #[test]
    fn at_most_32_clients_are_served_at_once() {
        let clients = Arc::new(AtomicUsize::new(0));
        let slots: Vec<ClientSlot> = (0..MAX_CLIENTS)
            .map(|_| ClientSlot::take(&clients).unwrap())
            .collect();
        assert!(ClientSlot::take(&clients).is_none());
        drop(slots.into_iter().next());
        assert!(ClientSlot::take(&clients).is_some(), "a place came free");
    }

    #[test]
    fn a_watch_client_that_stops_reading_is_dropped() {
        let watchers = Watchers {
            clients: Arc::default(),
            queue: 3,
        };
        let reading = watchers.add();
        let stalled = watchers.add();
        for n in 0..3 {
            watchers.send(&json!(n));
            assert_eq!(reading.recv().unwrap(), json!(n));
        }
        // The stalled client's queue is full: the next event cuts it off; the other one goes on.
        watchers.send(&json!(3));
        assert_eq!(reading.recv().unwrap(), json!(3));
        assert_eq!(watchers.clients.lock().unwrap().len(), 1);
        let left: Vec<Value> = stalled.try_iter().collect();
        assert_eq!(left, [json!(0), json!(1), json!(2)]);
        assert!(stalled.recv().is_err(), "disconnected after what it had");
    }
}
