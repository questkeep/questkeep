//! Each command: build the request, call Questkeep, print the answer (text or `--json`).

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::cli::{
    CategoryCommand, Command, DuplicatesCommand, EntryKind, ExclusionCommand, Filters, GameCommand,
    KindFilter, MetadataCommand, SessionCommand, SortField, StoreCommand, ViewCommand,
};
use crate::output::{self, duration, table, text, time, yes_no};
use crate::{Context, Fail, exit};

pub fn run(ctx: &mut Context, command: Command) -> Result<(), Fail> {
    match command {
        Command::Game(command) => game(ctx, command),
        Command::Play(args) => {
            let name = name_of(ctx, &args.game)?;
            ctx.call("games.play", json!({"game": args.game, "copy": args.copy}))?;
            done(ctx, &format!("Started {name}."))
        }
        Command::Install(args) => {
            let name = name_of(ctx, &args.game)?;
            ctx.call(
                "games.install",
                json!({"game": args.game, "copy": args.copy}),
            )?;
            done(ctx, &format!("Asked the store to install {name}."))
        }
        Command::Uninstall(args) => {
            let name = name_of(ctx, &args.game)?;
            ctx.call(
                "games.uninstall",
                json!({"game": args.game, "copy": args.copy}),
            )?;
            done(ctx, &format!("Asked the store to uninstall {name}."))
        }
        Command::Running => {
            let games = ctx.call("games.running", json!({}))?;
            if !ctx.printed_json(&games) {
                game_table(&games);
            }
            Ok(())
        }
        Command::Scan { store } => scan(ctx, store),
        Command::Store(StoreCommand::List) => stores(ctx),
        Command::Store(StoreCommand::WriteCategories { store }) => write_categories(ctx, &store),
        Command::Store(StoreCommand::RestoreCategories { store }) => {
            restore_categories(ctx, &store)
        }
        Command::Exclusion(command) => exclusion(ctx, command),
        Command::Category(command) => category(ctx, command),
        Command::Duplicates(command) => duplicates(ctx, command),
        Command::Session(command) => session(ctx, command),
        Command::Metadata(command) => metadata(ctx, command),
        Command::View(command) => view(ctx, command),
        Command::Stats => {
            let stats = ctx.call("stats", json!({}))?;
            if !ctx.printed_json(&stats) {
                print_stats(&stats);
            }
            Ok(())
        }
        Command::Watch => watch(ctx),
        Command::Info => {
            let info = ctx.call("app.info", json!({}))?;
            if !ctx.printed_json(&info) {
                output::fields(&[
                    ("Version", text(&info["version"])),
                    ("Data folder", text(&info["dataDir"])),
                    ("Logs", text(&info["logsDir"])),
                    ("Portable", yes_no(&info["portable"])),
                ]);
            }
            Ok(())
        }
        Command::Where => where_(ctx),
        Command::Mcp { .. } => Err(Fail::usage("qk mcp runs on its own")),
    }
}

/// Prints a plain confirmation; `--json` gets `{"ok": true}`.
fn done(ctx: &Context, message: &str) -> Result<(), Fail> {
    if !ctx.printed_json(&json!({"ok": true})) {
        println!("{message}");
    }
    Ok(())
}

fn name_of(ctx: &mut Context, game: &str) -> Result<String, Fail> {
    Ok(text(
        &ctx.call("games.get", json!({ "game": game }))?["name"],
    ))
}

// ---------------------------------------------------------------------------------------------
// Games

fn game(ctx: &mut Context, command: GameCommand) -> Result<(), Fail> {
    match command {
        GameCommand::List(filters) => {
            let limit = filters.limit;
            let mut query = query(ctx, &filters)?;
            if let Some(limit) = limit {
                // The app sends only that many; an older one ignores it (cut below).
                query["limit"] = json!(u32::try_from(limit).unwrap_or(u32::MAX));
            }
            let mut games = ctx.call("games.list", json!({ "query": query }))?;
            if let (Some(limit), Value::Array(list)) = (limit, &mut games) {
                list.truncate(limit);
            }
            if !ctx.printed_json(&games) {
                game_table(&games);
            }
            Ok(())
        }
        GameCommand::Count(filters) => {
            let query = query(ctx, &filters)?;
            let count = ctx.call("games.count", json!({ "query": query }))?;
            if !ctx.printed_json(&json!({ "count": count })) {
                println!("{count}");
            }
            Ok(())
        }
        GameCommand::Show { game } => {
            let game = ctx.call("games.get", json!({ "game": game }))?;
            if !ctx.printed_json(&game) {
                show_game(ctx, &game)?;
            }
            Ok(())
        }
        GameCommand::Add(args) => {
            let game = ctx.call(
                "games.add",
                json!({"game": {
                    "executable": args.executable,
                    "name": args.name,
                    "args": args.args,
                    "workingDir": args.working_dir,
                    "coverImage": args.cover,
                }}),
            )?;
            if !ctx.printed_json(&game) {
                println!("Added {} ({}).", text(&game["name"]), text(&game["id"]));
            }
            Ok(())
        }
        GameCommand::Edit(args) => {
            let mut update = Map::new();
            if let Some(name) = args.name {
                update.insert("name".into(), json!(name));
            }
            if let Some(favorite) = args.favorite {
                update.insert("favorite".into(), json!(favorite));
            }
            if let Some(hidden) = args.hidden {
                update.insert("hidden".into(), json!(hidden));
            }
            if let Some(kind) = args.kind {
                let kind = match kind {
                    EntryKind::Game => "game",
                    EntryKind::App => "app",
                };
                update.insert("kind".into(), json!(kind));
            }
            if let Some(detect) = args.detect_launches {
                update.insert("detectLaunches".into(), json!(detect));
            }
            let mut params = json!({"game": args.game, "update": update});
            if let Some(status) = args.status {
                params["completionStatus"] = completion_status(ctx, &status)?;
            }
            if update_is_empty(&params) {
                return Err(Fail::usage(
                    "Nothing to change: give --name, --favorite, --hidden, --kind, --status or --detect-launches",
                ));
            }
            let game = ctx.call("games.update", params)?;
            if !ctx.printed_json(&game) {
                println!("Changed {}.", text(&game["name"]));
            }
            Ok(())
        }
        GameCommand::Remove { games, exclude } => {
            let names = games
                .iter()
                .map(|g| name_of(ctx, g))
                .collect::<Result<Vec<_>, _>>()?;
            let question = match names.as_slice() {
                [one] => format!("Remove {one} from the library?"),
                many => format!("Remove {} games from the library?", many.len()),
            };
            ctx.confirm(&question)?;
            let removed = ctx.call("games.remove", json!({"games": games, "exclude": exclude}))?;
            if !ctx.printed_json(&json!({ "removed": removed })) {
                println!("Removed {removed} {}.", plural(&removed, "game", "games"));
            }
            Ok(())
        }
        GameCommand::Categories(args) => {
            let mut params = json!({"game": args.game, "add": args.add, "remove": args.remove});
            if let Some(set) = args.set {
                params["set"] = json!(set);
            }
            let game = ctx.call("games.categories", params)?;
            if !ctx.printed_json(&game) {
                let names = category_names(ctx)?;
                println!(
                    "{}: {}",
                    text(&game["name"]),
                    list_names(&game["categories"], &names, "no categories")
                );
            }
            Ok(())
        }
        GameCommand::Combine { into, others } => {
            let game = ctx.call("games.combine", json!({"into": into, "others": others}))?;
            if !ctx.printed_json(&game) {
                println!(
                    "{} is now in: {}.",
                    text(&game["name"]),
                    copies_text(&game["copies"])
                );
            }
            Ok(())
        }
        GameCommand::Separate { game, copy } => {
            let separated = ctx.call("games.separate", json!({"game": game, "copy": copy}))?;
            if !ctx.printed_json(&separated) {
                println!(
                    "{} ({}) is its own entry again.",
                    text(&separated["name"]),
                    text(&separated["id"])
                );
            }
            Ok(())
        }
        GameCommand::Prefer { game, copy } => {
            let game = ctx.call("games.preferCopy", json!({"game": game, "copy": copy}))?;
            if !ctx.printed_json(&game) {
                println!("{}: {}.", text(&game["name"]), copies_text(&game["copies"]));
            }
            Ok(())
        }
        GameCommand::OpenFolder { game } => {
            let folder = ctx.call("games.openFolder", json!({ "game": game }))?;
            if !ctx.printed_json(&json!({ "folder": folder })) {
                println!("Opened {}.", text(&folder));
            }
            Ok(())
        }
    }
}

fn update_is_empty(params: &Value) -> bool {
    params["update"].as_object().is_none_or(Map::is_empty)
        && params.get("completionStatus").is_none()
}

/// `--status`: a status by name or id, or "none".
pub(crate) fn completion_status(ctx: &mut Context, status: &str) -> Result<Value, Fail> {
    if status.eq_ignore_ascii_case("none") {
        return Ok(Value::Null);
    }
    let settings = ctx.call("completion.list", json!({}))?;
    let statuses = settings["statuses"].as_array().cloned().unwrap_or_default();
    statuses
        .iter()
        .find(|s| text(&s["id"]) == status || text(&s["name"]).eq_ignore_ascii_case(status))
        .map(|s| s["id"].clone())
        .ok_or_else(|| {
            let known: Vec<String> = statuses.iter().map(|s| text(&s["name"])).collect();
            Fail::new(
                exit::NOT_FOUND,
                "notFound",
                format!(
                    "No completion status '{status}' (there are: {}, none)",
                    known.join(", ")
                ),
            )
        })
}

/// The library query for `filters`, starting from a view's when `--view` is given.
pub(crate) fn query(ctx: &mut Context, filters: &Filters) -> Result<Value, Fail> {
    let mut query = match &filters.view {
        Some(name) => find_view(ctx, name)?["query"].clone(),
        None => json!({}),
    };
    let set = |query: &mut Value, key: &str, value: Value| query[key] = value;
    if let Some(search) = &filters.search {
        set(&mut query, "search", json!(search));
    }
    if !filters.stores.is_empty() {
        set(&mut query, "sources", json!(filters.stores));
    }
    if !filters.categories.is_empty() {
        let categories = ctx.call("categories.list", json!({}))?;
        let ids = filters
            .categories
            .iter()
            .map(|c| category_id(&categories, c))
            .collect::<Result<Vec<_>, _>>()?;
        set(&mut query, "categories", json!(ids));
    }
    let tri = |yes: bool, no: bool| match (yes, no) {
        (true, _) => Some("yes"),
        (_, true) => Some("no"),
        _ => None,
    };
    if let Some(v) = tri(filters.installed, filters.not_installed) {
        set(&mut query, "installed", json!(v));
    }
    if let Some(v) = tri(filters.favorite, filters.not_favorite) {
        set(&mut query, "favorite", json!(v));
    }
    if filters.played {
        set(&mut query, "played", json!("played"));
    } else if filters.never_played {
        set(&mut query, "played", json!("never"));
    }
    if filters.hidden {
        set(&mut query, "hidden", json!("hidden"));
    } else if filters.include_hidden {
        set(&mut query, "hidden", json!("all"));
    }
    if let Some(kind) = filters.kind {
        let kind = match kind {
            KindFilter::Games => "games",
            KindFilter::Apps => "apps",
            KindFilter::Both => "both",
        };
        set(&mut query, "kind", json!(kind));
    }
    if let Some(sort) = filters.sort {
        set(&mut query, "sort", json!(sort.wire()));
        set(&mut query, "descending", json!(sort != SortField::Name));
    }
    if filters.desc {
        set(&mut query, "descending", json!(true));
    } else if filters.asc {
        set(&mut query, "descending", json!(false));
    }
    if let Some(filter) = &filters.filter {
        let group: Value = serde_json::from_str(filter)
            .map_err(|e| Fail::usage(format!("--filter is not JSON: {e}")))?;
        set(&mut query, "filter", group);
    }
    Ok(query)
}

fn game_table(games: &Value) {
    let rows: Vec<Vec<String>> = games
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|g| {
            vec![
                text(&g["name"]),
                copies_text(&g["copies"]),
                if g["installed"].as_bool() == Some(true) {
                    "installed".into()
                } else {
                    String::new()
                },
                duration(g["playtimeSeconds"].as_u64().unwrap_or(0)),
                time(&g["lastPlayed"]),
                text(&g["id"]),
            ]
        })
        .collect();
    if rows.is_empty() {
        println!("No games.");
        return;
    }
    table(
        &[
            "NAME",
            "STORES",
            "INSTALLED",
            "PLAYTIME",
            "LAST PLAYED",
            "ID",
        ],
        &rows,
    );
}

/// `steam, gog*`: the stores of an entry, installed ones marked.
fn copies_text(copies: &Value) -> String {
    copies
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|c| {
            let mut name = text(&c["source"]);
            if let Some(q) = c["qualifier"].as_str() {
                name.push_str(&format!(" ({q})"));
            }
            name
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn show_game(ctx: &mut Context, game: &Value) -> Result<(), Fail> {
    let categories = category_names(ctx)?;
    let status = match game["completionStatus"].as_str() {
        Some(id) => {
            let settings = ctx.call("completion.list", json!({}))?;
            settings["statuses"]
                .as_array()
                .and_then(|list| list.iter().find(|s| s["id"] == id))
                .map_or_else(|| id.to_string(), |s| text(&s["name"]))
        }
        None => String::new(),
    };
    let copies: Vec<String> = game["copies"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|c| {
            format!(
                "{}{}{}  {}  {}",
                text(&c["source"]),
                c["qualifier"]
                    .as_str()
                    .map(|q| format!(" ({q})"))
                    .unwrap_or_default(),
                if c["installed"].as_bool() == Some(true) {
                    ", installed"
                } else {
                    ""
                },
                duration(c["playtimeSeconds"].as_u64().unwrap_or(0)),
                text(&c["id"]),
            )
        })
        .collect();
    let description = text(&game["description"]);
    let description = if description.chars().count() > 400 {
        format!("{}...", description.chars().take(400).collect::<String>())
    } else {
        description
    };
    output::fields(&[
        ("Name", text(&game["name"])),
        ("Id", text(&game["id"])),
        ("Kind", text(&game["kind"])),
        ("Copies", copies.join("\n")),
        ("Installed", yes_no(&game["installed"])),
        ("Install folder", text(&game["installDir"])),
        (
            "Playtime",
            duration(game["playtimeSeconds"].as_u64().unwrap_or(0)),
        ),
        ("Times played", text(&game["playCount"])),
        ("Last played", time(&game["lastPlayed"])),
        ("Added", time(&game["dateAdded"])),
        ("Favorite", yes_no(&game["favorite"])),
        ("Hidden", yes_no(&game["hidden"])),
        ("Completion", status),
        (
            "Categories",
            list_names(&game["categories"], &categories, ""),
        ),
        ("Released", text(&game["releaseDate"])),
        ("Developers", text(&game["developers"])),
        ("Publishers", text(&game["publishers"])),
        ("Genres", text(&game["genres"])),
        ("Description", description),
    ]);
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Categories

fn category(ctx: &mut Context, command: CategoryCommand) -> Result<(), Fail> {
    match command {
        CategoryCommand::List => {
            let categories = ctx.call("categories.list", json!({}))?;
            if !ctx.printed_json(&categories) {
                let rows: Vec<Vec<String>> = categories
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .map(|c| vec![text(&c["name"]), text(&c["gameCount"]), text(&c["id"])])
                    .collect();
                if rows.is_empty() {
                    println!("No categories.");
                } else {
                    table(&["NAME", "GAMES", "ID"], &rows);
                }
            }
            Ok(())
        }
        CategoryCommand::Create { name } => {
            let created = ctx.call("categories.create", json!({ "name": name }))?;
            if !ctx.printed_json(&created) {
                println!(
                    "Created {} ({}).",
                    text(&created["name"]),
                    text(&created["id"])
                );
            }
            Ok(())
        }
        CategoryCommand::Rename { category, name } => {
            let renamed = ctx.call(
                "categories.rename",
                json!({"category": category, "name": name}),
            )?;
            if !ctx.printed_json(&renamed) {
                println!("Renamed to {}.", text(&renamed["name"]));
            }
            Ok(())
        }
        CategoryCommand::Delete { category } => {
            ctx.confirm(&format!(
                "Delete the category {category}? Its games stay in the library."
            ))?;
            ctx.call("categories.delete", json!({ "category": category }))?;
            done(ctx, &format!("Deleted {category}."))
        }
        CategoryCommand::Merge { from, into } => {
            ctx.confirm(&format!(
                "Move every game of {from} into {into} and delete {from}?"
            ))?;
            let merged = ctx.call("categories.merge", json!({"from": from, "into": into}))?;
            if !ctx.printed_json(&merged) {
                println!(
                    "Merged into {} ({} games).",
                    text(&merged["name"]),
                    text(&merged["gameCount"])
                );
            }
            Ok(())
        }
    }
}

/// Category id → name.
fn category_names(ctx: &mut Context) -> Result<HashMap<String, String>, Fail> {
    let categories = ctx.call("categories.list", json!({}))?;
    Ok(categories
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|c| (text(&c["id"]), text(&c["name"])))
        .collect())
}

fn list_names(ids: &Value, names: &HashMap<String, String>, empty: &str) -> String {
    let list: Vec<String> = ids
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|id| {
            let id = text(id);
            names.get(&id).cloned().unwrap_or(id)
        })
        .collect();
    if list.is_empty() {
        empty.to_string()
    } else {
        list.join(", ")
    }
}

/// A category's id from its id or name; "none" is "no category".
fn category_id(categories: &Value, reference: &str) -> Result<String, Fail> {
    if reference.eq_ignore_ascii_case("none") {
        return Ok(":none".into());
    }
    categories
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .find(|c| text(&c["id"]) == reference || text(&c["name"]).eq_ignore_ascii_case(reference))
        .map(|c| text(&c["id"]))
        .ok_or_else(|| {
            Fail::new(
                exit::NOT_FOUND,
                "notFound",
                format!("No category named '{reference}'"),
            )
        })
}

// ---------------------------------------------------------------------------------------------
// Stores, exclusions, scans

fn scan(ctx: &mut Context, store: Option<String>) -> Result<(), Fail> {
    if !ctx.json {
        eprintln!("Syncing {}...", store.as_deref().unwrap_or("all stores"));
    }
    let results = ctx.call("stores.scan", json!({ "store": store }))?;
    let list = results.as_array().cloned().unwrap_or_default();
    let failed = list.iter().any(|r| r["ok"] == json!(false));
    if !ctx.printed_json(&results) {
        for result in &list {
            let store = text(&result["store"]);
            if result["ok"] == json!(true) {
                let s = &result["summary"];
                println!(
                    "{store}: {} added, {} updated, {} no longer installed",
                    text(&s["added"]),
                    text(&s["updated"]),
                    text(&s["uninstalled"])
                );
            } else {
                println!("{store}: failed: {}", text(&result["error"]));
            }
        }
    }
    if failed {
        let mut fail = Fail::new(exit::FAILED, "failed", "Some stores could not be synced.");
        fail.data = Some(results);
        // The results are printed already; with --json the error repeats them on stderr.
        return Err(fail);
    }
    Ok(())
}

fn write_categories(ctx: &mut Context, store: &str) -> Result<(), Fail> {
    let outcome = ctx.call("stores.writeCategories", json!({ "store": store }))?;
    if ctx.printed_json(&outcome) {
        return Ok(());
    }
    if outcome["status"] == json!("clientRunning") {
        let mut fail = Fail::new(
            exit::FAILED,
            "clientRunning",
            format!("{store} is running. Close it and run the command again."),
        );
        fail.data = Some(outcome);
        return Err(fail);
    }
    println!(
        "{store}: categories written for {} games",
        text(&outcome["games"])
    );
    Ok(())
}

fn restore_categories(ctx: &mut Context, store: &str) -> Result<(), Fail> {
    let outcome = ctx.call("stores.restoreCategories", json!({ "store": store }))?;
    if ctx.printed_json(&outcome) {
        return Ok(());
    }
    if outcome["status"] == json!("clientRunning") {
        let mut fail = Fail::new(
            exit::FAILED,
            "clientRunning",
            format!("{store} is running. Close it and run the command again."),
        );
        fail.data = Some(outcome);
        return Err(fail);
    }
    println!("{store}: restored as it was before categories were last written");
    Ok(())
}

fn stores(ctx: &mut Context) -> Result<(), Fail> {
    let answer = ctx.call("stores.list", json!({}))?;
    let stores = answer["stores"].clone();
    let accounts = answer["accounts"].clone();
    if ctx.printed_json(&json!({"stores": stores, "accounts": accounts})) {
        return Ok(());
    }
    let account_of = |id: &str| {
        accounts
            .as_array()
            .and_then(|list| list.iter().find(|a| a["provider"] == id))
            .map(|a| {
                if a["signedIn"].as_bool() == Some(true) {
                    match a["displayName"].as_str() {
                        Some(name) => format!("signed in ({name})"),
                        None => "signed in".into(),
                    }
                } else {
                    "signed out".into()
                }
            })
            .unwrap_or_default()
    };
    let rows: Vec<Vec<String>> = stores
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|s| {
            let id = text(&s["id"]);
            vec![
                id.clone(),
                text(&s["name"]),
                if s["installed"].as_bool() == Some(true) {
                    "installed".into()
                } else {
                    String::new()
                },
                account_of(&id),
            ]
        })
        .collect();
    table(&["ID", "NAME", "CLIENT", "ACCOUNT"], &rows);
    Ok(())
}

fn exclusion(ctx: &mut Context, command: ExclusionCommand) -> Result<(), Fail> {
    match command {
        ExclusionCommand::List => {
            let list = ctx.call("exclusions.list", json!({}))?;
            if !ctx.printed_json(&list) {
                let rows: Vec<Vec<String>> = list
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .map(|e| {
                        vec![
                            text(&e["name"]),
                            text(&e["source"]),
                            text(&e["sourceGameId"]),
                            time(&e["excludedAt"]),
                        ]
                    })
                    .collect();
                if rows.is_empty() {
                    println!("No excluded games.");
                } else {
                    table(&["NAME", "STORE", "STORE GAME ID", "EXCLUDED"], &rows);
                }
            }
            Ok(())
        }
        ExclusionCommand::Remove {
            store,
            store_game_id,
        } => {
            ctx.call(
                "exclusions.remove",
                json!({"store": store, "storeGameId": store_game_id}),
            )?;
            done(
                ctx,
                "Removed: the store adds the game again on its next sync.",
            )
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Duplicates, sessions, metadata, views

fn duplicates(ctx: &mut Context, command: DuplicatesCommand) -> Result<(), Fail> {
    match command {
        DuplicatesCommand::List => {
            let groups = ctx.call("duplicates.list", json!({}))?;
            if !ctx.printed_json(&groups) {
                let groups = groups.as_array().cloned().unwrap_or_default();
                if groups.is_empty() {
                    println!("No duplicates.");
                }
                for (i, group) in groups.iter().enumerate() {
                    if i > 0 {
                        println!();
                    }
                    game_table(group);
                }
            }
            Ok(())
        }
        DuplicatesCommand::Dismiss { games } => {
            ctx.call("duplicates.dismiss", json!({ "games": games }))?;
            done(ctx, "Dismissed.")
        }
    }
}

fn session(ctx: &mut Context, command: SessionCommand) -> Result<(), Fail> {
    match command {
        SessionCommand::List { game } => {
            let sessions = ctx.call("sessions.list", json!({ "game": game }))?;
            if !ctx.printed_json(&sessions) {
                let rows: Vec<Vec<String>> = sessions
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .map(|s| {
                        vec![
                            time(&s["startedAt"]),
                            duration(s["durationSeconds"].as_u64().unwrap_or(0)),
                            text(&s["id"]),
                        ]
                    })
                    .collect();
                if rows.is_empty() {
                    println!("No play sessions.");
                } else {
                    table(&["STARTED", "DURATION", "ID"], &rows);
                }
            }
            Ok(())
        }
        SessionCommand::Add {
            game,
            start,
            duration: length,
        } => {
            let (start, seconds) = session_times(&start, &length)?;
            ctx.call(
                "sessions.add",
                json!({"game": game, "startedAt": start, "durationSeconds": seconds}),
            )?;
            done(ctx, &format!("Added {}.", duration(seconds)))
        }
        SessionCommand::Edit {
            session,
            start,
            duration: length,
        } => {
            let (start, seconds) = session_times(&start, &length)?;
            ctx.call(
                "sessions.update",
                json!({"session": session, "startedAt": start, "durationSeconds": seconds}),
            )?;
            done(ctx, "Changed.")
        }
        SessionCommand::Delete { session } => {
            ctx.confirm(&format!("Delete play session {session}?"))?;
            ctx.call("sessions.delete", json!({ "session": session }))?;
            done(ctx, "Deleted.")
        }
    }
}

fn session_times(start: &str, length: &str) -> Result<(String, u64), Fail> {
    let start = output::parse_time(start).map_err(Fail::usage)?;
    let seconds = output::parse_duration(length).map_err(Fail::usage)?;
    Ok((start.to_rfc3339(), seconds))
}

fn metadata(ctx: &mut Context, command: MetadataCommand) -> Result<(), Fail> {
    match command {
        MetadataCommand::Refresh { game, all: _ } => {
            let queued = ctx.call("metadata.refresh", json!({ "game": game }))?;
            if !ctx.printed_json(&json!({ "queued": queued })) {
                println!(
                    "Queued {queued} {}; Questkeep fetches them in the background.",
                    plural(&queued, "download", "downloads")
                );
            }
            Ok(())
        }
        MetadataCommand::Sources => {
            let sources = ctx.call("metadata.sources", json!({}))?;
            if !ctx.printed_json(&sources) {
                let rows: Vec<Vec<String>> = sources
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .map(|s| vec![text(&s["id"]), text(&s["name"])])
                    .collect();
                table(&["ID", "NAME"], &rows);
            }
            Ok(())
        }
        MetadataCommand::Search { source, query } => {
            let hits = ctx.call("metadata.search", json!({"source": source, "query": query}))?;
            if !ctx.printed_json(&hits) {
                let rows: Vec<Vec<String>> = hits
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .map(|h| vec![text(&h["name"]), text(&h["releaseYear"]), text(&h["id"])])
                    .collect();
                if rows.is_empty() {
                    println!("Nothing found.");
                } else {
                    table(&["NAME", "YEAR", "ID"], &rows);
                }
            }
            Ok(())
        }
        MetadataCommand::Link {
            game,
            source,
            id,
            name,
        } => {
            let name = match name {
                Some(name) => name,
                None => name_of(ctx, &game)?,
            };
            let linked = ctx.call(
                "metadata.link",
                json!({"game": game, "link": {"source": source, "id": id, "name": name}}),
            )?;
            if !ctx.printed_json(&linked) {
                println!(
                    "Linked {}; its details are fetched again.",
                    text(&linked["name"])
                );
            }
            Ok(())
        }
        MetadataCommand::Unlink { game } => {
            let unlinked = ctx.call("metadata.link", json!({"game": game, "link": null}))?;
            if !ctx.printed_json(&unlinked) {
                println!("Unlinked {}.", text(&unlinked["name"]));
            }
            Ok(())
        }
    }
}

fn view(ctx: &mut Context, command: ViewCommand) -> Result<(), Fail> {
    match command {
        ViewCommand::List => {
            let sections = ctx.call("views.list", json!({}))?;
            if !ctx.printed_json(&sections) {
                let mut rows = Vec::new();
                for section in sections.as_array().map(Vec::as_slice).unwrap_or_default() {
                    for view in section["views"]
                        .as_array()
                        .map(Vec::as_slice)
                        .unwrap_or_default()
                    {
                        rows.push(vec![
                            text(&view["name"]),
                            text(&section["name"]),
                            text(&view["id"]),
                        ]);
                    }
                }
                table(&["NAME", "SECTION", "ID"], &rows);
            }
            Ok(())
        }
        ViewCommand::Games {
            view,
            search,
            limit,
        } => {
            let mut games = ctx.call(
                "views.games",
                json!({
                    "view": view,
                    "search": search,
                    "limit": limit.map(|n| u32::try_from(n).unwrap_or(u32::MAX)),
                }),
            )?;
            if let (Some(limit), Value::Array(list)) = (limit, &mut games) {
                list.truncate(limit);
            }
            if !ctx.printed_json(&games) {
                game_table(&games);
            }
            Ok(())
        }
    }
}

fn find_view(ctx: &mut Context, reference: &str) -> Result<Value, Fail> {
    let sections = ctx.call("views.list", json!({}))?;
    sections
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .flat_map(|s| s["views"].as_array().cloned().unwrap_or_default())
        .find(|v| text(&v["id"]) == reference || text(&v["name"]).eq_ignore_ascii_case(reference))
        .ok_or_else(|| {
            Fail::new(
                exit::NOT_FOUND,
                "notFound",
                format!("No view named '{reference}'"),
            )
        })
}

// ---------------------------------------------------------------------------------------------
// Statistics, events, where

fn print_stats(stats: &Value) {
    let seconds = |key: &str| duration(stats[key].as_u64().unwrap_or(0));
    let mut fields = vec![
        ("Games", text(&stats["games"])),
        ("Installed", text(&stats["installed"])),
        ("Never played", text(&stats["neverPlayed"])),
        ("Playtime", seconds("totalSeconds")),
        ("This week", seconds("thisWeekSeconds")),
        ("Last week", seconds("lastWeekSeconds")),
        (
            "Current streak",
            format!("{} days", text(&stats["currentStreak"])),
        ),
        (
            "Longest streak",
            format!("{} days", text(&stats["longestStreak"])),
        ),
    ];
    let top: Vec<String> = stats["topGames"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .take(10)
        .map(|g| {
            format!(
                "{}  {}",
                duration(g["seconds"].as_u64().unwrap_or(0)),
                text(&g["name"])
            )
        })
        .collect();
    fields.push((
        "Most played",
        top.join(
            "
",
        ),
    ));
    output::fields(&fields);
}

fn watch(ctx: &mut Context) -> Result<(), Fail> {
    let mut stream = ctx.connect()?;
    stream.call(questkeep_ipc::protocol::WATCH, json!({}))?;
    if !ctx.json {
        eprintln!("Watching Questkeep (Ctrl+C to stop)...");
    }
    let mut names: HashMap<String, String> = HashMap::new();
    while let Some(notification) = stream.next_notification()? {
        if notification.method != questkeep_ipc::protocol::EVENT {
            continue;
        }
        let event = notification.params;
        if ctx.json {
            println!("{event}");
            continue;
        }
        let kind = text(&event["type"]);
        // Background queue counters are too chatty for people.
        // `gameRemoved` repeats each game of a `gamesRemoved` (kept for `--json` readers).
        if kind == "backgroundWork" || kind == "activityAdded" || kind == "gameRemoved" {
            continue;
        }
        let mut line = format!("{} {kind}", chrono::Local::now().format("%H:%M:%S"));
        let mut name_of = |id: &str| match names.get(id) {
            Some(name) => name.clone(),
            None => {
                let name = ctx
                    .call("games.get", json!({ "game": id }))
                    .map(|g| text(&g["name"]))
                    .unwrap_or_else(|_| id.to_string());
                names.insert(id.to_string(), name.clone());
                name
            }
        };
        if let Some(id) = event["id"].as_str() {
            line.push(' ');
            line.push_str(&name_of(id));
        }
        if let Some(ids) = event["ids"].as_array() {
            let listed: Vec<String> = ids
                .iter()
                .filter_map(Value::as_str)
                .take(5)
                .map(&mut name_of)
                .collect();
            line.push(' ');
            line.push_str(&listed.join(", "));
            if ids.len() > listed.len() {
                line.push_str(&format!(" and {} more", ids.len() - listed.len()));
            }
        }
        let mut rest = event.clone();
        if let Some(map) = rest.as_object_mut() {
            map.remove("type");
            map.remove("id");
            map.remove("ids");
            if !map.is_empty() {
                line.push(' ');
                line.push_str(&rest.to_string());
            }
        }
        println!("{line}");
    }
    Ok(())
}

fn where_(ctx: &mut Context) -> Result<(), Fail> {
    let endpoint = ctx.endpoint.clone();
    let app = match ctx.connect() {
        Ok(client) => Some(client.app().clone()),
        Err(fail) if fail.code == exit::NOT_RUNNING => None,
        Err(fail) => return Err(fail),
    };
    let value = json!({
        "dataDir": endpoint.data_root().display().to_string(),
        "foundBy": ctx.found_by,
        "pipe": endpoint.address(),
        "running": app.is_some(),
        "app": app.as_ref().map(|a| json!({"version": a.version, "executable": a.executable, "pid": a.pid})),
    });
    if !ctx.printed_json(&value) {
        output::fields(&[
            ("Data folder", endpoint.data_root().display().to_string()),
            ("Found by", ctx.found_by.to_string()),
            ("Pipe", endpoint.address()),
            (
                "Questkeep",
                match &app {
                    Some(app) => format!(
                        "running: {} ({})",
                        app.version,
                        app.executable.as_deref().unwrap_or("?")
                    ),
                    None => "not running".into(),
                },
            ),
        ]);
    }
    Ok(())
}

fn plural(count: &Value, one: &'static str, many: &'static str) -> &'static str {
    if count.as_u64() == Some(1) { one } else { many }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_name_their_stores() {
        let copies = json!([{"source": "steam"}, {"source": "gog", "qualifier": "GOTY"}]);
        assert_eq!(copies_text(&copies), "steam, gog (GOTY)");
    }

    #[test]
    fn category_ids_by_name_or_id() {
        let categories = json!([{"id": "c1", "name": "RPG"}]);
        assert_eq!(category_id(&categories, "rpg").unwrap(), "c1");
        assert_eq!(category_id(&categories, "c1").unwrap(), "c1");
        assert_eq!(category_id(&categories, "none").unwrap(), ":none");
        assert_eq!(
            category_id(&categories, "x").unwrap_err().code,
            exit::NOT_FOUND
        );
    }
}
