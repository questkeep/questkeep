//! The MCP tools: one per library action of `qk`, answering with JSON objects.

use std::collections::HashMap;

use clap::ValueEnum;
use serde_json::{Map, Value, json};

use crate::cli::{Filters, KindFilter, SortField};
use crate::commands;
use crate::output;
use crate::{Context, Fail};

/// `list_games` and `view_games` return at most this many games unless asked for more.
const DEFAULT_LIMIT: usize = 50;

pub struct Tool {
    pub name: &'static str,
    title: &'static str,
    description: &'static str,
    input: Value,
    pub hints: Hints,
}

/// What a tool does, for the client's annotations (MCP tool hints). Named fields, so no tool
/// gets a wrong hint from a swapped argument (review finding M2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hints {
    pub read_only: bool,
    pub destructive: bool,
    /// Calling it again with the same arguments changes nothing more.
    pub idempotent: bool,
    /// Reaches beyond the library: stores, the web, or programs started on the user's PC.
    pub open_world: bool,
    /// Starts a program on the user's PC, now or later (a game added here is started by
    /// play_game). Always open world.
    pub starts_programs: bool,
}

impl Hints {
    /// Reads the library only.
    const READ: Self = Self {
        read_only: true,
        destructive: false,
        idempotent: true,
        open_world: false,
        starts_programs: false,
    };
    /// Changes the library; doing it twice is the same as once.
    const CHANGE: Self = Self {
        read_only: false,
        ..Self::READ
    };
}

impl Tool {
    pub fn describe(&self) -> Value {
        json!({
            "name": self.name,
            "title": self.title,
            "description": self.description,
            "inputSchema": self.input,
            "annotations": {
                "title": self.title,
                "readOnlyHint": self.hints.read_only,
                "destructiveHint": self.hints.destructive,
                "idempotentHint": self.hints.idempotent,
                "openWorldHint": self.hints.open_world,
            },
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Schemas

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn string(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

fn strings(description: &str) -> Value {
    json!({ "type": "array", "items": { "type": "string" }, "description": description })
}

fn boolean(description: &str) -> Value {
    json!({ "type": "boolean", "description": description })
}

const GAME: &str = "The game's id (from list_games) or its exact name";
const COPY: &str =
    "Which copy of a game in several stores: the store id (e.g. steam) or the copy's id";

fn game_only() -> Value {
    object(json!({ "game": string(GAME) }), &["game"])
}

fn filter_properties() -> Map<String, Value> {
    let sorts: Vec<&str> = SortField::value_variants()
        .iter()
        .map(|s| s.wire())
        .collect();
    let props = json!({
        "search": string("Part of the name"),
        "stores": strings("Only games of these stores (ids from list_stores)"),
        "categories": strings("Only games in any of these categories (names or ids; \"none\" for games without one)"),
        "installed": boolean("true: only installed games, false: only not installed"),
        "favorite": boolean("true: only favorites, false: no favorites"),
        "played": boolean("true: started at least once, false: never started"),
        "hidden": { "type": "string", "enum": ["visible", "hidden", "all"], "description": "Hidden games: left out (visible, default), only them, or all" },
        "kind": { "type": "string", "enum": ["games", "apps", "both"], "description": "Games (default), apps or both" },
        "view": string("Start from a saved view's filters and sort (name or id, see list_views)"),
        "filter": { "type": "object", "description": "Further filters as the library's filter group (the filter of a view's query in list_views)" },
    });
    let mut map = props.as_object().cloned().unwrap_or_default();
    map.insert(
        "sort".into(),
        json!({ "type": "string", "enum": sorts, "description": "Sort field (default name)" }),
    );
    map.insert(
        "descending".into(),
        boolean("Biggest or latest first (default for every sort but name)"),
    );
    map
}

fn list_schema() -> Value {
    let mut props = filter_properties();
    props.insert(
        "limit".into(),
        json!({ "type": "integer", "minimum": 1, "maximum": 5000, "description": "At most this many games (default 50)" }),
    );
    object(Value::Object(props), &[])
}

fn count_schema() -> Value {
    let mut props = filter_properties();
    props.remove("sort");
    props.remove("descending");
    object(Value::Object(props), &[])
}

fn tool(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    input: Value,
    hints: Hints,
) -> Tool {
    Tool {
        name,
        title,
        description,
        input,
        hints,
    }
}

fn read(name: &'static str, title: &'static str, description: &'static str, input: Value) -> Tool {
    tool(name, title, description, input, Hints::READ)
}

fn change(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    input: Value,
) -> Tool {
    tool(name, title, description, input, Hints::CHANGE)
}

fn destroy(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    input: Value,
) -> Tool {
    let hints = Hints {
        destructive: true,
        idempotent: false,
        ..Hints::CHANGE
    };
    tool(name, title, description, input, hints)
}

/// Every tool, in a fixed order.
pub fn all() -> Vec<Tool> {
    let session_times = json!({
        "startedAt": string("When it started: RFC 3339, or 'YYYY-MM-DD HH:MM' in the user's local time"),
        "duration": string("How long: e.g. 1h30m, 90m, 45s, or seconds"),
    });
    let mut add_session = session_times.clone();
    add_session["game"] = string(GAME);
    let mut edit_session = session_times;
    edit_session["session"] =
        json!({ "type": "integer", "description": "The session's id (from list_sessions)" });
    vec![
        // Reading
        read(
            "list_games",
            "List games",
            "Games of the library with the library's filters and sort. Compact entries (id, name, stores, installed, running time, last played, favorite, hidden, categories, completion status); total is the number of matches before the limit.",
            list_schema(),
        ),
        read(
            "count_games",
            "Count games",
            "How many games match the filters. Like the library, it leaves out hidden entries and apps unless hidden or kind say otherwise.",
            count_schema(),
        ),
        read(
            "get_game",
            "Show a game",
            "Everything about one game: copies per store, install folder, running time, metadata, categories (ids), completion status (id).",
            game_only(),
        ),
        read(
            "running_games",
            "Running games",
            "The games running now.",
            object(json!({}), &[]),
        ),
        read(
            "list_stores",
            "List stores",
            "The stores (ids for filters and scans), whether their app is installed, and their accounts.",
            object(json!({}), &[]),
        ),
        read(
            "list_categories",
            "List categories",
            "Categories with their ids and number of games.",
            object(json!({}), &[]),
        ),
        read(
            "list_completion_statuses",
            "List completion statuses",
            "The completion statuses (Playing, Beaten, ...) with ids, for edit_game. gameCount counts every library entry with the status, hidden ones and apps included (count_games and list_games leave those out unless asked).",
            object(json!({}), &[]),
        ),
        read(
            "list_duplicates",
            "List possible duplicates",
            "Groups of games that look like the same game in several stores (see combine_games and dismiss_duplicates).",
            object(json!({}), &[]),
        ),
        read(
            "list_sessions",
            "List play sessions",
            "A game's play sessions (start, duration in seconds, id).",
            game_only(),
        ),
        read(
            "list_exclusions",
            "List excluded games",
            "Store games removed with exclude: their stores don't add them again.",
            object(json!({}), &[]),
        ),
        read(
            "list_views",
            "List views",
            "The user's saved views (sections with views, each with its filter query).",
            object(json!({}), &[]),
        ),
        read(
            "view_games",
            "Games of a view",
            "The games a saved view shows, compact like list_games.",
            object(
                json!({
                    "view": string("The view's name or id"),
                    "search": string("Part of the name"),
                    "limit": { "type": "integer", "minimum": 1, "maximum": 5000, "description": "At most this many games (default 50)" },
                }),
                &["view"],
            ),
        ),
        read(
            "library_stats",
            "Library statistics",
            "Totals (games, installed, never played, running time this and last week, streaks) and the most played games, stores, genres.",
            object(json!({}), &[]),
        ),
        read(
            "metadata_sources",
            "Metadata sources",
            "Where game details can be searched (ids for search_metadata and link_metadata).",
            object(json!({}), &[]),
        ),
        tool(
            "search_metadata",
            "Search metadata",
            "Searches a metadata source (IGDB or a store) for a game, to link it with link_metadata.",
            object(
                json!({
                    "source": string("A source id from metadata_sources"),
                    "query": string("The game's name"),
                }),
                &["source", "query"],
            ),
            Hints {
                read_only: true,
                destructive: false,
                idempotent: true,
                open_world: true,
                starts_programs: false,
            },
        ),
        read(
            "app_info",
            "Questkeep info",
            "The running Questkeep's version and folders.",
            object(json!({}), &[]),
        ),
        // Changing
        tool(
            "add_game",
            "Add a game",
            "Adds a program as a game (Questkeep fetches cover and details in the background). This registers a program that play_game will start on the user's PC with the given arguments; only add programs the user asked for.",
            object(
                json!({
                    "executable": string("Full path of the program to start"),
                    "name": string("Name (default: from the file name)"),
                    "args": string("Arguments for the program"),
                    "workingDir": string("Folder to start it in"),
                    "coverImage": string("Image file to use as cover"),
                }),
                &["executable"],
            ),
            Hints {
                idempotent: false,
                open_world: true,
                starts_programs: true,
                ..Hints::CHANGE
            },
        ),
        change(
            "edit_game",
            "Edit a game",
            "Changes a game's name, favorite, hidden, kind, completion status or launch detection. Only the given fields change.",
            object(
                json!({
                    "game": string(GAME),
                    "name": string("New name"),
                    "favorite": boolean("Favorite or not"),
                    "hidden": boolean("Hidden from the library or not"),
                    "kind": { "type": "string", "enum": ["game", "app"], "description": "Game or app" },
                    "completionStatus": string("Status name or id (see list_completion_statuses), or \"none\""),
                    "detectLaunches": boolean("Record play sessions when the game is started outside Questkeep"),
                }),
                &["game"],
            ),
        ),
        change(
            "set_game_categories",
            "Set a game's categories",
            "Replaces (set), adds or removes a game's categories, by name or id.",
            object(
                json!({
                    "game": string(GAME),
                    "set": strings("All categories the game should have (replaces the current ones)"),
                    "add": strings("Categories to add"),
                    "remove": strings("Categories to remove"),
                }),
                &["game"],
            ),
        ),
        tool(
            "play_game",
            "Play a game",
            "Starts a game on the user's PC as if they clicked Play (launch profile, scripts, running time): the game's window opens, often fullscreen, and its store's app may open first. Only when the user asked to play.",
            object(
                json!({
                    "game": string(GAME),
                    "copy": string(COPY),
                }),
                &["game"],
            ),
            Hints {
                idempotent: false,
                open_world: true,
                starts_programs: true,
                ..Hints::CHANGE
            },
        ),
        tool(
            "install_game",
            "Install a game",
            "Opens the game's store app on the user's PC to install it (for example Steam's install dialog, the Microsoft Store page, the Epic launcher); the user finishes the install there, nothing installs in the background. Success means the store app was asked, not that the game is installed: installed changes once the store has installed it. Only when the user asked to install.",
            object(
                json!({
                    "game": string(GAME),
                    "copy": string(COPY),
                }),
                &["game"],
            ),
            Hints {
                read_only: false,
                destructive: false,
                idempotent: true,
                open_world: true,
                starts_programs: true,
            },
        ),
        tool(
            "uninstall_game",
            "Uninstall a game",
            "Opens the store app's uninstall dialog or the game's own uninstaller on the user's PC; the user usually confirms there, and then the game's files go away. Success means the uninstall was asked for, not that it is done. Only when the user asked to uninstall.",
            object(
                json!({
                    "game": string(GAME),
                    "copy": string(COPY),
                }),
                &["game"],
            ),
            Hints {
                read_only: false,
                destructive: true,
                idempotent: true,
                open_world: true,
                starts_programs: true,
            },
        ),
        tool(
            "write_store_categories",
            "Write categories to a store",
            "Gives a store the user's categories of its games (Steam collections, GOG Galaxy tags) and backs up the store's file first. Does nothing and answers status clientRunning while the store's client is running: ask the user to close it, then call again.",
            object(
                json!({
                    "store": string("A store id from list_stores whose canWriteCategories is true"),
                }),
                &["store"],
            ),
            // Changes the store's own files, outside the library.
            Hints {
                open_world: true,
                ..Hints::CHANGE
            },
        ),
        tool(
            "restore_store_categories",
            "Restore a store's categories",
            "Puts a store's collections or tags (Steam collections, GOG Galaxy tags) back as they were before write_store_categories last changed them, from the backup that call made; changes made in the store since then are lost. The library's own categories stay as they are. Does nothing and answers status clientRunning while the store's client is running: ask the user to close it, then call again. Only when the user asked to restore.",
            object(
                json!({
                    "store": string("A store id from list_stores whose hasCategoriesBackup is true"),
                }),
                &["store"],
            ),
            // Overwrites the store's own files (changes made there since are lost).
            Hints {
                destructive: true,
                open_world: true,
                ..Hints::CHANGE
            },
        ),
        tool(
            "scan_stores",
            "Sync stores",
            "Syncs the library with all stores, or one: new games, install state, playtime. Can take a while.",
            object(
                json!({
                    "store": string("A store id from list_stores (default: all)"),
                }),
                &[],
            ),
            Hints {
                read_only: false,
                destructive: false,
                idempotent: true,
                open_world: true,
                starts_programs: false,
            },
        ),
        tool(
            "combine_games",
            "Combine games",
            "Makes one entry of the same game in several stores.",
            object(
                json!({
                    "into": string("The entry the others join (id or exact name)"),
                    "others": strings("The games joining it"),
                }),
                &["into", "others"],
            ),
            Hints {
                idempotent: false,
                ..Hints::CHANGE
            },
        ),
        change(
            "separate_copy",
            "Separate a copy",
            "Makes a copy of a combined entry its own entry again.",
            object(
                json!({
                    "game": string(GAME),
                    "copy": string(COPY),
                }),
                &["game", "copy"],
            ),
        ),
        change(
            "prefer_copy",
            "Prefer a copy",
            "Plays this copy of a combined entry by default.",
            object(
                json!({
                    "game": string(GAME),
                    "copy": string(COPY),
                }),
                &["game", "copy"],
            ),
        ),
        change(
            "dismiss_duplicates",
            "Dismiss duplicates",
            "These games are not the same game: stop suggesting them as duplicates.",
            object(
                json!({
                    "games": strings("Two or more games (ids or exact names)"),
                }),
                &["games"],
            ),
        ),
        tool(
            "create_category",
            "Create a category",
            "Creates a category.",
            object(json!({ "name": string("Its name") }), &["name"]),
            Hints {
                idempotent: false,
                ..Hints::CHANGE
            },
        ),
        change(
            "rename_category",
            "Rename a category",
            "Renames a category.",
            object(
                json!({
                    "category": string("Name or id"),
                    "name": string("New name"),
                }),
                &["category", "name"],
            ),
        ),
        tool(
            "add_session",
            "Add playtime",
            "Adds a play session by hand.",
            object(add_session, &["game", "startedAt", "duration"]),
            Hints {
                idempotent: false,
                ..Hints::CHANGE
            },
        ),
        change(
            "edit_session",
            "Edit a play session",
            "Changes a play session's start and duration.",
            object(edit_session, &["session", "startedAt", "duration"]),
        ),
        change(
            "remove_exclusion",
            "Let a store add a game again",
            "Removes an exclusion: the store adds the game again on its next sync.",
            object(
                json!({
                    "store": string("The store id"),
                    "storeGameId": string("The game's id in that store (from list_exclusions)"),
                }),
                &["store", "storeGameId"],
            ),
        ),
        tool(
            "refresh_metadata",
            "Refresh metadata",
            "Fetches a game's details again, or every game's (all). Runs in the background.",
            object(
                json!({
                    "game": string(GAME),
                    "all": boolean("Every game"),
                }),
                &[],
            ),
            Hints {
                read_only: false,
                destructive: false,
                idempotent: true,
                open_world: true,
                starts_programs: false,
            },
        ),
        tool(
            "link_metadata",
            "Link metadata",
            "Links a game to an entry of a metadata source (from search_metadata); its details then come from there.",
            object(
                json!({
                    "game": string(GAME),
                    "source": string("Source id"),
                    "id": string("The game's id at the source"),
                    "name": string("Its name there (default: the game's name)"),
                }),
                &["game", "source", "id"],
            ),
            Hints {
                read_only: false,
                destructive: false,
                idempotent: true,
                open_world: true,
                starts_programs: false,
            },
        ),
        change(
            "unlink_metadata",
            "Unlink metadata",
            "Removes a game's metadata link.",
            game_only(),
        ),
        // Removing
        destroy(
            "remove_games",
            "Remove games",
            "Removes games from the library (not from the disk). exclude keeps their stores from adding them again.",
            object(
                json!({
                    "games": strings("Games (ids or exact names)"),
                    "exclude": boolean("Keep their stores from adding them again on the next sync"),
                }),
                &["games"],
            ),
        ),
        destroy(
            "delete_category",
            "Delete a category",
            "Deletes a category; its games stay.",
            object(json!({ "category": string("Name or id") }), &["category"]),
        ),
        destroy(
            "merge_categories",
            "Merge categories",
            "Moves every game of one category into another and deletes the first.",
            object(
                json!({
                    "from": string("The category that goes away (name or id)"),
                    "into": string("The category that stays"),
                }),
                &["from", "into"],
            ),
        ),
        destroy(
            "delete_session",
            "Delete a play session",
            "Deletes a play session (its running time goes away).",
            object(
                json!({
                    "session": { "type": "integer", "description": "The session's id (from list_sessions)" },
                }),
                &["session"],
            ),
        ),
    ]
}

// ---------------------------------------------------------------------------------------------
// Calls

pub fn call(ctx: &mut Context, name: &str, args: &Value) -> Result<Value, Fail> {
    match name {
        "list_games" => {
            let query = commands::query(ctx, &filters(args)?)?;
            first_games(ctx, query, limit(args)?)
        }
        "count_games" => {
            let query = commands::query(ctx, &filters(args)?)?;
            Ok(json!({ "count": ctx.call("games.count", json!({ "query": query }))? }))
        }
        "get_game" => {
            Ok(json!({ "game": ctx.call("games.get", json!({ "game": text(args, "game")? }))? }))
        }
        "running_games" => {
            let games = ctx.call("games.running", json!({}))?;
            summaries(ctx, &games, usize::MAX)
        }
        "list_stores" => ctx.call("stores.list", json!({})),
        "list_categories" => Ok(json!({ "categories": ctx.call("categories.list", json!({}))? })),
        "list_completion_statuses" => ctx.call("completion.list", json!({})),
        "list_duplicates" => {
            let groups = ctx.call("duplicates.list", json!({}))?;
            let names = category_names(ctx)?;
            let groups: Vec<Value> = list(&groups)
                .iter()
                .map(|group| Value::Array(list(group).iter().map(|g| summary(g, &names)).collect()))
                .collect();
            Ok(json!({ "groups": groups }))
        }
        "list_sessions" => Ok(
            json!({ "sessions": ctx.call("sessions.list", json!({ "game": text(args, "game")? }))? }),
        ),
        "list_exclusions" => Ok(json!({ "exclusions": ctx.call("exclusions.list", json!({}))? })),
        "list_views" => Ok(json!({ "sections": ctx.call("views.list", json!({}))? })),
        "view_games" => {
            let filters = Filters {
                view: Some(text(args, "view")?),
                search: optional(args, "search")?,
                ..Filters::default()
            };
            let query = commands::query(ctx, &filters)?;
            first_games(ctx, query, limit(args)?)
        }
        "library_stats" => {
            let mut stats = ctx.call("stats", json!({}))?;
            // Day-by-day and hour-by-hour grids are for charts, not for reading.
            if let Some(map) = stats.as_object_mut() {
                map.remove("calendar");
                map.remove("hours");
            }
            Ok(stats)
        }
        "metadata_sources" => Ok(json!({ "sources": ctx.call("metadata.sources", json!({}))? })),
        "search_metadata" => Ok(json!({ "results": ctx.call(
            "metadata.search",
            json!({ "source": text(args, "source")?, "query": text(args, "query")? }),
        )? })),
        "app_info" => ctx.call("app.info", json!({})),

        "add_game" => {
            let game = ctx.call(
                "games.add",
                json!({ "game": {
                    "executable": text(args, "executable")?,
                    "name": optional(args, "name")?,
                    "args": optional(args, "args")?,
                    "workingDir": optional(args, "workingDir")?,
                    "coverImage": optional(args, "coverImage")?,
                }}),
            )?;
            one_summary(ctx, &game)
        }
        "edit_game" => {
            let mut update = Map::new();
            for key in ["name", "favorite", "hidden", "kind", "detectLaunches"] {
                if let Some(value) = args.get(key).filter(|v| !v.is_null()) {
                    update.insert(key.into(), value.clone());
                }
            }
            let mut params = json!({ "game": text(args, "game")?, "update": update });
            if let Some(status) = optional(args, "completionStatus")? {
                params["completionStatus"] = commands::completion_status(ctx, &status)?;
            }
            if update.is_empty() && params.get("completionStatus").is_none() {
                return Err(Fail::usage("Nothing to change"));
            }
            let game = ctx.call("games.update", params)?;
            one_summary(ctx, &game)
        }
        "set_game_categories" => {
            let mut params = json!({
                "game": text(args, "game")?,
                "add": optional_list(args, "add")?.unwrap_or_default(),
                "remove": optional_list(args, "remove")?.unwrap_or_default(),
            });
            if let Some(set) = optional_list(args, "set")? {
                params["set"] = json!(set);
            }
            let game = ctx.call("games.categories", params)?;
            one_summary(ctx, &game)
        }
        "play_game" | "install_game" | "uninstall_game" => {
            let method = match name {
                "play_game" => "games.play",
                "install_game" => "games.install",
                _ => "games.uninstall",
            };
            let game = text(args, "game")?;
            ctx.call(
                method,
                json!({ "game": game, "copy": optional(args, "copy")? }),
            )?;
            Ok(json!({ "ok": true }))
        }
        "write_store_categories" => ctx.call(
            "stores.writeCategories",
            json!({ "store": text(args, "store")? }),
        ),
        "restore_store_categories" => ctx.call(
            "stores.restoreCategories",
            json!({ "store": text(args, "store")? }),
        ),
        "scan_stores" => Ok(
            json!({ "results": ctx.call("stores.scan", json!({ "store": optional(args, "store")? }))? }),
        ),
        "combine_games" => {
            let game = ctx.call(
                "games.combine",
                json!({ "into": text(args, "into")?, "others": required_list(args, "others")? }),
            )?;
            one_summary(ctx, &game)
        }
        "separate_copy" | "prefer_copy" => {
            let method = if name == "separate_copy" {
                "games.separate"
            } else {
                "games.preferCopy"
            };
            let game = ctx.call(
                method,
                json!({ "game": text(args, "game")?, "copy": text(args, "copy")? }),
            )?;
            one_summary(ctx, &game)
        }
        "dismiss_duplicates" => {
            let games = required_list(args, "games")?;
            if games.len() < 2 {
                return Err(Fail::usage("Name at least two games"));
            }
            ctx.call("duplicates.dismiss", json!({ "games": games }))?;
            Ok(json!({ "ok": true }))
        }
        "create_category" => Ok(
            json!({ "category": ctx.call("categories.create", json!({ "name": text(args, "name")? }))? }),
        ),
        "rename_category" => Ok(json!({ "category": ctx.call(
            "categories.rename",
            json!({ "category": text(args, "category")?, "name": text(args, "name")? }),
        )? })),
        "add_session" => {
            let (start, seconds) = session_times(args)?;
            ctx.call(
                "sessions.add",
                json!({ "game": text(args, "game")?, "startedAt": start, "durationSeconds": seconds }),
            )?;
            Ok(json!({ "ok": true, "durationSeconds": seconds }))
        }
        "edit_session" => {
            let (start, seconds) = session_times(args)?;
            ctx.call(
                "sessions.update",
                json!({ "session": integer(args, "session")?, "startedAt": start, "durationSeconds": seconds }),
            )?;
            Ok(json!({ "ok": true }))
        }
        "remove_exclusion" => {
            ctx.call(
                "exclusions.remove",
                json!({ "store": text(args, "store")?, "storeGameId": text(args, "storeGameId")? }),
            )?;
            Ok(json!({ "ok": true }))
        }
        "refresh_metadata" => {
            let all = args.get("all").and_then(Value::as_bool) == Some(true);
            let game = optional(args, "game")?;
            if all == game.is_some() {
                return Err(Fail::usage("Give either game or all"));
            }
            Ok(json!({ "queued": ctx.call("metadata.refresh", json!({ "game": game }))? }))
        }
        "link_metadata" => {
            let game = text(args, "game")?;
            let link_name = match optional(args, "name")? {
                Some(name) => name,
                None => output::text(&ctx.call("games.get", json!({ "game": game }))?["name"]),
            };
            let linked = ctx.call(
                "metadata.link",
                json!({ "game": game, "link": { "source": text(args, "source")?, "id": text(args, "id")?, "name": link_name } }),
            )?;
            one_summary(ctx, &linked)
        }
        "unlink_metadata" => {
            let game = ctx.call(
                "metadata.link",
                json!({ "game": text(args, "game")?, "link": null }),
            )?;
            one_summary(ctx, &game)
        }
        "remove_games" => {
            let games = required_list(args, "games")?;
            let exclude = args
                .get("exclude")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            Ok(
                json!({ "removed": ctx.call("games.remove", json!({ "games": games, "exclude": exclude }))? }),
            )
        }
        "delete_category" => {
            ctx.call(
                "categories.delete",
                json!({ "category": text(args, "category")? }),
            )?;
            Ok(json!({ "ok": true }))
        }
        "merge_categories" => Ok(json!({ "category": ctx.call(
            "categories.merge",
            json!({ "from": text(args, "from")?, "into": text(args, "into")? }),
        )? })),
        "delete_session" => {
            ctx.call(
                "sessions.delete",
                json!({ "session": integer(args, "session")? }),
            )?;
            Ok(json!({ "ok": true }))
        }
        _ => Err(Fail::usage(format!("Unknown tool: {name}"))),
    }
}

/// The library's filters from a tool's arguments.
fn filters(args: &Value) -> Result<Filters, Fail> {
    let flag = |key: &str| args.get(key).and_then(Value::as_bool);
    let mut filters = Filters {
        search: optional(args, "search")?,
        stores: optional_list(args, "stores")?.unwrap_or_default(),
        categories: optional_list(args, "categories")?.unwrap_or_default(),
        installed: flag("installed") == Some(true),
        not_installed: flag("installed") == Some(false),
        favorite: flag("favorite") == Some(true),
        not_favorite: flag("favorite") == Some(false),
        played: flag("played") == Some(true),
        never_played: flag("played") == Some(false),
        view: optional(args, "view")?,
        ..Filters::default()
    };
    match optional(args, "hidden")?.as_deref() {
        None | Some("visible") => {}
        Some("hidden") => filters.hidden = true,
        Some("all") => filters.include_hidden = true,
        Some(other) => return Err(Fail::usage(format!("hidden: unknown value '{other}'"))),
    }
    filters.kind = match optional(args, "kind")?.as_deref() {
        None => None,
        Some("games") => Some(KindFilter::Games),
        Some("apps") => Some(KindFilter::Apps),
        Some("both") => Some(KindFilter::Both),
        Some(other) => return Err(Fail::usage(format!("kind: unknown value '{other}'"))),
    };
    if let Some(sort) = optional(args, "sort")? {
        filters.sort = Some(
            SortField::value_variants()
                .iter()
                .copied()
                .find(|s| s.wire() == sort)
                .ok_or_else(|| Fail::usage(format!("sort: unknown field '{sort}'")))?,
        );
    }
    match flag("descending") {
        Some(true) => filters.desc = true,
        Some(false) => filters.asc = true,
        None => {}
    }
    if let Some(filter) = args.get("filter").filter(|v| !v.is_null()) {
        filters.filter = Some(filter.to_string());
    }
    Ok(filters)
}

fn limit(args: &Value) -> Result<usize, Fail> {
    match args.get("limit").filter(|v| !v.is_null()) {
        None => Ok(DEFAULT_LIMIT),
        Some(value) => value
            .as_u64()
            .filter(|n| *n >= 1)
            .map(|n| usize::try_from(n).unwrap_or(usize::MAX))
            .ok_or_else(|| Fail::usage("limit must be a positive integer")),
    }
}

fn session_times(args: &Value) -> Result<(String, u64), Fail> {
    let start = output::parse_time(&text(args, "startedAt")?).map_err(Fail::usage)?;
    let seconds = output::parse_duration(&text(args, "duration")?).map_err(Fail::usage)?;
    Ok((start.to_rfc3339(), seconds))
}

// ---------------------------------------------------------------------------------------------
// Compact games

fn summaries(ctx: &mut Context, games: &Value, limit: usize) -> Result<Value, Fail> {
    let names = category_names(ctx)?;
    let all = list(games);
    let shown: Vec<Value> = all.iter().take(limit).map(|g| summary(g, &names)).collect();
    Ok(json!({ "games": shown, "total": all.len(), "truncated": all.len() > shown.len() }))
}

/// The first `limit` games of `query` (only those are sent), with the number of all matches.
fn first_games(ctx: &mut Context, mut query: Value, limit: usize) -> Result<Value, Fail> {
    let total = ctx
        .call("games.count", json!({ "query": query }))?
        .as_u64()
        .unwrap_or_default();
    query["limit"] = json!(u32::try_from(limit).unwrap_or(u32::MAX));
    let games = ctx.call("games.list", json!({ "query": query }))?;
    let names = category_names(ctx)?;
    let shown: Vec<Value> = list(&games)
        .iter()
        .take(limit)
        .map(|g| summary(g, &names))
        .collect();
    let total = usize::try_from(total)
        .unwrap_or(usize::MAX)
        .max(shown.len());
    Ok(json!({ "games": shown, "total": total, "truncated": total > shown.len() }))
}

fn one_summary(ctx: &mut Context, game: &Value) -> Result<Value, Fail> {
    let names = category_names(ctx)?;
    Ok(json!({ "game": summary(game, &names) }))
}

/// What an agent needs to tell games apart and pick one; `get_game` has the rest.
fn summary(game: &Value, categories: &HashMap<String, String>) -> Value {
    let stores: Vec<Value> = list(&game["copies"])
        .iter()
        .map(|c| {
            let mut copy =
                json!({ "store": c["source"], "id": c["id"], "installed": c["installed"] });
            if let Some(q) = c["qualifier"].as_str() {
                copy["qualifier"] = json!(q);
            }
            copy
        })
        .collect();
    let category_names: Vec<String> = list(&game["categories"])
        .iter()
        .map(|id| {
            let id = output::text(id);
            categories.get(&id).cloned().unwrap_or(id)
        })
        .collect();
    json!({
        "id": game["id"],
        "name": game["name"],
        "kind": game["kind"],
        "stores": stores,
        "installed": game["installed"],
        "playtimeSeconds": game["playtimeSeconds"],
        "lastPlayed": game["lastPlayed"],
        "favorite": game["favorite"],
        "hidden": game["hidden"],
        "categories": category_names,
        "completionStatus": game["completionStatus"],
        "releaseDate": game["releaseDate"],
    })
}

fn category_names(ctx: &mut Context) -> Result<HashMap<String, String>, Fail> {
    let categories = ctx.call("categories.list", json!({}))?;
    Ok(list(&categories)
        .iter()
        .map(|c| (output::text(&c["id"]), output::text(&c["name"])))
        .collect())
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// Arguments

fn text(args: &Value, key: &str) -> Result<String, Fail> {
    optional(args, key)?.ok_or_else(|| Fail::usage(format!("Missing argument '{key}'")))
}

fn optional(args: &Value, key: &str) -> Result<Option<String>, Fail> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(Fail::usage(format!("'{key}' must be a string"))),
    }
}

fn optional_list(args: &Value, key: &str) -> Result<Option<Vec<String>>, Fail> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| Fail::usage(format!("'{key}' must be a list of strings")))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
        Some(_) => Err(Fail::usage(format!("'{key}' must be a list of strings"))),
    }
}

fn required_list(args: &Value, key: &str) -> Result<Vec<String>, Fail> {
    let items = optional_list(args, key)?.unwrap_or_default();
    if items.is_empty() {
        return Err(Fail::usage(format!("'{key}' needs at least one entry")));
    }
    Ok(items)
}

fn integer(args: &Value, key: &str) -> Result<i64, Fail> {
    args.get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| Fail::usage(format!("'{key}' must be an integer")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_are_unique_and_valid() {
        let tools = all();
        let mut names: Vec<&str> = tools.iter().map(|t| t.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), tools.len());
        for tool in &tools {
            assert!(
                tool.name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_'),
                "{}",
                tool.name
            );
            let schema = tool.describe();
            assert_eq!(schema["inputSchema"]["type"], "object", "{}", tool.name);
            // Every required argument is a declared property.
            for required in list(&schema["inputSchema"]["required"]) {
                let key = required.as_str().unwrap();
                assert!(
                    schema["inputSchema"]["properties"].get(key).is_some(),
                    "{}: {key}",
                    tool.name
                );
            }
            let hints = tool.hints;
            assert!(!(hints.read_only && hints.destructive), "{}", tool.name);
            // A tool that starts programs reaches beyond the library, and does something new
            // each time.
            if hints.starts_programs {
                assert!(hints.open_world && !hints.read_only, "{}", tool.name);
            }
        }
    }

    #[test]
    fn tools_that_start_programs_say_so() {
        let tools = all();
        let starting: Vec<&str> = tools
            .iter()
            .filter(|t| t.hints.starts_programs)
            .map(|t| t.name)
            .collect();
        assert_eq!(
            starting,
            ["add_game", "play_game", "install_game", "uninstall_game"]
        );
        for tool in tools.iter().filter(|t| t.hints.starts_programs) {
            let described = tool.describe();
            assert_eq!(
                described["annotations"]["openWorldHint"], true,
                "{}",
                tool.name
            );
        }
        let add = tools.iter().find(|t| t.name == "add_game").unwrap();
        assert!(!add.hints.idempotent);
        assert!(add.description.contains("play_game will start"));
        for name in ["create_category", "combine_games", "play_game"] {
            let tool = tools.iter().find(|t| t.name == name).unwrap();
            assert!(!tool.hints.idempotent, "{name}");
        }
    }

    #[test]
    fn filters_from_arguments() {
        let f = filters(&json!({
            "installed": false, "favorite": true, "hidden": "all", "kind": "both",
            "sort": "lastPlayed", "descending": false, "stores": ["steam"],
        }))
        .unwrap();
        assert!(f.not_installed && !f.installed);
        assert!(f.favorite && f.include_hidden && f.asc);
        assert_eq!(f.sort, Some(SortField::LastPlayed));
        assert_eq!(f.stores, vec!["steam"]);
        assert!(filters(&json!({ "sort": "nope" })).is_err());
        assert!(filters(&json!({ "hidden": 3 })).is_err());
    }

    #[test]
    fn summaries_name_categories_and_stores() {
        let names = HashMap::from([("c1".to_string(), "RPG".to_string())]);
        let game = json!({
            "id": "g", "name": "Hades", "categories": ["c1", "gone"],
            "copies": [{"source": "steam", "id": "g", "installed": true}],
        });
        let s = summary(&game, &names);
        assert_eq!(s["categories"], json!(["RPG", "gone"]));
        assert_eq!(s["stores"][0]["store"], "steam");
    }
}
