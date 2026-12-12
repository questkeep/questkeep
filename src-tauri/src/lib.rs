//! Thin Tauri shell: exposes core functionality as commands and forwards core events to the UI.

mod activity_layer;
mod autostart;
mod backups;
mod cli_server;
mod commands;
mod console;
mod external;
mod game_window;
mod i18n;
mod install_kind;
mod open;
mod plugin_files;
mod protocol;
mod safe_mode;
mod signin;
mod startup;
mod theme_editor_window;
mod tray;
mod tray_theme;
mod updates;
mod websearch;
mod window;

use std::sync::Arc;

use questkeep_core::Library;
use questkeep_core::auth::{AuthError, KeyringTokenStore, TokenStore};
use questkeep_core::events::EventBus;
use std::time::Duration;

use questkeep_core::images::{CoverFetcher, MetadataFetcher};
use questkeep_core::launcher::Launcher;
use questkeep_core::paths::DataPaths;
use questkeep_core::providers::ProviderRegistry;
use questkeep_core::tray::{self as tray_logic, MINIMIZED_ARG};
use questkeep_plugins::{PluginManager, PluginServices};
use tauri::{Emitter, Manager, RunEvent};
use tauri_plugin_autostart::MacosLauncher;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::prelude::*;

/// Name of the event every core event is forwarded as.
const CORE_EVENT: &str = "core-event";
/// Concurrent cover downloads.
const COVER_WORKERS: usize = 4;
/// Minimum time between two store metadata requests.
const METADATA_INTERVAL: Duration = Duration::from_millis(1500);

/// Shared state behind every command.
pub struct AppState {
    pub library: Library,
    pub launcher: Launcher,
    pub covers: CoverFetcher,
    pub metadata: MetadataFetcher,
    /// Installed plugins; their stores live in the library's provider registry.
    pub plugins: PluginManager,
}

impl AppState {
    /// Queues cover downloads for games without one, if enabled in settings.
    pub fn queue_missing_covers(&self) {
        if !self.library.settings().download_covers {
            return;
        }
        match self.library.missing_cover_jobs() {
            Ok(jobs) => {
                let queued = self.covers.enqueue(jobs);
                if queued > 0 {
                    tracing::info!(queued, "queued cover downloads");
                }
            }
            Err(err) => tracing::warn!(%err, "could not list games without covers"),
        }
    }

    /// Queues metadata downloads for games never checked, if enabled in settings.
    pub fn queue_missing_metadata(&self) {
        if !self.library.settings().fetch_metadata {
            return;
        }
        match self.library.missing_metadata_jobs() {
            Ok(jobs) => {
                let queued = self.metadata.enqueue(jobs);
                if queued > 0 {
                    tracing::info!(queued, "queued metadata downloads");
                }
            }
            Err(err) => tracing::warn!(%err, "could not list games without metadata"),
        }
    }

    /// Queues icon jobs for games without an icon. Each game is tried once per run; the jobs
    /// share the metadata worker and run after the metadata queued before them.
    pub fn queue_missing_icons(&self) {
        match self.library.missing_icon_ids() {
            Ok(ids) => {
                let queued = self.metadata.enqueue_icons(ids);
                if queued > 0 {
                    tracing::info!(queued, "queued icon jobs");
                }
            }
            Err(err) => tracing::warn!(%err, "could not list games without icons"),
        }
    }

    /// Queues the one logo search of games from before logos (marked by a migration). Runs
    /// after the metadata queued before it.
    pub fn queue_pending_logos(&self) {
        if !self.library.settings().fetch_metadata {
            return;
        }
        match self.library.pending_logo_ids() {
            Ok(ids) => {
                let queued = self.metadata.enqueue_logos(ids);
                if queued > 0 {
                    tracing::info!(queued, "queued logo searches");
                }
            }
            Err(err) => tracing::warn!(%err, "could not list games waiting for a logo"),
        }
    }

    /// Follow-up downloads after the library changed (a scan or startup).
    pub fn queue_downloads(&self) {
        self.queue_missing_covers();
        self.queue_missing_metadata();
        self.queue_missing_icons();
        self.queue_pending_logos();
    }
}

fn init_logging(paths: &DataPaths) -> Option<WorkerGuard> {
    // Each log has its own filter: the activity log keeps its events whatever QUESTKEEP_LOG says.
    let filter = || {
        EnvFilter::try_from_env("QUESTKEEP_LOG")
            .unwrap_or_else(|_| EnvFilter::new("info,questkeep=debug,questkeep_core=debug"))
    };
    let file_appender = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("questkeep")
        .filename_suffix("log")
        .max_log_files(7)
        .build(paths.logs_dir());
    let (file_layer, guard) = match file_appender {
        Ok(appender) => {
            let (writer, guard) = tracing_appender::non_blocking(appender);
            let layer = tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(writer)
                .with_filter(filter());
            (Some(layer), Some(guard))
        }
        Err(_) => (None, None),
    };
    let stderr_layer =
        cfg!(debug_assertions).then(|| tracing_subscriber::fmt::layer().with_filter(filter()));
    // The hint matters: a `filter_fn` without one makes the whole subscriber report TRACE as its most
    // verbose level, so the `log` bridge forwards every trace record of dependencies (Cranelift and
    // regalloc2 emit millions while compiling a plugin) into the subscriber, which drops them. That
    // made installing a plugin ~10x slower (4.4 s instead of 0.45 s). Activity events are INFO and up.
    let activity_layer = activity_layer::ActivityLayer::new(activity_layer::sink()).with_filter(
        tracing_subscriber::filter::filter_fn(|meta| meta.target() == activity_layer::TARGET)
            .with_max_level_hint(tracing_subscriber::filter::LevelFilter::INFO),
    );
    let _ = tracing_subscriber::registry()
        .with(file_layer)
        .with(stderr_layer)
        .with(activity_layer)
        .try_init();
    guard
}

/// What setup builds: the state and the library's pipe (the lock on the data folder, served
/// for the command line).
struct Started {
    state: AppState,
    pipe: questkeep_ipc::Listener,
}

/// The data folder, with logging into it set up (the guard keeps the log writer alive).
fn open_data_folder() -> Result<(DataPaths, Option<WorkerGuard>), startup::StartError> {
    let paths = DataPaths::resolve()?;
    paths
        .ensure_dirs()
        .map_err(|e| startup::StartError::Other(e.to_string()))?;
    let guard = init_logging(&paths);
    Ok((paths, guard))
}

fn build_state(app: &tauri::AppHandle, paths: DataPaths) -> Result<Started, startup::StartError> {
    tracing::info!(
        version = questkeep_core::app_version(),
        data_dir = %paths.root().display(),
        portable = paths.is_portable(),
        "starting Questkeep"
    );
    // Before anything touches the library: a second process on the same data folder stops here.
    let pipe = startup::claim_library(&paths)?;
    // Safe mode (asked for, or offered after a restart loop) is decided before any plugin loads.
    let safe = safe_mode::decide(&paths);

    // Only the images folder is reachable through the asset protocol.
    if let Err(err) = app
        .asset_protocol_scope()
        .allow_directory(paths.images_dir(), true)
    {
        tracing::error!(%err, "could not allow the images directory in the asset scope");
    }

    let events = EventBus::new();
    let handle = app.clone();
    events.subscribe(move |event| {
        // Only the main window listens (never the store login windows). With no window (the
        // app waits in the tray) this is a no-op.
        if let Err(err) = handle.emit_to(window::MAIN_WINDOW, CORE_EVENT, event) {
            tracing::debug!(%err, "could not forward event to the UI");
        }
    });
    game_window::watch(app, &events);

    // Every copy shares the keyring, but a copy with its own data folder (portable, or the
    // development build) has its own browser profiles, where a website sign-in may look signed
    // out while the installed app still has it: such a copy never drops a shared sign-in on its
    // own. A hidden test instance deletes nothing at all.
    // Demo runs (screenshots) start signed out everywhere and never touch the keyring.
    let keyring: Arc<dyn TokenStore> = if window::demo_mode() {
        tracing::info!("QUESTKEEP_DEMO=1: sign-ins are kept in memory only");
        Arc::new(questkeep_core::auth::MemoryTokenStore::default())
    } else if window::keep_hidden() {
        Arc::new(SharedTokenStore {
            deletes: false,
            label: "hidden test run",
        })
    } else if paths.is_portable() {
        Arc::new(SharedTokenStore {
            deletes: true,
            label: "copy with its own data folder",
        })
    } else {
        Arc::new(KeyringTokenStore::new())
    };
    let web_session = Arc::new(signin::ShellWebSession::new(
        app.clone(),
        paths.webview_dir(),
    ));
    let providers = ProviderRegistry::with_stores(questkeep_stores::builtin(
        keyring.clone(),
        Some(&paths.cache_dir()),
        Some(web_session.clone()),
    ));
    // Plugin stores are added to the very registry the library and the fetchers use. They keep
    // their secrets in the same keyring (under their own names) and use the same hidden windows
    // for website sessions.
    let plugins = PluginManager::new(paths.clone(), providers.clone(), events.clone());
    plugins.set_suspended(safe);
    plugins.set_services(PluginServices {
        secrets: keyring.clone(),
        web: Some(web_session),
    });
    let library = Library::open(paths, providers.clone(), events.clone(), keyring)?;
    activity_layer::sink().attach(library.activity().clone());
    match library.database().recover_open_sessions() {
        Ok(ids) if !ids.is_empty() => {
            tracing::info!(count = ids.len(), "recovered unfinished play sessions");
        }
        Ok(_) => {}
        Err(err) => tracing::error!(%err, "could not recover play sessions"),
    }
    let launcher = Launcher::new(library.database().clone(), events.clone());
    launcher.set_uri_rules(questkeep_core::launcher::UriRules::new(
        library.database().clone(),
        library.providers().clone(),
    ));
    launcher.set_hooks(Arc::new(questkeep_core::automation::Automation::new(
        library.database().clone(),
        library.providers().clone(),
        library.settings_store().clone(),
        library.notifications().clone(),
        Some(library.scripts().clone()),
        launcher.running_games(),
    )));
    launcher.start_watching(library.settings().detect_external_launches);
    let covers = CoverFetcher::new(
        library.database().clone(),
        library.images().clone(),
        providers.clone(),
        events.clone(),
        library.artwork().clone(),
        COVER_WORKERS,
    );
    let metadata = MetadataFetcher::new(
        library.database().clone(),
        library.images().clone(),
        providers,
        events,
        library.artwork().clone(),
        library.igdb().clone(),
        library.resolver().clone(),
        METADATA_INTERVAL,
    );
    Ok(Started {
        state: AppState {
            library,
            launcher,
            covers,
            metadata,
            plugins,
        },
        pipe,
    })
}

/// Startup work that must not delay the window: provider scans and image/metadata downloads.
fn spawn_startup_tasks(state: Arc<AppState>) {
    // Looks for plugin updates a little later (and every 12 hours), never blocking startup.
    {
        let settings_state = state.clone();
        questkeep_plugins::spawn_scheduler(
            state.plugins.clone(),
            state.library.notifications().clone(),
            || questkeep_plugins::RegistryConfig::new(&questkeep_core::app_version()),
            move || settings_state.library.settings().check_plugin_updates,
        );
    }
    // Games from before an update get the files newer versions make for them (cover tiles for the
    // tray popup, ...) while the app is already usable; the tray picks them up when done.
    let migrating = state.clone();
    let spawned = std::thread::Builder::new()
        .name("game-state".into())
        .spawn(move || {
            if let Err(err) = migrating.library.migrate_game_states(tray::games_changed) {
                tracing::warn!(%err, "could not bring the games' data up to date");
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(%err, "could not start the game state migration");
    }
    let watcher = state.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Before the first sync, so the stores of plugins are synced too.
        state.plugins.load_enabled();
        // The bell entry for plugin updates, from the cached index (no network, no waiting for
        // the check): created when updates are pending and the user has not dismissed them.
        state.plugins.sync_update_notice(
            &questkeep_plugins::RegistryConfig::new(&questkeep_core::app_version()),
            state.library.notifications(),
            state.library.settings().check_plugin_updates,
        );
        // Games of a store that moved to a plugin: say once which plugin syncs them now.
        state.library.notice_moved_stores();
        if state.library.settings().scan_on_startup {
            state
                .library
                .scan_all_with(questkeep_core::library::SyncTrigger::Startup);
        } else {
            state.library.watch_install_folders();
        }
        state.queue_downloads();
    });
    let started = std::time::Instant::now();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(BACKGROUND_POLL);
            let library = &watcher.library;
            // Installs handed to a store client: checked until they finish (cheap while none are).
            // A sync here can add games: their artwork and metadata are queued like after any sync.
            if library.has_install_watches() && library.poll_installs() {
                watcher.queue_downloads();
            }
            // The rest reads every store, which can cost a playing game a few frames: it waits.
            if !watcher.launcher.running().is_empty() {
                continue;
            }
            if library.poll_install_folders() {
                watcher.queue_downloads();
            }
            // Retention of the activity log (at most hourly).
            library.activity().prune_if_due();
            let settings = library.settings();
            // Without a sync at startup, the first automatic one waits a full interval.
            let waited = settings.scan_on_startup
                || started.elapsed().as_secs() >= u64::from(settings.auto_sync_minutes) * 60;
            if waited && library.is_scan_idle() && library.auto_sync_due(chrono::Utc::now()) {
                tracing::info!("automatic sync");
                library.scan_all_as(true);
                watcher.queue_downloads();
            }
        }
    });
}

/// How often watched installs, new install folders and the automatic sync are checked.
const BACKGROUND_POLL: Duration = Duration::from_secs(10);

/// The keyring for a copy that shares it with the installed app: website sign-ins that look
/// signed out in this copy's browser profile are kept (logged and skipped); with `deletes` off
/// (hidden test runs) nothing is ever deleted.
struct SharedTokenStore {
    deletes: bool,
    label: &'static str,
}

impl TokenStore for SharedTokenStore {
    fn load(&self, provider: &str) -> Result<Option<String>, AuthError> {
        KeyringTokenStore::new().load(provider)
    }

    fn save(&self, provider: &str, secret: &str) -> Result<(), AuthError> {
        KeyringTokenStore::new().save(provider, secret)
    }

    fn delete(&self, provider: &str) -> Result<(), AuthError> {
        if self.deletes {
            return KeyringTokenStore::new().delete(provider);
        }
        tracing::warn!(provider, "{}: keyring entry kept", self.label);
        Ok(())
    }

    fn forget_session(&self, provider: &str) -> Result<(), AuthError> {
        tracing::info!(
            provider,
            "{}: shared sign-in kept, this copy's session is signed out",
            self.label
        );
        Ok(())
    }
}

/// Only the main window and the theme editor's own window (our page, same bundle) may call app
/// commands. Store login windows load remote pages and must
/// never reach the core, whatever those pages do (they also have no capability, see
/// capabilities/default.json).
fn main_window_only(
    handler: impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    move |invoke| {
        let label = invoke.message.webview().label().to_string();
        if label != "main" && label != theme_editor_window::LABEL {
            tracing::warn!(
                command = %invoke.message.command(),
                window = %label,
                "rejected a command from a non-main window"
            );
            invoke
                .resolver
                .reject("This window is not allowed to call that command.");
            return true;
        }
        handler(invoke)
    }
}

/// Name of the event that tells the UI to fetch queued notices (`take_notices`).
const NOTICE_EVENT: &str = "app-notice";

/// A second start of a *different* executable hands over to this one and exits; tell the user,
/// or a newer build seems to run old code.
fn note_second_start(app: &tauri::AppHandle, started: Option<&str>) {
    let canonical = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into());
    let Ok(running) = std::env::current_exe() else {
        return;
    };
    let started = started.map(|s| canonical(std::path::Path::new(s)));
    let Some(notice) = tray_logic::second_start_notice(&canonical(&running), started.as_deref())
    else {
        return;
    };
    tracing::info!(started = ?started, "a different executable handed over to this instance");
    if let Some(lifecycle) = app.try_state::<window::Lifecycle>() {
        lifecycle.push_notice(notice);
    }
    // An open window shows it now; a new window fetches it on start.
    let _ = app.emit_to(window::MAIN_WINDOW, NOTICE_EVENT, ());
}

/// `--safe-mode` reached an instance that is already running normally: it cannot switch over, so
/// say how to get there.
fn note_safe_mode_ignored(app: &tauri::AppHandle) {
    tracing::info!("--safe-mode handed over to a running instance that is not in safe mode");
    if let Some(lifecycle) = app.try_state::<window::Lifecycle>() {
        lifecycle.push_notice(
            "Questkeep is already running, so it cannot start in safe mode now. \
             Choose Exit in the tray first, then start it with --safe-mode."
                .to_string(),
        );
    }
    let _ = app.emit_to(window::MAIN_WINDOW, NOTICE_EVENT, ());
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    console::release_own_console();
    let mut builder = tauri::Builder::default();
    // Starting Questkeep again (e.g. from the Start menu while it waits in the tray) shows the
    // running instance instead of opening a second process. Debug builds skip it so a dev
    // instance can run next to an installed one.
    if !cfg!(debug_assertions) {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            note_second_start(app, args.first().map(String::as_str));
            if questkeep_core::safe_mode::requested(&args) && !safe_mode::active() {
                note_safe_mode_ignored(app);
            }
            // A link or --start/--show/--search: the request decides about the window.
            if let Some(request) = questkeep_core::external::parse_request(&args) {
                external::handle(app, request);
                return;
            }
            // An autostart racing with a manual start must not pop the window up.
            if !tray_logic::parse_launch_args(&args).minimized {
                window::show_main_window_async(app);
            }
        }));
    }
    let app = builder
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![MINIMIZED_ARG]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_uri_scheme_protocol(plugin_files::SCHEME, plugin_files::serve)
        .setup(|app| {
            let (paths, log_guard) =
                open_data_folder().unwrap_or_else(|err| startup::abort(&err, None));
            let started = match build_state(app.handle(), paths) {
                Ok(started) => started,
                Err(err) => startup::abort(&err, log_guard),
            };
            if let Some(guard) = log_guard {
                // Keep the log writer alive for the whole process.
                app.manage(guard);
            }
            let state = Arc::new(started.state);
            app.manage(state.clone());
            cli_server::spawn(started.pipe, state.clone(), app.handle().clone());
            app.manage(window::Lifecycle::default());
            app.manage(theme_editor_window::Handoff::default());
            app.manage(game_window::GameWindow::default());
            app.manage(updates::Updates::default());
            app.manage(backups::QuitGuard::default());
            let lifecycle = app.state::<window::Lifecycle>();
            // Hidden test runs (QUESTKEEP_HIDDEN=1) must not show anything, a tray icon included.
            if window::keep_hidden() {
                tracing::info!("QUESTKEEP_HIDDEN=1: no tray icon");
            } else {
                match tray::create(app.handle(), &state) {
                    Ok(()) => lifecycle.set_tray_available(true),
                    Err(err) => tracing::error!(%err, "could not create the tray icon"),
                }
            }
            let settings = state.library.settings();
            let args = tray_logic::parse_launch_args(std::env::args());
            let request = questkeep_core::external::parse_request(std::env::args());
            // After an update the window comes back as it was, never into the tray.
            let resuming = questkeep_core::resume::pending(&state.library.paths().resume_file());
            let tray = lifecycle.tray_available();
            if !resuming
                && (tray_logic::start_in_tray(&settings, args, tray)
                    || (tray && external::stays_in_tray(request.as_ref())))
            {
                tracing::info!("started minimized or for a game: staying in the tray");
                lifecycle.set_hidden_to_tray(true);
            } else {
                window::create_main_window(app.handle())?;
            }
            if let Some(request) = request {
                external::handle(app.handle(), request);
            }
            protocol::register_on_startup();
            autostart::sync_on_startup(app.handle(), settings.start_with_system);
            backups::backup_on_startup(state.clone());
            spawn_startup_tasks(state);
            updates::check_on_startup(app.handle());
            Ok(())
        })
        .invoke_handler(main_window_only(tauri::generate_handler![
            commands::notifications,
            commands::add_notification,
            commands::mark_notifications_read,
            commands::dismiss_notification,
            commands::clear_notifications,
            commands::take_open_notifications,
            commands::global_scripts,
            commands::game_scripts,
            commands::get_script,
            commands::save_script,
            commands::delete_script,
            commands::set_script_enabled,
            commands::set_script_order,
            commands::set_own_script_order,
            commands::set_run_global_scripts,
            commands::script_runtimes,
            commands::script_variables,
            commands::import_script_file,
            commands::run_script,
            commands::run_script_draft,
            commands::stop_script_run,
            commands::list_games,
            commands::list_game_items,
            commands::account_warnings,
            commands::dismiss_account_warning,
            commands::list_backups,
            commands::backup_folder,
            commands::backup_now,
            commands::cancel_backup,
            commands::restore_backup,
            commands::check_backup_import,
            commands::import_backup,
            commands::quit_pending,
            commands::finish_quit,
            commands::cancel_quit,
            commands::list_values,
            commands::metadata_sources,
            commands::completion_settings,
            commands::set_completion_settings,
            commands::set_completion_status,
            commands::refresh_all_metadata,
            commands::game_player_count,
            commands::game_news,
            commands::game_trailers,
            commands::game_achievements,
            commands::game_activity,
            commands::game_sessions,
            commands::add_game_session,
            commands::update_game_session,
            commands::delete_game_session,
            commands::game_edit_info,
            commands::save_game_edits,
            commands::set_user_image,
            commands::remove_user_image,
            commands::image_sources,
            commands::image_options,
            commands::search_web_images,
            commands::launch_profiles,
            commands::save_launch_profile,
            commands::replace_launch_profiles,
            commands::game_tools,
            commands::replace_game_tools,
            commands::run_game_tool,
            commands::tool_icons,
            commands::link_icons,
            commands::tool_default_icon,
            commands::import_tool_icon,
            commands::create_shortcuts,
            commands::delete_launch_profile,
            commands::order_launch_profiles,
            commands::set_default_launch_profile,
            commands::get_game,
            commands::add_manual_game,
            commands::update_game,
            commands::set_cover,
            commands::remove_game,
            commands::list_providers,
            commands::list_plugins,
            commands::preview_plugin,
            commands::install_plugin,
            commands::fetch_plugin_registry,
            commands::preview_registry_plugin,
            commands::install_registry_plugin,
            commands::plugin_updates,
            commands::check_plugin_updates_now,
            commands::reload_plugin,
            commands::set_plugin_folder,
            commands::set_plugin_enabled,
            commands::set_plugin_watch,
            commands::remove_plugin,
            commands::get_plugin_settings,
            commands::save_plugin_settings,
            commands::scan_library,
            commands::write_store_categories,
            commands::restore_store_categories,
            commands::scan_all_libraries,
            commands::activity_page,
            commands::activity_details,
            commands::activity_batch_entries,
            commands::system_events,
            commands::activity_stats,
            commands::clear_activity,
            commands::launch_game,
            commands::install_game,
            commands::open_launcher_page,
            commands::price_site_suggestions,
            commands::price_site_icons,
            commands::refresh_price_site_icons,
            commands::uninstall_game,
            commands::combine_games,
            commands::separate_copy,
            commands::prefer_copy,
            commands::find_duplicates,
            commands::dismiss_duplicates,
            commands::add_game_with_option,
            commands::refresh_metadata,
            commands::metadata_search_sources,
            commands::installed_programs,
            commands::executable_icons,
            commands::search_metadata,
            commands::set_metadata_link,
            commands::refetch_artwork,
            commands::running_games,
            commands::app_info,
            commands::get_settings,
            commands::save_settings,
            commands::set_group_merges,
            commands::open_app_folder,
            commands::open_install_folder,
            commands::open_manual,
            commands::take_notices,
            commands::seed_fake_library,
            commands::check_update,
            commands::available_update,
            commands::take_update_request,
            commands::take_game_page_request,
            commands::take_search_request,
            commands::game_links,
            commands::install_update,
            commands::take_resume_state,
            commands::account_status,
            commands::sign_in,
            commands::sign_in_with_code,
            commands::sign_out,
            commands::count_games,
            commands::list_views,
            commands::create_view,
            commands::update_view,
            commands::duplicate_view,
            commands::delete_view,
            commands::create_view_section,
            commands::rename_view_section,
            commands::delete_view_section,
            commands::arrange_views,
            commands::sync_times,
            commands::start_page,
            commands::statistics,
            commands::playtime_chart,
            commands::last_page,
            commands::set_last_page,
            commands::setup_state,
            commands::finish_setup,
            commands::dismiss_igdb_hint,
            commands::test_igdb_credentials,
            commands::view_ui_states,
            commands::set_view_ui_state,
            commands::bulk_change,
            commands::remove_games,
            commands::list_import_exclusions,
            commands::remove_import_exclusion,
            commands::combine_with_plan,
            commands::list_categories,
            commands::create_category,
            commands::rename_category,
            commands::delete_category,
            commands::set_category_filter,
            commands::set_category_auto_keep,
            commands::open_devtools,
            theme_editor_window::open_theme_editor_window,
            theme_editor_window::take_theme_editor_state,
            theme_editor_window::close_theme_editor_window,
            commands::reorder_categories,
            commands::merge_categories,
            commands::separate_category_source,
            commands::set_game_categories,
            commands::list_launchers,
            commands::open_launcher,
            commands::exit_app,
            commands::list_user_themes,
            commands::save_user_theme,
            commands::delete_user_theme,
            commands::export_user_theme,
        ]))
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(err) => {
            startup::report(&startup::StartError::Other(err.to_string()));
            std::process::exit(1);
        }
    };

    app.run(|handle, event| match event {
        RunEvent::WindowEvent { label, event, .. } if label == window::MAIN_WINDOW => {
            window::on_main_window_event(handle, &event);
        }
        // The last window went away (or the app asked to exit). While the app waits in the tray
        // only a real exit (tray "Exit") may end the process.
        RunEvent::ExitRequested { code, api, .. } => {
            if window::keep_running(handle, code) {
                api.prevent_exit();
            }
        }
        RunEvent::Exit => {
            if let Some(state) = handle.try_state::<Arc<AppState>>() {
                tracing::info!("shutting down");
                state.covers.close();
                state.metadata.close();
                // Stops trackers and saves the elapsed time of running games.
                state.launcher.shutdown();
                safe_mode::note_exit(state.library.paths());
            }
        }
        _ => {}
    });
}
