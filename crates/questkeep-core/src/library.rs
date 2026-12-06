//! `Library`: the facade the Tauri shell talks to. Wires database, providers, images and events.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use chrono::{Local, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::activity::{ActivityLog, Actor, Change, EntryKind, NewEntry, reason};
use crate::auth::{AccountStatus, TokenStore};
use crate::backup::{self, BackupImportCheck, BackupInfo, BackupRun};
use crate::db::{Database, NewGameRecord, playtime_by_day, playtime_by_week};
use crate::error::{CoreError, Result};
use crate::events::{CoreEvent, EventBus};
use crate::images::{
    CoverJob, IGDB_CHECKED_KEY, Igdb, ImageCache, ImageKind, MetadataJob, SteamGridDb,
};
use crate::live::LiveData;
use crate::metadata::MetadataResolver;
use crate::model::{
    Achievements, ActionKind, BulkChange, CatalogHit, Category, CombinePlan, CompletionSettings,
    Game, GameActivity, GameNews, GameQuery, GameSession, GameUpdate, GroupBy, GroupMerge,
    GroupMergeMember, HLTB_SOURCE, HiddenFilter, IGDB_SOURCE, ImportExclusion, ImportedGame,
    KindFilter, LibraryView, ListField, MANUAL_SOURCE, METADATA_LINK_KEY, MetadataLink,
    NewManualGame, NewView, PlayAction, ScanSummary, SectionOrder, SetupState, StartPage,
    SyncTimes, TriState, ValueCount, ViewSection, ViewUiState, ViewUpdate, display_name_from_path,
    set_ignored_prefixes,
};
use crate::paths::DataPaths;
use crate::providers::{LibraryProvider, ProviderError, ProviderInfo, ProviderRegistry};
use crate::seed::is_fake_source;
use crate::settings::{Settings, SettingsStore};
use crate::tray::{self, TrayGames};
use questkeep_store_api::model::{AddGameOption, AddGameSection, AddGameTarget};

mod edit;
mod shortcuts;
mod tools;

pub use shortcuts::ShortcutResult;

/// A metadata source the user can put in order (settings).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MetadataSourceInfo {
    pub id: String,
    pub name: String,
}

/// A store account that was signed in and no longer is (an expired session), shown in the
/// sync panel until the user signs in again or dismisses it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AccountWarning {
    /// Provider id, e.g. `steam`.
    pub provider: String,
    /// Store name, e.g. `Steam`.
    pub name: String,
    /// The account's name when it was last signed in.
    pub display_name: Option<String>,
}

/// Static information about the running app, shown in settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppInfo {
    pub version: String,
    pub data_dir: String,
    pub logs_dir: String,
    pub portable: bool,
    /// True in debug builds; enables developer tools such as the fake-library seed.
    pub dev_tools: bool,
}

pub struct Library {
    paths: DataPaths,
    db: Arc<Database>,
    providers: ProviderRegistry,
    events: EventBus,
    images: ImageCache,
    settings: SettingsStore,
    /// Shared with the fetchers; `save_settings` keeps its API key current.
    artwork: SteamGridDb,
    /// Shared with the metadata fetcher; `save_settings` keeps its credentials current.
    igdb: Igdb,
    /// Shared with the metadata fetcher; `save_settings` keeps its priority current.
    resolver: MetadataResolver,
    /// Player counts, news and achievements for the game page.
    live: LiveData,
    /// Installs handed to a store, watched until they finish.
    installs: crate::installs::InstallWatches,
    /// The folders installed games are in, watched for installs done in the store clients.
    folders: crate::install_folders::InstallFolders,
    /// Whether a backup runs, and how to cancel it.
    backup_run: BackupRun,
    /// Running scans; the automatic backup waits for them.
    scans: ScanCount,
    /// Errors and warnings for the notification bell.
    notifications: crate::notifications::Notifications,
    /// Game scripts.
    scripts: crate::scripts::Scripts,
    /// Icons of the price comparison sites.
    site_icons: crate::images::SiteIcons,
    /// Favicons of tools' links.
    tool_sites: crate::images::SiteIcons,
    /// Who changed what (also attached to the database, where the recorder finds it).
    activity: Arc<ActivityLog>,
    /// Stores whose expired sign-in was noted in the activity log in this run.
    expired_noted: Mutex<std::collections::HashSet<String>>,
}

impl Library {
    /// Opens the library in `paths` (creating directories and the database as needed).
    /// `secrets` holds API keys from the settings (the system keyring in the app).
    pub fn open(
        paths: DataPaths,
        providers: ProviderRegistry,
        events: EventBus,
        secrets: Arc<dyn TokenStore>,
    ) -> Result<Self> {
        paths.ensure_dirs()?;
        // A restore chosen last time is swapped in before anything opens the files.
        match backup::apply_pending_restore(&paths) {
            Ok(true) => tracing::info!(
                target: "activity",
                source = "app",
                kind = "restore",
                "restored a backup"
            ),
            Ok(false) => {}
            Err(err) => tracing::error!(
                target: "activity",
                source = "app",
                kind = "restoreFailed",
                "could not restore the backup: {err}"
            ),
        }
        let db = Arc::new(Database::open(&paths.database_file())?);
        Ok(Self::with_database(paths, db, providers, events, secrets))
    }

    /// Builds a library around an existing database (tests use an in-memory one).
    pub fn with_database(
        paths: DataPaths,
        db: Arc<Database>,
        providers: ProviderRegistry,
        events: EventBus,
        secrets: Arc<dyn TokenStore>,
    ) -> Self {
        let settings =
            SettingsStore::new(paths.settings_file(), secrets, providers.secret_settings());
        let loaded = settings.load();
        let activity = Arc::new(ActivityLog::open_or_fresh(&paths.activity_file()));
        activity.set_settings(loaded.activity);
        activity.set_events(events.downgrade());
        db.attach_activity(activity.clone());
        note_restored_backup(&paths, &activity);
        // Sorting names follow the ignored prefixes and the rules of `sorting_name`; catch up if
        // either changed since the last start (only names that differ are written).
        let prefixes = loaded.sort_prefixes.active();
        set_ignored_prefixes(prefixes.clone());
        if let Err(err) = db.recompute_sorting_names(&prefixes) {
            tracing::warn!(%err, "could not recompute sorting names");
        }
        crate::auto_categories::watch(db.clone(), &events);
        let notifications =
            crate::notifications::Notifications::open(paths.notifications_file(), &events);
        notifications.watch(&events);
        let scripts = crate::scripts::Scripts::new(
            db.clone(),
            paths.clone(),
            ImageCache::new(paths.clone()),
            providers.clone(),
            notifications.clone(),
            events.clone(),
        );
        scripts.clean_up_files();
        let site_icons = crate::images::SiteIcons::new(&paths, events.clone());
        let tool_sites = crate::images::SiteIcons::in_folder(&paths, events.clone(), "tool-sites");
        let resolver = MetadataResolver::new(db.clone(), &providers, loaded.metadata_priority);
        if db.resolve_pending().unwrap_or(false) {
            let change = Change::new(Actor::app(), reason::RESOLVE_ALL);
            match db.record_batch(&change, None, || resolver.resolve_all()) {
                Ok(n) => tracing::info!(entries = n, "computed metadata from its sources"),
                Err(err) => tracing::error!(%err, "could not compute metadata"),
            }
        }
        Self {
            resolver,
            live: LiveData::new(providers.clone(), settings.clone(), paths.cache_dir()),
            installs: crate::installs::InstallWatches::default(),
            folders: crate::install_folders::InstallFolders::default(),
            images: ImageCache::new(paths.clone()),
            artwork: SteamGridDb::new(loaded.steamgriddb_api_key),
            igdb: Igdb::new(loaded.igdb_client_id, loaded.igdb_client_secret),
            settings,
            paths,
            db,
            providers,
            events,
            backup_run: BackupRun::default(),
            scans: ScanCount::default(),
            notifications,
            scripts,
            site_icons,
            tool_sites,
            activity,
            expired_noted: Mutex::default(),
        }
    }

    /// The activity log.
    pub fn activity(&self) -> &Arc<ActivityLog> {
        &self.activity
    }

    pub fn database(&self) -> &Arc<Database> {
        &self.db
    }

    /// The backups in the backup folder, newest first.
    pub fn backups(&self) -> Vec<BackupInfo> {
        backup::list_backups(&self.settings().backups.folder(&self.paths))
    }

    /// The folder backups go to.
    pub fn backup_folder(&self) -> PathBuf {
        self.settings().backups.folder(&self.paths)
    }

    /// Writes a backup now (blocking), reporting progress and the result as events. Fails when
    /// one is already running.
    pub fn run_backup(&self) -> Result<BackupInfo> {
        if !self.backup_run.start() {
            return Err(CoreError::Invalid("A backup is already running.".into()));
        }
        let settings = self.settings().backups;
        let events = &self.events;
        events.publish(CoreEvent::BackupProgress { done: 0, total: 0 });
        // At most one progress event per percent.
        let last = std::sync::atomic::AtomicU32::new(u32::MAX);
        let result = backup::create_backup(
            &self.db,
            Some(&self.activity),
            &self.paths,
            &settings.folder(&self.paths),
            settings.keep,
            self.backup_run.cancel_flag(),
            &|done, total| {
                let percent = done.saturating_mul(100) / total.max(1);
                if last.swap(percent, std::sync::atomic::Ordering::Relaxed) != percent {
                    events.publish(CoreEvent::BackupProgress { done, total });
                }
            },
        );
        self.backup_run.finish();
        match &result {
            Ok(info) => {
                tracing::info!(
                    target: "activity",
                    source = "app",
                    kind = "backup",
                    path = %info.path,
                    size = info.size,
                    "backup written"
                );
                events.publish(CoreEvent::BackupFinished {
                    backup: Some(info.clone()),
                    error: None,
                });
            }
            Err(err) => {
                tracing::warn!(target: "activity", source = "app", kind = "backupFailed", "backup failed: {err}");
                events.publish(CoreEvent::BackupFinished {
                    backup: None,
                    error: Some(err.to_string()),
                });
            }
        }
        result
    }

    /// Runs the automatic backup when it is due (see the backup settings), after a running sync
    /// finished (waiting at most [`SYNC_WAIT`]).
    pub fn backup_if_due(&self) -> Option<Result<BackupInfo>> {
        let settings = self.settings().backups;
        if !backup::is_due(&settings, &settings.folder(&self.paths), Utc::now()) {
            return None;
        }
        if !self.scans.wait_idle(SYNC_WAIT) {
            tracing::info!("the sync still runs; backing up anyway");
        }
        Some(self.run_backup())
    }

    pub fn backup_running(&self) -> bool {
        self.backup_run.is_running()
    }

    /// Stops a running backup; its partial archive is deleted.
    pub fn cancel_backup(&self) {
        self.backup_run.cancel();
    }

    /// Blocks until no backup runs.
    pub fn wait_for_backup(&self) {
        self.backup_run.wait();
    }

    /// Prepares restoring `path` at the next start, after backing up the current state. The
    /// caller restarts the app.
    pub fn restore_backup(&self, path: &Path) -> Result<()> {
        self.import_backup(path, true)
    }

    /// Checks a backup archive anywhere on disk before importing it, and tells whether the
    /// current library is empty (then nothing needs backing up first).
    pub fn check_backup_import(&self, path: &Path) -> Result<BackupImportCheck> {
        Ok(BackupImportCheck {
            backup: backup::inspect_backup(path)?,
            library_empty: self.db.count_games()? == 0,
        })
    }

    /// Prepares restoring the archive at `path` (anywhere on disk) at the next start, through
    /// the same staging as [`Self::restore_backup`]. With `back_up_first` the current state is
    /// backed up before anything is staged; a failed backup stops the import. The caller
    /// restarts the app.
    pub fn import_backup(&self, path: &Path, back_up_first: bool) -> Result<()> {
        backup::import_backup(path, &self.paths, &mut || {
            if back_up_first {
                self.run_backup().map(|_| ())
            } else {
                Ok(())
            }
        })?;
        tracing::info!(path = %path.display(), back_up_first, "backup staged for restore");
        Ok(())
    }

    pub fn events(&self) -> &EventBus {
        &self.events
    }

    pub fn paths(&self) -> &DataPaths {
        &self.paths
    }

    pub fn images(&self) -> &ImageCache {
        &self.images
    }

    pub fn providers(&self) -> &ProviderRegistry {
        &self.providers
    }

    pub fn app_info(&self) -> AppInfo {
        AppInfo {
            version: crate::app_version(),
            data_dir: self.paths.root().display().to_string(),
            logs_dir: self.paths.logs_dir().display().to_string(),
            portable: self.paths.is_portable(),
            dev_tools: cfg!(debug_assertions),
        }
    }

    /// The data or logs folder (`kind` is `"data"` or `"logs"`), for "open folder" buttons.
    /// Anything else is rejected, so the UI cannot ask to open arbitrary paths.
    pub fn app_folder(&self, kind: &str) -> Result<std::path::PathBuf> {
        match kind {
            "data" => Ok(self.paths.root().to_path_buf()),
            "logs" => Ok(self.paths.logs_dir()),
            other => Err(CoreError::Invalid(format!("Unknown folder '{other}'"))),
        }
    }

    /// A game's install directory, for opening it in the file manager.
    pub fn install_folder(&self, id: Uuid) -> Result<std::path::PathBuf> {
        self.db
            .get_entry(id)?
            .install_dir
            .map(std::path::PathBuf::from)
            .ok_or_else(|| CoreError::Invalid("The game's install folder is unknown".into()))
    }

    /// The game lists of the tray menu (recently played, favorites, the quick-launch strip's
    /// games). One query over installed games; the shell calls this on a background thread when
    /// the library or the settings changed.
    pub fn tray_games(&self) -> Result<TrayGames> {
        let games = self.db.list_games(&GameQuery {
            installed: TriState::Yes,
            kind: KindFilter::Both,
            ..GameQuery::default()
        })?;
        // Icons are shown from their absolute path; files that are gone count as missing, which
        // makes the shell queue a new icon job.
        let quick = self.settings().tray.quick_launch;
        // Covers come as their small tiles when those exist (older libraries are caught up in the
        // background, see `game_state`), else the full cover.
        Ok(tray::tray_games(&games, quick.as_deref())
            .map_images(|relative| {
                self.images
                    .resolve(&relative.to_string_lossy().replace('\\', "/"))
            })
            .map_covers(|id, cover| self.images.tile_path(id).unwrap_or(cover)))
    }

    /// Brings the games' derived data (cover tiles, ...) up to date, see `game_state`. Blocking and
    /// slow on the first start after an update: the shell runs it on a background thread.
    pub fn migrate_game_states(&self, notify: impl Fn()) -> Result<crate::game_state::Report> {
        crate::game_state::migrate(&self.db, &self.images, notify)
    }

    pub fn settings(&self) -> Settings {
        self.settings.load()
    }

    /// Posts a "now a plugin" bell entry, once, for each built-in store that moved to a plugin
    /// ([`MOVED_TO_PLUGINS`]) while the library still has its games and no store of that id is
    /// registered. Call after the plugins are loaded.
    pub fn notice_moved_stores(&self) {
        use crate::notifications::{NewNotification, NotificationAction, NotificationSource};
        let mut settings = self.settings.load();
        let mut posted = false;
        for &(store, plugin, name) in MOVED_TO_PLUGINS {
            if settings.moved_store_notices.iter().any(|s| s == store)
                || self.providers.get(store).is_some()
            {
                continue;
            }
            let count = match self.db.count_source_games(store) {
                Ok(0) => continue,
                Ok(n) => n,
                Err(err) => {
                    tracing::warn!(%err, store, "could not count the games of a moved store");
                    continue;
                }
            };
            self.notifications.post(
                NewNotification::info(
                    NotificationSource::Plugins,
                    format!("{name} is now a plugin"),
                    format!(
                        "Install the {name} plugin to keep syncing your games from {name} \
                         ({count}). They stay in your library and still start without it."
                    ),
                )
                .action(NotificationAction::InstallPlugin { id: plugin.into() }),
            );
            settings.moved_store_notices.push(store.into());
            posted = true;
        }
        if posted && let Err(err) = self.settings.save(&settings) {
            tracing::warn!(%err, "could not remember the moved-store notices");
        }
    }

    /// The settings file (for parts that read the settings on their own threads).
    pub fn settings_store(&self) -> &SettingsStore {
        &self.settings
    }

    /// The cached icons of the price comparison sites. Also starts fetching, in the background,
    /// those that are missing or due (`SiteIconsChanged` follows when they arrive).
    pub fn price_site_icons(&self) -> Vec<crate::images::SiteIcon> {
        self.site_icons.update(&self.settings().price_sites, false);
        self.site_icons.icons()
    }

    /// Fetches the icons of all price comparison sites again, in the background.
    pub fn refresh_price_site_icons(&self) {
        self.site_icons.update(&self.settings().price_sites, true);
    }

    /// Game scripts.
    pub fn scripts(&self) -> &crate::scripts::Scripts {
        &self.scripts
    }

    /// Errors and warnings for the notification bell.
    pub fn notifications(&self) -> &crate::notifications::Notifications {
        &self.notifications
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let before = self.settings.load().activity;
        self.settings.save(settings)?;
        self.activity.set_settings(settings.activity);
        if before != settings.activity {
            // Lower limits apply now.
            if let Err(err) = self.activity.prune() {
                tracing::warn!(%err, "could not prune the activity log");
            }
        }
        let prefixes = settings.sort_prefixes.active();
        if set_ignored_prefixes(prefixes.clone()) {
            let ids = self.db.recompute_sorting_names(&prefixes)?;
            if !ids.is_empty() {
                self.events.publish(CoreEvent::GamesChanged { ids });
            }
        }
        self.artwork
            .set_api_key(settings.steamgriddb_api_key.clone());
        self.igdb.set_credentials(
            settings.igdb_client_id.clone(),
            settings.igdb_client_secret.clone(),
        );
        // Icons of added sites are fetched, those of removed ones dropped.
        self.site_icons.update(&settings.price_sites, false);
        self.watch_install_folders();
        if self
            .resolver
            .set_priority(settings.metadata_priority.clone())
        {
            let change = Change::by_caller(reason::RESOLVE_ALL);
            self.db
                .record_batch(&change, None, || self.resolver.resolve_all())?;
            let ids = self.db.entry_ids()?;
            self.events.publish(CoreEvent::GamesChanged { ids });
        }
        Ok(())
    }

    /// Replaces the combined groups of one grouping field (they apply to every view grouped by
    /// it) and returns them all. Names are trimmed; nameless merges, members repeated within a
    /// field and merges left with no member are dropped.
    pub fn set_group_merges(
        &self,
        field: GroupBy,
        merges: Vec<GroupMerge>,
    ) -> Result<BTreeMap<String, Vec<GroupMerge>>> {
        let key = serde_json::to_value(field)?
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| CoreError::Invalid("unknown grouping".into()))?;
        let mut seen = std::collections::HashSet::new();
        let cleaned: Vec<GroupMerge> = merges
            .into_iter()
            .filter_map(|merge| {
                let name = merge.name.trim().to_string();
                let members: Vec<GroupMergeMember> = merge
                    .members
                    .into_iter()
                    .filter(|m| seen.insert(m.key.clone()))
                    .collect();
                (!name.is_empty() && !members.is_empty()).then_some(GroupMerge {
                    id: merge.id,
                    name,
                    members,
                })
            })
            .collect();
        let mut settings = self.settings.load();
        if cleaned.is_empty() {
            settings.group_merges.remove(&key);
        } else {
            settings.group_merges.insert(key, cleaned);
        }
        self.settings.save(&settings)?;
        Ok(settings.group_merges)
    }

    /// Computes shown metadata from its sources; handed to the metadata fetcher.
    pub fn resolver(&self) -> &MetadataResolver {
        &self.resolver
    }

    /// The IGDB client, to hand to the metadata fetcher.
    pub fn igdb(&self) -> &Igdb {
        &self.igdb
    }

    /// The SteamGridDB client, to hand to the image fetchers.
    pub fn artwork(&self) -> &SteamGridDb {
        &self.artwork
    }

    /// Converts stored relative image paths into absolute ones for the UI; drops missing files.
    fn resolve_images(&self, mut game: Game) -> Game {
        let resolve = |p: Option<String>| {
            p.as_deref()
                .and_then(|p| self.images.resolve(p))
                .map(|p| p.display().to_string())
        };
        game.cover_path = resolve(game.cover_path.take());
        game.icon_path = resolve(game.icon_path.take());
        game.background_path = resolve(game.background_path.take());
        game.logo_path = resolve(game.logo_path.take());
        game
    }

    pub fn list_games(&self, query: &GameQuery) -> Result<Vec<Game>> {
        Ok(self
            .db
            .list_games(query)?
            .into_iter()
            .map(|g| self.resolve_images(g))
            .collect())
    }

    /// The library entry holding this store game (its own row or a combined copy), hidden ones
    /// included.
    pub fn find_store_game(&self, source: &str, source_game_id: &str) -> Result<Option<Uuid>> {
        let query = GameQuery {
            sources: vec![source.to_string()],
            hidden: HiddenFilter::All,
            ..GameQuery::default()
        };
        let is_it = |s: &str, id: Option<&str>| s == source && id == Some(source_game_id);
        Ok(self
            .db
            .list_games(&query)?
            .into_iter()
            .find(|g| {
                is_it(&g.source, g.source_game_id.as_deref())
                    || g.copies
                        .iter()
                        .any(|c| is_it(&c.source, c.source_game_id.as_deref()))
            })
            .map(|g| g.id))
    }

    /// The start page: both shelves, playtime of the last 7 local days and installs per store.
    pub fn start_page(&self) -> Result<StartPage> {
        const SHELF_SIZE: u32 = 15;
        const DAYS: u32 = 7;
        let shelf = |games: Vec<crate::model::ShelfGame>| {
            games
                .into_iter()
                .map(|mut s| {
                    s.game = self.resolve_images(s.game);
                    s
                })
                .collect()
        };
        let today = Local::now().date_naive();
        let since = Utc::now() - chrono::Duration::days(i64::from(DAYS) + 1);
        Ok(StartPage {
            recently_played: shelf(self.db.recently_played(SHELF_SIZE)?),
            recently_added: shelf(self.db.recently_added(SHELF_SIZE)?),
            playtime: playtime_by_day(&self.db.sessions_since(since)?, today, &Local, DAYS),
            stores: {
                // The user's store order first; stores outside it keep "most owned first".
                let settings = self.settings();
                let mut stores = self.db.installed_by_store()?;
                stores.sort_by_key(|s| settings.store_rank(&s.source));
                stores
            },
        })
    }

    /// How many people play a game right now, if one of its stores can tell (game page).
    pub fn player_count(&self, id: Uuid) -> Result<Option<u32>> {
        Ok(self.live.player_count(&self.db.get_game(id)?))
    }

    /// A game's latest news from its stores (game page).
    pub fn game_news(&self, id: Uuid) -> Result<Option<GameNews>> {
        Ok(self.live.news(&self.db.get_game(id)?))
    }

    /// A game's trailers: from its stores, else IGDB's YouTube videos (game page).
    pub fn game_trailers(&self, id: Uuid) -> Result<Vec<questkeep_store_api::model::Trailer>> {
        let game = self.db.get_game(self.db.entry_of(id)?)?;
        Ok(self.live.trailers(&game, || {
            if !self.igdb.is_configured() {
                return Vec::new();
            }
            let name = game.lookup_name();
            let lookup = crate::images::IgdbLookup {
                name: &name,
                year: game.lookup_year(),
                id: game.linked_igdb_id(),
            };
            self.igdb.videos(&lookup).unwrap_or_else(|err| {
                tracing::info!(%err, game = %game.id, "no IGDB videos");
                Vec::new()
            })
        }))
    }

    /// The user's achievements in a game (game page).
    pub fn achievements(&self, id: Uuid) -> Result<Option<Achievements>> {
        Ok(self.live.achievements(&self.db.get_game(id)?))
    }

    /// A game's playtime per local week for the last 12 weeks and its sessions in them.
    pub fn game_activity(&self, id: Uuid) -> Result<GameActivity> {
        const WEEKS: u32 = 12;
        let today = Local::now().date_naive();
        let since = Utc::now() - chrono::Duration::weeks(i64::from(WEEKS) + 1);
        let entry = self.db.entry_of(id)?;
        let sessions = self.db.entry_sessions_since(entry, since)?;
        let weeks = playtime_by_week(&sessions, today, &Local, WEEKS);
        let first = weeks
            .first()
            .and_then(|w| {
                Local
                    .from_local_datetime(&w.start.and_time(chrono::NaiveTime::MIN))
                    .earliest()
            })
            .map(|t| t.with_timezone(&Utc));
        let count = sessions
            .iter()
            .filter(|s| first.is_none_or(|f| s.end >= f))
            .count();
        Ok(GameActivity {
            weeks,
            sessions: u32::try_from(count).unwrap_or(u32::MAX),
        })
    }

    /// The finished play sessions of a game (all its copies), newest first.
    pub fn game_sessions(&self, id: Uuid) -> Result<Vec<GameSession>> {
        self.db.entry_sessions(self.db.entry_of(id)?)
    }

    /// Adds a finished play session to a game (a session that was not recorded).
    pub fn add_game_session(
        &self,
        id: Uuid,
        started_at: chrono::DateTime<Utc>,
        duration_seconds: u64,
    ) -> Result<()> {
        let entry = self.db.entry_of(id)?;
        let name = self.db.get_entry(entry)?.name;
        let after = session_value(started_at, duration_seconds);
        self.db.record_explicit(
            &Change::by_caller(reason::SESSION_EDIT).kind(EntryKind::Sessions),
            || self.db.add_session(entry, started_at, duration_seconds),
            |_| vec![session_entry(entry, name, None, Some(after))],
        )?;
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![entry] });
        Ok(())
    }

    /// Changes when a play session started and how long it was credited.
    pub fn update_game_session(
        &self,
        session_id: i64,
        started_at: chrono::DateTime<Utc>,
        duration_seconds: u64,
    ) -> Result<()> {
        let before = self.db.finished_session_by_id(session_id)?;
        let game = self.db.record_explicit(
            &Change::by_caller(reason::SESSION_EDIT).kind(EntryKind::Sessions),
            || {
                self.db
                    .update_session(session_id, started_at, duration_seconds)
            },
            |game| {
                let old = before
                    .as_ref()
                    .map(|(_, s)| session_value(s.started_at, s.duration_seconds));
                let new = session_value(started_at, duration_seconds);
                if old.as_ref() == Some(&new) {
                    return Vec::new();
                }
                let (entry, name) = self.entry_name(*game);
                vec![session_entry(entry, name, old, Some(new))]
            },
        )?;
        self.events.publish(CoreEvent::GamesChanged {
            ids: vec![self.db.entry_of(game)?],
        });
        Ok(())
    }

    /// Deletes a play session; its time leaves the game's playtime.
    pub fn delete_game_session(&self, session_id: i64) -> Result<()> {
        let before = self.db.finished_session_by_id(session_id)?;
        let game = self.db.record_explicit(
            &Change::by_caller(reason::SESSION_EDIT).kind(EntryKind::Sessions),
            || self.db.delete_session(session_id),
            |game| {
                let old = before
                    .as_ref()
                    .map(|(_, s)| session_value(s.started_at, s.duration_seconds));
                let (entry, name) = self.entry_name(*game);
                vec![session_entry(entry, name, old, None)]
            },
        )?;
        self.events.publish(CoreEvent::GamesChanged {
            ids: vec![self.db.entry_of(game)?],
        });
        Ok(())
    }

    /// The entry a game row belongs to and its name (for entries written by hand).
    fn entry_name(&self, game: Uuid) -> (Uuid, String) {
        let entry = self.db.entry_of(game).unwrap_or(game);
        let name = self.db.get_entry(entry).map(|g| g.name).unwrap_or_default();
        (entry, name)
    }

    /// The start page (`"home"`) or view id that was open last.
    pub fn last_page(&self) -> Result<Option<String>> {
        self.db.last_page()
    }

    pub fn set_last_page(&self, page: &str) -> Result<()> {
        self.db.set_last_page(page)
    }

    /// What each view remembers between restarts (panel, selection, collapsed groups).
    pub fn view_ui_states(&self) -> Result<BTreeMap<String, ViewUiState>> {
        self.db.view_ui_states()
    }

    pub fn set_view_ui_state(&self, id: &str, state: &ViewUiState) -> Result<()> {
        self.db.set_view_ui_state(id, state)
    }

    /// Whether the first-run setup or the "no IGDB key" hint should show. The hint waits until
    /// the setup ended.
    pub fn setup_state(&self) -> Result<SetupState> {
        let show_setup = self.db.setup_pending()?;
        let settings = self.settings();
        let has_igdb = settings
            .igdb_client_id
            .is_some_and(|v| !v.trim().is_empty())
            && settings
                .igdb_client_secret
                .is_some_and(|v| !v.trim().is_empty());
        Ok(SetupState {
            show_setup,
            show_igdb_hint: !show_setup && !has_igdb && !self.db.igdb_hint_dismissed()?,
        })
    }

    /// Ends the first-run setup (finished, skipped or the window closed).
    pub fn finish_setup(&self) -> Result<()> {
        self.db.finish_setup()
    }

    pub fn dismiss_igdb_hint(&self) -> Result<()> {
        self.db.dismiss_igdb_hint()
    }

    /// Checks IGDB (Twitch) credentials without saving them.
    pub fn test_igdb_credentials(&self, client_id: &str, client_secret: &str) -> Result<()> {
        self.igdb.test_credentials(client_id, client_secret)
    }

    /// How many games each query matches, in order (the sidebar's view counts).
    pub fn count_games(&self, queries: &[GameQuery]) -> Result<Vec<u64>> {
        queries.iter().map(|q| self.db.count_matching(q)).collect()
    }

    pub fn list_views(&self) -> Result<Vec<ViewSection>> {
        self.db.list_views()
    }

    pub fn create_view(&self, view: &NewView) -> Result<LibraryView> {
        self.db.create_view(view)
    }

    pub fn update_view(&self, id: &str, update: &ViewUpdate) -> Result<LibraryView> {
        self.db.update_view(id, update)
    }

    pub fn duplicate_view(&self, id: &str) -> Result<LibraryView> {
        self.db.duplicate_view(id)
    }

    pub fn delete_view(&self, id: &str) -> Result<()> {
        self.db.delete_view(id)
    }

    pub fn create_view_section(&self, name: &str) -> Result<ViewSection> {
        self.db.create_section(name)
    }

    pub fn rename_view_section(&self, id: &str, name: &str) -> Result<()> {
        self.db.rename_section(id, name)
    }

    pub fn delete_view_section(&self, id: &str) -> Result<()> {
        self.db.delete_section(id)
    }

    pub fn arrange_views(&self, order: &[SectionOrder]) -> Result<()> {
        self.db.arrange_views(order)
    }

    /// When each store, and the last "sync all", finished syncing.
    pub fn sync_times(&self) -> Result<SyncTimes> {
        self.db.sync_times()
    }

    pub fn list_categories(&self) -> Result<Vec<Category>> {
        self.db.list_categories()
    }

    /// Creates a category (or returns the one with that name already).
    pub fn create_category(&self, name: &str) -> Result<Category> {
        let known: Vec<String> = self
            .db
            .list_categories()?
            .into_iter()
            .map(|c| c.id)
            .collect();
        let category = self.db.record_explicit(
            &Change::by_caller(reason::CATEGORY_CREATE),
            || self.db.create_category(name),
            |c| {
                if known.contains(&c.id) {
                    return Vec::new();
                }
                vec![library_note(serde_json::json!({ "name": c.name }))]
            },
        )?;
        self.events.publish(CoreEvent::CategoriesChanged);
        Ok(category)
    }

    pub fn rename_category(&self, id: &str, name: &str) -> Result<Category> {
        let old = self.db.category(id)?.name;
        let category = self.db.record_explicit(
            &Change::by_caller(reason::CATEGORY_RENAME),
            || self.db.rename_category(id, name),
            |c| {
                if c.name == old {
                    return Vec::new();
                }
                let mut note = library_note(serde_json::json!({ "name": old, "to": c.name }));
                note.changes = vec![crate::activity::FieldChange::value(
                    "categoryName",
                    Some(serde_json::json!(old)),
                    Some(serde_json::json!(c.name)),
                )];
                vec![note]
            },
        )?;
        self.events.publish(CoreEvent::CategoriesChanged);
        Ok(category)
    }

    /// Deletes a category; the games that had it are recorded with it taken off.
    pub fn delete_category(&self, id: &str) -> Result<()> {
        let name = self.db.category(id)?.name;
        self.db.record_batch(
            &Change::by_caller(reason::CATEGORY_DELETE)
                .kind(EntryKind::Categories)
                .args(serde_json::json!({ "name": name })),
            Some(library_note(serde_json::json!({ "name": name }))),
            || self.db.delete_category(id),
        )?;
        self.events.publish(CoreEvent::CategoriesChanged);
        Ok(())
    }

    /// Puts the categories in this order (the rest follow in their old order).
    pub fn reorder_categories(&self, ids: &[String]) -> Result<()> {
        self.db.reorder_categories(ids)?;
        self.events.publish(CoreEvent::CategoriesChanged);
        Ok(())
    }

    /// Merges `from` into `into` (games and store categories) and returns `into`.
    pub fn merge_categories(&self, from: &str, into: &str) -> Result<Category> {
        let args = serde_json::json!({
            "name": self.db.category(from)?.name,
            "to": self.db.category(into)?.name,
        });
        let changed = self.db.record_batch(
            &Change::by_caller(reason::CATEGORY_MERGE)
                .kind(EntryKind::Categories)
                .args(args.clone()),
            Some(library_note(args)),
            || self.db.merge_categories(from, into),
        )?;
        self.categories_changed(changed);
        self.db.category(into)
    }

    /// Gives a store category merged into `id` its own category again and returns that one.
    pub fn separate_category_source(&self, id: &str, source: &str, name: &str) -> Result<Category> {
        let args = serde_json::json!({
            "name": self.db.category(id)?.name,
            "store": source,
            "to": name,
        });
        let (target, changed) = self.db.record_batch(
            &Change::by_caller(reason::CATEGORY_SEPARATE)
                .kind(EntryKind::Categories)
                .args(args.clone()),
            Some(library_note(args)),
            || self.db.separate_category_source(id, source, name),
        )?;
        self.categories_changed(changed);
        self.db.category(&target)
    }

    /// Sets or clears a category's filter (an auto category); the games matching it get the
    /// category right away, later ones as they are added or change.
    pub fn set_category_filter(&self, id: &str, filter: Option<&GameQuery>) -> Result<Category> {
        let args = serde_json::json!({
            "name": self.db.category(id)?.name,
            "filter": filter.is_some(),
        });
        let changed = self.db.record_batch(
            &Change::by_caller(reason::CATEGORY_FILTER)
                .kind(EntryKind::Categories)
                .args(args.clone()),
            Some(library_note(args)),
            || {
                self.db.set_category_filter(id, filter)?;
                if filter.is_some() {
                    self.db.apply_auto_categories(None)
                } else {
                    Ok(Vec::new())
                }
            },
        )?;
        self.categories_changed(changed);
        self.db.category(id)
    }

    /// Whether games keep an auto category after they stop matching its filter. Turned off,
    /// the games it gave that no longer match lose it right away.
    pub fn set_category_auto_keep(&self, id: &str, keep: bool) -> Result<Category> {
        let args = serde_json::json!({
            "name": self.db.category(id)?.name,
            "keep": keep,
        });
        let changed = self.db.record_batch(
            &Change::by_caller(reason::CATEGORY_FILTER)
                .kind(EntryKind::Categories)
                .args(args.clone()),
            Some(library_note(args)),
            || {
                self.db.set_category_auto_keep(id, keep)?;
                self.db.apply_auto_categories(None)
            },
        )?;
        self.categories_changed(changed);
        self.db.category(id)
    }

    fn categories_changed(&self, games: Vec<Uuid>) {
        self.events.publish(CoreEvent::CategoriesChanged);
        if !games.is_empty() {
            self.events.publish(CoreEvent::GamesChanged { ids: games });
        }
    }

    /// Gives a game exactly these categories.
    pub fn set_game_categories(&self, id: Uuid, category_ids: &[String]) -> Result<Game> {
        self.db.record(
            &Change::by_caller(reason::SET_CATEGORIES).kind(EntryKind::Categories),
            &[id],
            || self.db.set_game_categories(id, category_ids),
        )?;
        self.events.publish(CoreEvent::CategoriesChanged);
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![id] });
        self.get_game(id)
    }

    /// Ids of the providers whose store launcher is installed on this PC, in registry order.
    pub fn launchers(&self) -> Vec<String> {
        self.launcher_infos()
            .into_iter()
            .map(|info| info.id)
            .collect()
    }

    /// The stores whose own launcher is installed, with their names and logos (the tray lists
    /// them). Cheap file and registry checks per store.
    pub fn launcher_infos(&self) -> Vec<ProviderInfo> {
        self.provider_infos()
            .into_iter()
            .filter(|info| {
                self.providers
                    .get(&info.id)
                    .is_some_and(|p| p.launcher().is_some())
            })
            .collect()
    }

    /// Starts a store's own launcher.
    pub fn open_launcher(&self, provider_id: &str) -> Result<()> {
        let provider = self
            .providers
            .get(provider_id)
            .ok_or_else(|| CoreError::UnknownProvider(provider_id.to_string()))?;
        let action = provider.launcher().ok_or_else(|| {
            CoreError::Invalid(format!("{} isn't installed on this PC.", provider.name()))
        })?;
        run_store_action(&action)
            .map_err(|err| CoreError::Launch(format!("Could not open {}: {err}", provider.name())))
    }

    /// The library entry of a game (the entry a combined copy belongs to), with all its copies.
    pub fn get_game(&self, id: Uuid) -> Result<Game> {
        Ok(self.resolve_images(self.db.get_entry(id)?))
    }

    /// The copy of an entry to play: `copy` when given (it must belong to the entry), else the
    /// first installed copy in the entry's play order, else its first copy.
    pub fn play_target(&self, id: Uuid, copy: Option<Uuid>) -> Result<Game> {
        let entry = self.db.get_entry(id)?;
        let chosen = match copy {
            Some(copy) => {
                entry
                    .copies
                    .iter()
                    .find(|c| c.id == copy)
                    .ok_or_else(|| {
                        CoreError::Invalid(format!(
                            "That store's copy isn't part of '{}'.",
                            entry.name
                        ))
                    })?
                    .id
            }
            None => entry
                .copies
                .iter()
                .find(|c| c.installed)
                .or(entry.copies.first())
                .map_or(entry.id, |c| c.id),
        };
        self.db.get_game(chosen)
    }

    /// Checks that `copy` is one of the copies of `id`'s entry.
    fn copy_of(&self, id: Uuid, copy: Uuid) -> Result<Uuid> {
        Ok(self.play_target(id, Some(copy))?.id)
    }

    /// The values of a list field with how many games have each (for filter value lists).
    pub fn list_values(&self, field: ListField) -> Result<Vec<ValueCount>> {
        self.db.list_values(field)
    }

    /// The metadata sources the user can order: every store, IGDB and HowLongToBeat.
    pub fn metadata_sources(&self) -> Vec<MetadataSourceInfo> {
        self.resolver
            .sources()
            .iter()
            .map(|id| MetadataSourceInfo {
                id: id.clone(),
                name: match id.as_str() {
                    IGDB_SOURCE => "IGDB".to_string(),
                    HLTB_SOURCE => "HowLongToBeat".to_string(),
                    store => self
                        .providers
                        .get(store)
                        .map(|p| p.name().to_string())
                        .unwrap_or_else(|| store.to_string()),
                },
            })
            .collect()
    }

    pub fn completion_settings(&self) -> Result<CompletionSettings> {
        self.db.completion_settings()
    }

    /// Replaces the completion status list and rules (see
    /// [`Database::set_completion_settings`]).
    pub fn set_completion_settings(
        &self,
        settings: &CompletionSettings,
        replacements: &BTreeMap<String, Option<String>>,
    ) -> Result<CompletionSettings> {
        let saved = self.db.record_batch(
            &Change::by_caller(reason::COMPLETION_SETTINGS).kind(EntryKind::Status),
            None,
            || self.db.set_completion_settings(settings, replacements),
        )?;
        let ids = self.db.entry_ids()?;
        self.events.publish(CoreEvent::GamesChanged { ids });
        Ok(saved)
    }

    /// Sets the completion status of games (`None` clears it).
    pub fn set_completion_status(&self, ids: &[Uuid], status: Option<&str>) -> Result<()> {
        self.db.record_group(
            &Change::by_caller(reason::COMPLETION_STATUS).kind(EntryKind::Status),
            ids,
            || self.db.set_completion_status(ids, status),
        )?;
        let entries = ids
            .iter()
            .filter_map(|id| self.db.entry_of(*id).ok())
            .collect();
        self.events
            .publish(CoreEvent::GamesChanged { ids: entries });
        Ok(())
    }

    /// Combines other entries into `into`'s entry (one game owned in several stores) and
    /// returns the combined entry.
    pub fn combine_games(&self, into: Uuid, others: &[Uuid]) -> Result<Game> {
        let mut ids = vec![into];
        ids.extend_from_slice(others);
        let combined = self.db.record(
            &Change::by_caller(reason::COMBINE).kind(EntryKind::Combine),
            &ids,
            || {
                let combined = self.db.combine_games(into, others)?;
                self.resolver.resolve(combined.entry)?;
                Ok(combined)
            },
        )?;
        for id in &combined.absorbed {
            self.events.publish(CoreEvent::GameRemoved { id: *id });
        }
        self.events.publish(CoreEvent::GamesChanged {
            ids: vec![combined.entry],
        });
        self.events.publish(CoreEvent::CategoriesChanged);
        self.get_game(combined.entry)
    }

    /// Combines several entries keeping what the combine screen chose, and returns the result.
    pub fn combine_with_plan(&self, plan: &CombinePlan) -> Result<Game> {
        let parse = |id: &str| {
            Uuid::parse_str(id)
                .map_err(|_| CoreError::Invalid("That game no longer exists.".into()))
        };
        // The chosen edited details, with the own links of the entries whose links stay.
        let mut edits = self.db.user_edits(parse(&plan.details_from)?)?;
        let mut links: Vec<crate::model::GameLink> = Vec::new();
        for id in &plan.links_from {
            for link in self.db.user_edits(parse(id)?)?.meta.links {
                if !links.iter().any(|l| l.url == link.url) {
                    links.push(link);
                }
            }
        }
        edits.meta.links = links;
        let images = (plan.images_from != plan.base)
            .then(|| self.db.get_game(parse(&plan.images_from)?))
            .transpose()?;

        let mut ids = vec![parse(&plan.base)?];
        for id in &plan.entries {
            ids.push(parse(id)?);
        }
        let combined = self.db.record(
            &Change::by_caller(reason::COMBINE).kind(EntryKind::Combine),
            &ids,
            || self.combine_planned(plan, &edits, images),
        )?;
        let entry = combined.entry;
        for id in &combined.absorbed {
            self.events.publish(CoreEvent::GameRemoved { id: *id });
        }
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![entry] });
        self.events.publish(CoreEvent::CategoriesChanged);
        self.get_game(entry)
    }

    /// The writing part of [`Self::combine_with_plan`].
    fn combine_planned(
        &self,
        plan: &CombinePlan,
        edits: &crate::model::UserEdits,
        images: Option<Game>,
    ) -> Result<crate::db::Combined> {
        let combined = self.db.combine_with_plan(plan, edits)?;
        let entry = combined.entry;
        // The chosen game's images become the entry's own, picked by the user so fetchers keep them.
        if let Some(source) = images {
            for (kind, path) in [
                (ImageKind::Cover, source.cover_path.as_deref()),
                (ImageKind::Background, source.background_path.as_deref()),
                (ImageKind::Logo, source.logo_path.as_deref()),
                (ImageKind::Icon, source.icon_path.as_deref()),
            ] {
                let Some(file) = path.and_then(|p| self.images.resolve(p)) else {
                    continue;
                };
                let copied = self
                    .images
                    .import_image(kind, entry, &file)
                    .and_then(|relative| {
                        match kind {
                            ImageKind::Cover => self.db.set_cover_path(entry, Some(&relative))?,
                            ImageKind::Background => {
                                self.db.set_background_path(entry, Some(&relative))?
                            }
                            ImageKind::Logo => self.db.set_logo_path(entry, Some(&relative))?,
                            ImageKind::Icon => self.db.set_icon_path(entry, Some(&relative))?,
                        }
                        self.db.set_extra_value(
                            entry,
                            crate::images::user_image_key(kind),
                            Some(serde_json::Value::Bool(true)),
                        )
                    });
                if let Err(err) = copied {
                    tracing::warn!(%err, %entry, "could not take over an image when combining");
                }
            }
        }
        self.resolver.resolve(entry)?;
        Ok(combined)
    }

    /// Takes a store's copy out of its entry again and returns the remaining entry.
    pub fn separate_copy(&self, copy: Uuid) -> Result<Game> {
        let entry = self.db.record(
            &Change::by_caller(reason::SEPARATE).kind(EntryKind::Combine),
            &[copy],
            || {
                let entry = self.db.separate_copy(copy)?;
                self.resolver.resolve(entry)?;
                self.resolver.resolve(copy)?;
                Ok(entry)
            },
        )?;
        self.events.publish(CoreEvent::GamesChanged {
            ids: vec![entry, copy],
        });
        self.events.publish(CoreEvent::CategoriesChanged);
        self.get_game(entry)
    }

    /// Makes a copy the one Play starts (when installed) and returns its entry.
    pub fn prefer_copy(&self, copy: Uuid) -> Result<Game> {
        let entry = self.db.record(
            &Change::by_caller(reason::PREFER_COPY).kind(EntryKind::Combine),
            &[copy],
            || self.db.prefer_copy(copy),
        )?;
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![entry] });
        self.get_game(entry)
    }

    /// Groups of entries that look like the same game in different stores.
    pub fn find_duplicates(&self) -> Result<Vec<Vec<Game>>> {
        Ok(self
            .db
            .find_duplicates()?
            .into_iter()
            .map(|group| group.into_iter().map(|g| self.resolve_images(g)).collect())
            .collect())
    }

    /// Remembers that these entries are different games.
    pub fn dismiss_duplicates(&self, ids: &[Uuid]) -> Result<()> {
        self.db.dismiss_duplicates(ids)
    }

    pub fn add_manual_game(&self, input: &NewManualGame) -> Result<Game> {
        let executable = input.executable.trim();
        if executable.is_empty() {
            return Err(CoreError::Invalid("Choose an executable to add.".into()));
        }
        let exe_path = Path::new(executable);
        if !exe_path.is_file() {
            return Err(CoreError::Invalid(format!(
                "The file '{executable}' does not exist."
            )));
        }
        let name = input
            .name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| display_name_from_path(executable));
        let non_empty = |s: &Option<String>| {
            s.as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
        };
        let action = PlayAction {
            args: non_empty(&input.args),
            working_dir: non_empty(&input.working_dir),
            ..PlayAction::file(executable)
        };
        let record = NewGameRecord {
            name,
            source: MANUAL_SOURCE.into(),
            source_game_id: None,
            install_dir: exe_path.parent().map(|p| p.display().to_string()),
            play_action: Some(action),
            cover_path: None,
        };
        let game = self.db.record_new(
            &Change::by_caller(reason::ADD_MANUAL).kind(EntryKind::Added),
            &[],
            || {
                let game = self.db.insert_game(&record, Utc::now())?;
                if let Some(cover) = non_empty(&input.cover_image) {
                    // A bad cover must not lose the game the user just added; report and continue.
                    match self
                        .images
                        .import_image(ImageKind::Cover, game.id, Path::new(&cover))
                    {
                        Ok(rel) => self.db.set_cover_path(game.id, Some(&rel))?,
                        Err(err) => tracing::warn!(%err, "could not import cover image"),
                    }
                }
                Ok(game)
            },
            |game| vec![game.id],
        )?;
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![game.id] });
        self.shortcuts_after_installs(&[game.id], &[]);
        self.get_game(game.id)
    }

    pub fn update_game(&self, id: Uuid, update: &GameUpdate) -> Result<Game> {
        self.db.record(
            &Change::by_caller(reason::EDIT).kind(EntryKind::Edit),
            &[id],
            || self.db.update_game(id, update),
        )?;
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![id] });
        self.get_game(id)
    }

    /// Replaces the cover with a user-picked image, or clears it with `None`.
    pub fn set_cover(&self, id: Uuid, image: Option<&Path>) -> Result<Game> {
        self.db.get_game(id)?;
        self.db.record(
            &Change::by_caller(reason::EDIT).kind(EntryKind::Images),
            &[id],
            || {
                let relative = match image {
                    Some(path) => Some(self.images.import_image(ImageKind::Cover, id, path)?),
                    None => {
                        self.images.remove_image(ImageKind::Cover, id)?;
                        None
                    }
                };
                self.db.set_cover_path(id, relative.as_deref())?;
                // An icon cropped from the old cover is made again from the new one.
                let game = self.db.get_game(id)?;
                if let Err(err) = crate::images::drop_cover_icon(&self.db, &self.images, &game) {
                    tracing::warn!(%err, %id, "could not drop the icon made from the old cover");
                }
                Ok(())
            },
        )?;
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![id] });
        self.get_game(id)
    }

    /// Changes several entries at once (multi-select), all or nothing.
    pub fn bulk_change(&self, ids: &[Uuid], change: &BulkChange) -> Result<()> {
        self.db
            .record_group(&Change::by_caller(reason::BULK_CHANGE), ids, || {
                self.db.bulk_change(ids, change)
            })?;
        if !change.add_categories.is_empty() || !change.remove_categories.is_empty() {
            self.events.publish(CoreEvent::CategoriesChanged);
        }
        self.events
            .publish(CoreEvent::GamesChanged { ids: ids.to_vec() });
        Ok(())
    }

    /// Removes several entries with all their copies, all or nothing. With `exclude`, their store
    /// copies are put on the import exclusion list so syncs do not bring them back.
    pub fn remove_games(&self, ids: &[Uuid], exclude: bool) -> Result<()> {
        let mut change = Change::by_caller(reason::REMOVE).kind(EntryKind::Removed);
        if exclude {
            change = change.args(serde_json::json!({ "excluded": true }));
        }
        let copies = self.db.record_group(&change, ids, || {
            self.db.delete_games(ids, exclude, Utc::now())
        })?;
        self.remove_shortcuts(ids, false);
        for id in ids.iter().chain(&copies) {
            if let Err(err) = self.images.remove_all(*id) {
                tracing::warn!(%err, %id, "could not delete cached images");
            }
        }
        for id in ids {
            self.events.publish(CoreEvent::GameRemoved { id: *id });
        }
        Ok(())
    }

    pub fn remove_game(&self, id: Uuid, exclude: bool) -> Result<()> {
        self.remove_games(&[id], exclude)
    }

    /// The store games that syncs skip because the user removed them.
    pub fn import_exclusions(&self) -> Result<Vec<ImportExclusion>> {
        self.db.list_import_exclusions()
    }

    /// Takes a game off the import exclusion list; the next sync of its store imports it again.
    pub fn remove_import_exclusion(&self, source: &str, source_game_id: &str) -> Result<()> {
        let removed = self.db.record_explicit(
            &Change::by_caller(reason::IMPORT_AGAIN),
            || self.db.remove_import_exclusion(source, source_game_id),
            |removed| {
                removed
                    .iter()
                    .map(|e| NewEntry {
                        game_id: None,
                        game_name: e.name.clone(),
                        kind: EntryKind::Other,
                        changes: Vec::new(),
                        args: Some(serde_json::json!({ "source": e.source, "name": e.name })),
                    })
                    .collect()
            },
        )?;
        if removed.is_none() {
            tracing::debug!(source, source_game_id, "no import exclusion to remove");
        }
        Ok(())
    }

    /// Every store's info, in the user's store order.
    pub fn provider_infos(&self) -> Vec<ProviderInfo> {
        let settings = self.settings();
        let mut infos = self
            .providers
            .infos(|id| settings.provider_config(id).clone());
        infos.sort_by_key(|p| settings.store_rank(&p.id));
        infos
    }

    fn account_provider(
        &self,
        provider_id: &str,
    ) -> Result<Arc<dyn crate::providers::LibraryProvider>> {
        let provider = self
            .providers
            .get(provider_id)
            .ok_or_else(|| CoreError::UnknownProvider(provider_id.to_string()))?;
        if provider.account().is_none() {
            return Err(CoreError::Invalid(format!(
                "{} has no account sign-in.",
                provider.name()
            )));
        }
        Ok(provider)
    }

    /// Sign-in state of every store that supports an account.
    pub fn account_statuses(&self) -> Vec<AccountStatus> {
        self.providers
            .iter()
            .filter_map(|p| p.account().map(|a| a.status()))
            .collect()
    }

    /// Accounts that were signed in and no longer are, unless dismissed. Also remembers the
    /// accounts signed in now (which ends a dismissal: a later expiry warns again).
    pub fn account_warnings(&self) -> Result<Vec<AccountWarning>> {
        let mut warnings = Vec::new();
        for status in self.account_statuses() {
            let known = self.db.known_account(&status.provider)?;
            if status.signed_in {
                self.expired_noted
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&status.provider);
                let now = crate::db::KnownAccount {
                    display_name: status.display_name.clone(),
                    dismissed: false,
                };
                if known.as_ref() != Some(&now) {
                    self.db.set_known_account(&status.provider, &now)?;
                }
            } else if let Some(known) = known.filter(|k| !k.dismissed) {
                let first = self
                    .expired_noted
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(status.provider.clone());
                if first {
                    let source = match self
                        .providers
                        .get(&status.provider)
                        .and_then(|p| p.plugin_id().map(str::to_string))
                    {
                        Some(plugin) => format!("plugin:{plugin}"),
                        None => format!("store:{}", status.provider),
                    };
                    tracing::warn!(
                        target: "activity",
                        source = source.as_str(),
                        kind = "signInExpired",
                        store = status.provider.as_str(),
                        "the sign-in to {} expired",
                        status.name
                    );
                }
                warnings.push(AccountWarning {
                    provider: status.provider,
                    name: status.name,
                    display_name: known.display_name,
                });
            }
        }
        Ok(warnings)
    }

    /// Hides the warning about a signed-out account until it was signed in again.
    pub fn dismiss_account_warning(&self, provider_id: &str) -> Result<()> {
        let mut known = self.db.known_account(provider_id)?.unwrap_or_default();
        known.dismissed = true;
        self.db.set_known_account(provider_id, &known)
    }

    /// The page the in-app login window opens for a provider, and how that window behaves.
    pub fn login(&self, provider_id: &str) -> Result<(String, crate::auth::LoginWindow)> {
        let provider = self.account_provider(provider_id)?;
        let account = provider.account().ok_or_else(|| {
            CoreError::Invalid(format!("{} has no account sign-in.", provider.name()))
        })?;
        Ok((account.login_url(), account.login_window()))
    }

    /// Completes a sign-in with a code (or, for GOG, the redirect URL) captured by the login
    /// window or pasted by the user, then scans the provider so owned games show up. A failing
    /// scan is logged, not an error: the account is connected either way.
    pub fn sign_in_with_code(&self, provider_id: &str, input: &str) -> Result<AccountStatus> {
        let provider = self.account_provider(provider_id)?;
        let Some(account) = provider.account() else {
            return Err(CoreError::UnknownProvider(provider_id.to_string()));
        };
        account.sign_in_with_code(input)?;
        // Metadata that needs the account was skipped or marked "none" while signed out.
        if let Err(err) = self.db.reset_metadata_checked(provider.id()) {
            tracing::warn!(%err, "could not reset metadata markers");
        }
        if let Err(err) = self.sync(provider_id, SyncTrigger::SignIn) {
            tracing::warn!(provider = provider_id, %err, "scan after sign-in failed");
        }
        Ok(account.status())
    }

    /// Forgets a provider's tokens. Games stay in the library; owned-only games are simply no
    /// longer refreshed by scans.
    pub fn sign_out(&self, provider_id: &str) -> Result<AccountStatus> {
        let provider = self.account_provider(provider_id)?;
        let Some(account) = provider.account() else {
            return Err(CoreError::UnknownProvider(provider_id.to_string()));
        };
        account.sign_out()?;
        // Signed out on purpose: no warning about it.
        if let Err(err) = self.db.forget_known_account(provider_id) {
            tracing::warn!(%err, "could not forget the account");
        }
        Ok(account.status())
    }

    /// Gives a store the library's categories of its games (Steam collections, GOG Galaxy tags),
    /// unless its client is running: then nothing is written and the outcome says so.
    pub fn write_store_categories(
        &self,
        provider_id: &str,
    ) -> Result<crate::category_write_back::CategoryWriteOutcome> {
        let provider = self
            .providers
            .get(provider_id)
            .ok_or_else(|| CoreError::UnknownProvider(provider_id.to_string()))?;
        let settings = self.settings();
        let config = settings.provider_config(provider_id);
        provider.configure(config);
        let outcome = crate::category_write_back::write_store(
            &self.db,
            provider.as_ref(),
            config,
            &crate::launcher::SystemProbe::new(),
        )?;
        tracing::info!(
            target: "activity",
            source = format!("store:{provider_id}").as_str(),
            kind = "categoriesWritten",
            store = provider_id,
            outcome = ?outcome,
            "categories written to the store"
        );
        Ok(outcome)
    }

    /// Runs a provider's installed-games scan, plus its owned-games scan when supported and
    /// configured, and merges the result into the library. Fails only when nothing could be
    /// scanned. Announced as `ScanStarted`, then `LibraryScanned` or `ScanFailed`, so the UI can
    /// show one sync status for all scans.
    pub fn scan(&self, provider_id: &str) -> Result<ScanSummary> {
        self.sync(provider_id, SyncTrigger::Manual)
    }

    /// [`Self::scan`], marked as started by Questkeep itself when `background` (no result
    /// message in the UI).
    pub fn scan_as(&self, provider_id: &str, background: bool) -> Result<ScanSummary> {
        let trigger = if background {
            SyncTrigger::Auto
        } else {
            SyncTrigger::Manual
        };
        self.sync(provider_id, trigger)
    }

    /// [`Self::scan`], saying what started it (the activity log tells syncs apart by it).
    pub fn sync(&self, provider_id: &str, trigger: SyncTrigger) -> Result<ScanSummary> {
        let background = trigger.is_background();
        let _running = self.scans.enter();
        self.events.publish(CoreEvent::ScanStarted {
            provider: provider_id.to_string(),
            background,
        });
        let started = std::time::Instant::now();
        let result = self.scan_provider(provider_id, trigger);
        let source = match self
            .providers
            .get(provider_id)
            .and_then(|p| p.plugin_id().map(str::to_string))
        {
            Some(plugin) => format!("plugin:{plugin}"),
            None => format!("store:{provider_id}"),
        };
        match &result {
            Ok(summary) => {
                tracing::info!(
                    target: "activity",
                    source = source.as_str(),
                    kind = "sync",
                    store = provider_id,
                    trigger = trigger.as_str(),
                    added = summary.added,
                    updated = summary.updated,
                    uninstalled = summary.uninstalled,
                    ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
                    "synced"
                );
                self.watch_install_folders();
            }
            Err(err) => {
                tracing::warn!(
                    target: "activity",
                    source = source.as_str(),
                    kind = "syncFailed",
                    store = provider_id,
                    trigger = trigger.as_str(),
                    "sync failed: {err}"
                );
                self.events.publish(CoreEvent::ScanFailed {
                    provider: provider_id.to_string(),
                    message: err.to_string(),
                });
            }
        }
        result
    }

    fn scan_provider(&self, provider_id: &str, trigger: SyncTrigger) -> Result<ScanSummary> {
        // The plugin's web requests of this sync: one activity line per host.
        let _requests = crate::traffic::begin_run();
        let provider = self
            .providers
            .get(provider_id)
            .ok_or_else(|| CoreError::UnknownProvider(provider_id.to_string()))?;
        let settings = self.settings();
        let config = settings.provider_config(provider_id);
        if provider.can_scan() && !provider.is_installed() && !provider.has_owned_source(config) {
            return Err(CoreError::Invalid(format!(
                "{} isn't installed on this PC. Sign in under Settings → Stores and accounts to sync the games you own.",
                provider.name()
            )));
        }
        provider.configure(config);
        let owned = if provider.can_scan_owned() {
            match provider.scan_owned(config) {
                Ok(games) => Some(games),
                Err(ProviderError::NotConfigured(reason)) => {
                    tracing::debug!(provider = provider_id, %reason, "owned scan skipped");
                    None
                }
                Err(err) => {
                    tracing::warn!(provider = provider_id, %err, "owned scan failed");
                    None
                }
            }
        } else {
            None
        };
        let installed = match provider.scan_installed() {
            Ok(games) => games,
            // The store client may be missing while the account is still readable online.
            Err(err) if owned.is_some() => {
                tracing::warn!(provider = provider_id, %err, "installed scan failed");
                Vec::new()
            }
            Err(err) => {
                return Err(CoreError::Provider {
                    provider: provider.name().to_string(),
                    message: err.to_string(),
                });
            }
        };
        let games = merge_owned(installed, owned.unwrap_or_default());
        let now = Utc::now();
        // For shortcuts of newly installed games: what was installed before this sync, and
        // whether the store was synced before (its first sync brings every installed game).
        let installs_before = self
            .db
            .installed_entry_ids()
            .and_then(|installed| {
                Ok((
                    installed,
                    self.db.entry_ids()?.into_iter().collect::<HashSet<_>>(),
                ))
            })
            .ok();
        let synced_before = self
            .db
            .sync_times()
            .is_ok_and(|t| t.providers.contains_key(provider_id));
        // One batch per sync, with one snapshot of the library before and after.
        let change = Change::new(Actor::for_provider(provider.as_ref()), trigger.reason())
            .args(serde_json::json!({ "store": provider.id(), "trigger": trigger.as_str() }));
        let mut batch = self.db.begin_batch(&change);
        let (summary, recorded) = self.db.record_all(batch.change(), || {
            let mut summary = self.db.upsert_imported(provider.id(), &games, now)?;
            let reported: Vec<(String, u64)> = games
                .iter()
                .filter_map(|g| Some((g.source_game_id.clone(), g.playtime_seconds?)))
                .collect();
            if let Err(err) = self.db.record_store_playtime(
                provider.id(),
                &reported,
                now,
                chrono::Local::now().date_naive(),
            ) {
                tracing::warn!(provider = provider_id, %err, "could not record the playtime history");
            }
            self.import_categories(provider.as_ref(), config, &mut summary);
            Ok(summary)
        })?;
        batch.count("added", u64::from(summary.added));
        batch.count("updated", u64::from(summary.updated));
        batch.count("uninstalled", u64::from(summary.uninstalled));
        batch.count("playtime", recorded.playtime);
        batch.finish();
        if let Err(err) = self.db.record_sync(Some(provider_id), now) {
            tracing::warn!(provider = provider_id, %err, "could not record the sync time");
        }
        tracing::info!(
            provider = provider_id,
            found = games.len(),
            added = summary.added,
            updated = summary.updated,
            uninstalled = summary.uninstalled,
            "library scan finished"
        );
        if !summary.changed_ids.is_empty() {
            self.events.publish(CoreEvent::GamesChanged {
                ids: summary.changed_ids.clone(),
            });
        }
        if let Some((installed_before, entries_before)) = installs_before
            && let Ok(installed_after) = self.db.installed_entry_ids()
        {
            let installed = shortcuts::newly_installed(
                &installed_before,
                &entries_before,
                &installed_after,
                synced_before,
            );
            let mut uninstalled: Vec<Uuid> = installed_before
                .difference(&installed_after)
                .copied()
                .collect();
            uninstalled.sort();
            self.shortcuts_after_installs(&installed, &uninstalled);
        }
        self.events.publish(CoreEvent::LibraryScanned {
            provider: provider_id.to_string(),
            summary: summary.clone(),
        });
        Ok(summary)
    }

    /// Applies the store's own categories after a scan. Failures only cost the categories.
    fn import_categories(
        &self,
        provider: &dyn LibraryProvider,
        config: &serde_json::Value,
        summary: &mut ScanSummary,
    ) {
        let by_game = match provider.scan_categories(config) {
            Ok(Some(by_game)) => by_game,
            Ok(None) => return,
            Err(err) => {
                tracing::warn!(provider = provider.id(), %err, "reading store categories failed");
                return;
            }
        };
        match self.db.sync_imported_categories(provider.id(), &by_game) {
            Ok(changed) => {
                if !changed.is_empty() {
                    self.events.publish(CoreEvent::CategoriesChanged);
                }
                for id in changed {
                    if !summary.changed_ids.contains(&id) {
                        summary.changed_ids.push(id);
                    }
                }
            }
            Err(err) => {
                tracing::warn!(provider = provider.id(), %err, "importing categories failed")
            }
        }
    }

    /// Scans every provider that supports scanning; failures are logged, not fatal.
    pub fn scan_all(&self) -> Vec<(String, Result<ScanSummary>)> {
        self.scan_all_with(SyncTrigger::Manual)
    }

    /// Whether the automatic sync is due: turned on, and the last full sync (manual or automatic)
    /// is at least the chosen interval ago (or there was none).
    pub fn auto_sync_due(&self, now: chrono::DateTime<Utc>) -> bool {
        let minutes = self.settings().auto_sync_minutes;
        if minutes == 0 {
            return false;
        }
        let last = match self.db.sync_times() {
            Ok(times) => times.all,
            Err(err) => {
                tracing::warn!(%err, "could not read the sync times");
                return false;
            }
        };
        last.and_then(|at| chrono::DateTime::parse_from_rfc3339(&at).ok())
            .is_none_or(|at| {
                now - at.with_timezone(&Utc) >= chrono::Duration::minutes(minutes.into())
            })
    }

    /// No scan runs right now.
    pub fn is_scan_idle(&self) -> bool {
        self.scans.is_idle()
    }

    /// [`Self::scan_all`], marked as started by Questkeep itself when `background`.
    pub fn scan_all_as(&self, background: bool) -> Vec<(String, Result<ScanSummary>)> {
        self.scan_all_with(if background {
            SyncTrigger::Auto
        } else {
            SyncTrigger::Manual
        })
    }

    /// [`Self::scan_all`], saying what started it.
    pub fn scan_all_with(&self, trigger: SyncTrigger) -> Vec<(String, Result<ScanSummary>)> {
        let background = trigger.is_background();
        // Counts as one run, so a waiting backup does not start between two stores.
        let _running = self.scans.enter();
        // Stores whose client is missing are skipped unless an account reads their owned games.
        let scannable: Vec<_> = self
            .provider_infos()
            .into_iter()
            .filter(|p| p.syncable)
            .collect();
        // Lets the UI list the stores still waiting, so the sync isn't "done" between two scans.
        self.events.publish(CoreEvent::ScansQueued {
            providers: scannable.iter().map(|p| p.id.clone()).collect(),
            background,
        });
        let results = scannable
            .into_iter()
            .map(|p| {
                let result = self.sync(&p.id, trigger);
                if let Err(err) = &result {
                    tracing::warn!(provider = %p.id, %err, "scan failed");
                }
                (p.id, result)
            })
            .collect();
        if let Err(err) = self.db.record_sync(None, Utc::now()) {
            tracing::warn!(%err, "could not record the sync time");
        }
        results
    }

    /// Cover-fetch jobs for games that don't have a cover yet. Store games always get a job (their
    /// provider is asked first). Manual games and games of unregistered providers can only be
    /// served by SteamGridDB, so they get a job only when an API key is configured. Fake games
    /// never get one.
    pub fn missing_cover_jobs(&self) -> Result<Vec<CoverJob>> {
        let has_key = self
            .settings()
            .steamgriddb_api_key
            .is_some_and(|k| !k.trim().is_empty());
        Ok(self
            .db
            .games_without_cover()?
            .into_iter()
            .map(|(game_id, source, source_game_id)| {
                let (source, source_game_id) = self.store_target(game_id, source, source_game_id);
                (game_id, source, source_game_id)
            })
            .filter(|(_, source, source_game_id)| {
                !is_fake_source(source)
                    && (has_key
                        || (source_game_id.is_some() && self.providers.get(source).is_some()))
            })
            .map(|(game_id, source, source_game_id)| CoverJob {
                game_id,
                source,
                source_game_id,
                force: false,
                by: Actor::app(),
            })
            .collect())
    }

    /// Games that have no icon yet, for the icon fetcher. Icons are otherwise only made after a
    /// game's first metadata download or when the tray lists it, so games fetched before a new
    /// icon source existed would never get one.
    pub fn missing_icon_ids(&self) -> Result<Vec<Uuid>> {
        Ok(self
            .db
            .games_without_icon()?
            .into_iter()
            .filter(|(_, source)| !is_fake_source(source))
            .map(|(id, _)| id)
            .collect())
    }

    /// Games that still get their one logo search (libraries from before logos, marked by a
    /// migration), for the metadata worker.
    pub fn pending_logo_ids(&self) -> Result<Vec<Uuid>> {
        Ok(self
            .db
            .games_with_extra_key(crate::images::LOGO_BACKFILL_KEY)?
            .into_iter()
            .filter(|(_, source)| !is_fake_source(source))
            .map(|(id, _)| id)
            .collect())
    }

    /// Prepares fetching a game's cover and background from SteamGridDB again, replacing the
    /// current ones: clears the "nothing found" markers and returns the job for the cover
    /// fetcher (which also handles the background). Fails when no API key is configured.
    pub fn refetch_artwork(&self, id: Uuid) -> Result<CoverJob> {
        let game = self.db.get_game(id)?;
        if is_fake_source(&game.source) {
            return Err(CoreError::Invalid("Fake games don't get artwork.".into()));
        }
        if !self
            .settings()
            .steamgriddb_api_key
            .is_some_and(|k| !k.trim().is_empty())
        {
            return Err(CoreError::Invalid(
                "Add a SteamGridDB API key in the settings first.".into(),
            ));
        }
        for kind in [ImageKind::Cover, ImageKind::Background, ImageKind::Logo] {
            self.db
                .set_extra_value(id, crate::images::checked_key(kind), None)?;
        }
        Ok(CoverJob {
            game_id: id,
            source: game.source,
            source_game_id: game.source_game_id,
            force: true,
            by: crate::activity::current_actor(),
        })
    }

    /// Metadata jobs for store games whose metadata was never fetched (new games; IGDB is asked
    /// about them too) and, when IGDB is configured, for every game without a description or
    /// genres that IGDB was not asked about yet (manual games, stores without metadata or without
    /// genres, such as Epic). Those jobs carry no store id: the store was asked already (or there
    /// is none), so only IGDB is asked.
    pub fn missing_metadata_jobs(&self) -> Result<Vec<MetadataJob>> {
        let mut jobs: Vec<MetadataJob> = self
            .db
            .games_needing_metadata()?
            .into_iter()
            .filter(|(_, source, _)| self.providers.get(source).is_some())
            .map(|(game_id, source, source_game_id)| MetadataJob {
                game_id,
                source,
                source_game_id: Some(source_game_id),
                igdb: true,
                force: false,
                by: Actor::app(),
            })
            .collect();
        // Games added by hand and linked to a store game whose store was not asked yet (the
        // fetch right after linking failed, e.g. offline).
        for id in self.db.linked_manual_games()? {
            let Ok(game) = self.db.get_game(id) else {
                continue;
            };
            if let Some((store, store_id)) = game.linked_store_game()
                && self.providers.get(&store).is_some()
                && self.db.source_checked(id, &store)?.is_none()
            {
                jobs.push(MetadataJob {
                    game_id: id,
                    source: store,
                    source_game_id: Some(store_id),
                    igdb: true,
                    force: false,
                    by: Actor::app(),
                });
            }
        }
        if self.igdb.is_configured() {
            let known: std::collections::HashSet<Uuid> = jobs.iter().map(|j| j.game_id).collect();
            jobs.extend(
                self.db
                    .games_missing_metadata()?
                    .into_iter()
                    .filter(|g| {
                        !known.contains(&g.id)
                            && !is_fake_source(&g.source)
                            && g.extra.get(IGDB_CHECKED_KEY).is_none()
                    })
                    .map(|g| MetadataJob {
                        game_id: g.id,
                        source: g.source,
                        source_game_id: None,
                        igdb: true,
                        force: false,
                        by: Actor::app(),
                    }),
            );
        }
        Ok(jobs)
    }

    /// Metadata jobs that refresh one library entry on demand: every store copy, and IGDB (whose
    /// "nothing found" marker is cleared). An error for games that neither a store nor IGDB can
    /// serve (readable, so the UI can say why nothing happens).
    pub fn metadata_jobs(&self, id: Uuid) -> Result<Vec<MetadataJob>> {
        let entry = self.db.get_entry(self.db.entry_of(id)?)?;
        if is_fake_source(&entry.source) {
            return Err(CoreError::Invalid("Fake games don't get metadata.".into()));
        }
        let jobs = self.entry_jobs(&entry);
        if jobs.iter().all(|j| j.source_game_id.is_none()) && !self.igdb.is_configured() {
            return Err(CoreError::Invalid(
                "Add IGDB credentials in Settings → Metadata to get metadata for this game.".into(),
            ));
        }
        self.db.set_extra_value(entry.id, IGDB_CHECKED_KEY, None)?;
        Ok(jobs)
    }

    /// Metadata jobs that refresh every game in the library ("Refresh metadata for all games").
    pub fn all_metadata_jobs(&self) -> Result<Vec<MetadataJob>> {
        let entries = self.db.list_games(&GameQuery {
            hidden: HiddenFilter::All,
            kind: KindFilter::Both,
            ..GameQuery::default()
        })?;
        let mut jobs = Vec::new();
        for entry in entries.iter().filter(|e| !is_fake_source(&e.source)) {
            self.db.set_extra_value(entry.id, IGDB_CHECKED_KEY, None)?;
            jobs.extend(self.entry_jobs(entry));
        }
        Ok(jobs)
    }

    /// One job per store copy of an entry (the first also asks IGDB), or one IGDB job for an
    /// entry without a store.
    fn entry_jobs(&self, entry: &Game) -> Vec<MetadataJob> {
        let mut jobs: Vec<MetadataJob> = entry
            .copies
            .iter()
            .filter(|c| c.source_game_id.is_some() && self.providers.get(&c.source).is_some())
            .map(|c| MetadataJob {
                game_id: c.id,
                source: c.source.clone(),
                source_game_id: c.source_game_id.clone(),
                igdb: false,
                force: true,
                by: crate::activity::current_actor(),
            })
            .collect();
        match jobs.first_mut() {
            Some(first) => first.igdb = true,
            None => {
                let (source, source_game_id) =
                    self.store_target(entry.id, entry.source.clone(), None);
                jobs.push(MetadataJob {
                    game_id: entry.id,
                    source,
                    source_game_id,
                    igdb: true,
                    force: true,
                    by: crate::activity::current_actor(),
                });
            }
        }
        jobs
    }

    /// Where a game's store data comes from: its own store, or for a game added by hand the
    /// store game the user linked it to (when that store is registered).
    fn store_target(
        &self,
        game_id: Uuid,
        source: String,
        source_game_id: Option<String>,
    ) -> (String, Option<String>) {
        if source == MANUAL_SOURCE
            && source_game_id.is_none()
            && let Ok(Some(game)) = self.db.find_game(game_id)
            && let Some((store, id)) = game.linked_store_game()
            && self.providers.get(&store).is_some()
        {
            return (store, Some(id));
        }
        (source, source_game_id)
    }

    /// Programs on this PC that are not in the library yet, for adding one as a game.
    pub fn installed_programs(&self) -> Result<Vec<crate::programs::InstalledProgram>> {
        let rows = self.db.install_targets()?;
        Ok(crate::programs::not_in_library(
            crate::programs::installed_programs(),
            &rows,
        ))
    }

    /// The sites a game added by hand can be linked to: IGDB when configured, then every store
    /// whose catalog can be searched.
    pub fn metadata_search_sources(&self) -> Vec<MetadataSourceInfo> {
        let mut sources = Vec::new();
        if self.igdb.is_configured() {
            sources.push(MetadataSourceInfo {
                id: IGDB_SOURCE.into(),
                name: "IGDB".into(),
            });
        }
        sources.extend(
            self.providers
                .iter()
                .filter(|p| p.can_search_catalog())
                .map(|p| MetadataSourceInfo {
                    id: p.id().to_string(),
                    name: p.name().to_string(),
                }),
        );
        sources
    }

    /// Games named like `query` on IGDB or in a store's catalog, for linking.
    pub fn search_metadata(&self, source: &str, query: &str) -> Result<Vec<CatalogHit>> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        if source == IGDB_SOURCE {
            return self.igdb.search(query);
        }
        let provider = self
            .providers
            .get(source)
            .filter(|p| p.can_search_catalog())
            .ok_or_else(|| CoreError::Invalid(format!("'{source}' can't be searched.")))?;
        provider
            .search_catalog(query)
            .map_err(|err| CoreError::Provider {
                provider: provider.name().to_string(),
                message: err.to_string(),
            })
    }

    /// Links a game added by hand to a store or IGDB game (`None` removes the link) and returns
    /// the jobs that fetch its metadata and images from there. The previous link's data is
    /// dropped, and so are cover and background that were downloaded (not picked by the user),
    /// so the linked store's replace them.
    pub fn set_metadata_link(
        &self,
        id: Uuid,
        link: Option<MetadataLink>,
    ) -> Result<(Vec<MetadataJob>, Option<CoverJob>)> {
        let game = self.db.get_game(id)?;
        if self.db.entry_of(id)? != id {
            return Err(CoreError::Invalid(
                "Only a game's library entry can be linked to a store or IGDB game.".into(),
            ));
        }
        let link = link
            .map(|l| MetadataLink {
                source: l.source.trim().to_string(),
                id: l.id.trim().to_string(),
                name: l.name.trim().to_string(),
                year: l.year,
            })
            .filter(|l| !l.source.is_empty() && !l.id.is_empty());
        // A game from a store has its store's data already; it can only be pointed at the right
        // IGDB game, for the details its store lacks.
        if game.source != MANUAL_SOURCE && link.as_ref().is_some_and(|l| l.source != IGDB_SOURCE) {
            return Err(CoreError::Invalid(
                "A game from a store can only be linked to an IGDB game.".into(),
            ));
        }
        if let Some(link) = &link {
            let known = link.source == IGDB_SOURCE
                || self
                    .providers
                    .get(&link.source)
                    .is_some_and(|p| p.can_search_catalog());
            if !known {
                return Err(CoreError::Invalid(format!(
                    "'{}' can't be linked.",
                    link.source
                )));
            }
        }
        let old = game.metadata_link();
        if old == link {
            return Ok((Vec::new(), None));
        }
        // Artwork found by name before the link (for the wrong game, maybe) is looked for again.
        let redo_images = game.source == MANUAL_SOURCE && link.is_some();
        self.db.record(
            &Change::by_caller(reason::METADATA_LINK).kind(EntryKind::Edit),
            &[id],
            || self.relink(id, &game, old.as_ref(), link.as_ref(), redo_images),
        )?;
        self.events
            .publish(CoreEvent::GamesChanged { ids: vec![id] });
        let game = self.db.get_game(id)?;
        let jobs = self.entry_jobs(&game);
        let (source, source_game_id) = self.store_target(id, game.source.clone(), None);
        let cover = (redo_images && game.cover_path.is_none()).then_some(CoverJob {
            game_id: id,
            source,
            source_game_id,
            force: false,
            by: crate::activity::current_actor(),
        });
        Ok((jobs, cover))
    }

    /// The writing part of [`Self::set_metadata_link`].
    fn relink(
        &self,
        id: Uuid,
        game: &Game,
        old: Option<&MetadataLink>,
        link: Option<&MetadataLink>,
        redo_images: bool,
    ) -> Result<()> {
        if let Some(old) = old {
            self.db.delete_source_metadata(id, &old.source)?;
        }
        // IGDB's answer by name is replaced by the linked game's (or asked again by name).
        self.db.delete_source_metadata(id, IGDB_SOURCE)?;
        self.db.set_extra_value(id, IGDB_CHECKED_KEY, None)?;
        let value = link.map(serde_json::to_value).transpose()?;
        self.db.set_extra_value(id, METADATA_LINK_KEY, value)?;
        if redo_images {
            for kind in [ImageKind::Cover, ImageKind::Background, ImageKind::Logo] {
                if crate::images::is_user_image(game, kind) {
                    continue;
                }
                self.images.remove_image(kind, id)?;
                match kind {
                    ImageKind::Cover => {
                        self.db.set_cover_path(id, None)?;
                        crate::images::drop_cover_icon(&self.db, &self.images, game)?;
                    }
                    ImageKind::Logo => self.db.set_logo_path(id, None)?,
                    _ => self.db.set_background_path(id, None)?,
                }
                self.db
                    .set_extra_value(id, crate::images::checked_key(kind), None)?;
            }
        }
        self.resolver.resolve(id)
    }

    /// The store action that installs a game that is owned but not installed. The caller opens
    /// it; installation itself happens in the store client.
    pub fn install_action(&self, id: Uuid) -> Result<PlayAction> {
        let game = self.db.get_game(id)?;
        let not_installable = || {
            CoreError::Invalid(format!(
                "'{}' can't be installed from Questkeep.",
                game.name
            ))
        };
        let provider = self
            .providers
            .get(&game.source)
            .ok_or_else(not_installable)?;
        let source_game_id = game.source_game_id.as_deref().ok_or_else(not_installable)?;
        provider
            .install_action(source_game_id)
            .ok_or_else(not_installable)
    }

    /// Hands the install over to the store client (e.g. opens `steam://install/440`). The next
    /// scan picks the game up as installed.
    /// `copy` picks the store for a game owned in several; by default the first copy (in play
    /// order) that isn't installed and that its store can install.
    pub fn install_game(&self, id: Uuid, copy: Option<Uuid>) -> Result<()> {
        let target = match copy {
            Some(copy) => self.copy_of(id, copy)?,
            None => {
                let entry = self.db.get_entry(id)?;
                entry
                    .copies
                    .iter()
                    .filter(|c| !c.installed)
                    .find(|c| self.install_action(c.id).is_ok())
                    .map_or(entry.id, |c| c.id)
            }
        };
        let action = self.install_action(target)?;
        run_store_action(&action)
            .map_err(|err| CoreError::Launch(format!("Could not start the install: {err}")))?;
        let game = self.db.get_game(target)?;
        if let Some(source_game_id) = &game.source_game_id {
            self.watch_install(&game.source, source_game_id);
        }
        Ok(())
    }

    /// Watches a store game until its store reports it installed (see [`Self::poll_installs`]).
    pub fn watch_install(&self, source: &str, source_game_id: &str) {
        tracing::info!(source, source_game_id, "watching an install");
        self.installs
            .add(source, source_game_id, std::time::Instant::now());
    }

    pub fn has_install_watches(&self) -> bool {
        !self.installs.is_empty()
    }

    /// Checks the stores with watched installs (their installed games only, which is cheap). A
    /// store with a finished install is synced, and each finished game announced as
    /// `InstallFinished`. Call it every few seconds while [`Self::has_install_watches`].
    /// Returns whether a store was synced: the caller then queues the new games' artwork and
    /// metadata, as after any other sync.
    pub fn poll_installs(&self) -> bool {
        let mut synced = false;
        for (source, ids) in self.installs.due(std::time::Instant::now()) {
            let Some(provider) = self.providers.get(&source) else {
                ids.iter().for_each(|id| self.installs.finish(&source, id));
                continue;
            };
            provider.configure(self.settings().provider_config(&source));
            let installed = match provider.scan_installed() {
                Ok(games) => games,
                Err(err) => {
                    tracing::debug!(%source, %err, "install watch: scan failed");
                    continue;
                }
            };
            let done: Vec<&String> = ids
                .iter()
                .filter(|id| installed.iter().any(|g| &g.source_game_id == *id))
                .collect();
            if done.is_empty() {
                continue;
            }
            if let Err(err) = self.sync(&source, SyncTrigger::Install) {
                tracing::warn!(%source, %err, "install watch: sync failed");
                continue;
            }
            synced = true;
            for id in done {
                self.installs.finish(&source, id);
                match self.find_store_game(&source, id) {
                    Ok(Some(game)) => self.events.publish(CoreEvent::InstallFinished { id: game }),
                    Ok(None) => {}
                    Err(err) => tracing::warn!(%err, "install watch: lookup failed"),
                }
            }
        }
        synced
    }

    /// Everything the statistics page shows but the playtime chart (reads this PC's hardware).
    pub fn statistics(&self) -> Result<crate::statistics::Statistics> {
        crate::statistics::statistics(
            &self.db,
            crate::seed::FAKE_SOURCE,
            questkeep_system::system_info(),
            Utc::now(),
        )
    }

    /// The statistics page's playtime chart.
    pub fn playtime_chart(
        &self,
        range: crate::statistics::ChartRange,
        split: crate::statistics::ChartSplit,
    ) -> Result<crate::statistics::PlaytimeChart> {
        crate::statistics::playtime_chart(
            &self.db,
            crate::seed::FAKE_SOURCE,
            range,
            split,
            Utc::now(),
        )
    }

    /// Watches the folders the installed store games are in (or stops, when the setting is
    /// off). Called after every scan, so new install folders are covered.
    pub fn watch_install_folders(&self) {
        if !self.settings().watch_install_folders {
            self.folders.stop();
            return;
        }
        match self.db.installed_store_dirs() {
            Ok(dirs) => {
                let dirs: Vec<(String, String)> = dirs
                    .into_iter()
                    .filter(|(store, _)| self.providers.get(store).is_some())
                    .collect();
                self.folders.watch(&dirs);
            }
            Err(err) => tracing::warn!(%err, "could not list the install folders"),
        }
    }

    /// Acts on what the install folder watch noticed: a store whose install folder was removed is
    /// synced; a new folder is checked against its store's installed games, and once a game is
    /// installed in it the store is synced and the game announced as `InstallFinished`. Call it
    /// every few seconds; it checks each new folder only every
    /// [`crate::install_folders::CHECK_EVERY`]. Returns whether a store was synced: the caller
    /// then queues the new games' artwork and metadata, as after any other sync.
    pub fn poll_install_folders(&self) -> bool {
        self.poll_install_folders_at(std::time::Instant::now())
    }

    fn poll_install_folders_at(&self, now: std::time::Instant) -> bool {
        let due = self.folders.due(now);
        let mut synced = false;
        for store in &due.removed {
            match self.sync(store, SyncTrigger::InstallFolder) {
                Ok(_) => synced = true,
                Err(err) => tracing::warn!(%store, %err, "sync after an uninstall failed"),
            }
        }
        for (store, folders) in due.new_folders {
            let Some(provider) = self.providers.get(&store) else {
                continue;
            };
            provider.configure(self.settings().provider_config(&store));
            let installed = match provider.scan_installed() {
                Ok(games) => games,
                Err(err) => {
                    tracing::debug!(%store, %err, "install folder check: scan failed");
                    continue;
                }
            };
            let found: Vec<(&std::path::PathBuf, &str)> = folders
                .iter()
                .filter_map(|folder| {
                    installed
                        .iter()
                        .filter(|g| g.installed)
                        .find(|g| {
                            g.install_dir.as_deref().is_some_and(|dir| {
                                crate::install_folders::InstallFolders::contains(
                                    folder,
                                    std::path::Path::new(dir),
                                )
                            })
                        })
                        .map(|g| (folder, g.source_game_id.as_str()))
                })
                .collect();
            if found.is_empty() {
                continue;
            }
            if let Err(err) = self.sync(&store, SyncTrigger::InstallFolder) {
                tracing::warn!(%store, %err, "sync after an install failed");
                continue;
            }
            synced = true;
            for (folder, id) in found {
                self.folders.finish(folder);
                // Questkeep may be watching it too (installed from here).
                self.installs.finish(&store, id);
                match self.find_store_game(&store, id) {
                    Ok(Some(game)) => self.events.publish(CoreEvent::InstallFinished { id: game }),
                    Ok(None) => {}
                    Err(err) => tracing::warn!(%err, "install folder check: lookup failed"),
                }
            }
        }
        synced
    }

    /// The store action that uninstalls an installed game (a store URI or the game's own
    /// uninstaller). The caller runs it; the store asks the user to confirm.
    pub fn uninstall_action(&self, id: Uuid) -> Result<PlayAction> {
        let game = self.db.get_game(id)?;
        let not_uninstallable = || {
            CoreError::Invalid(format!(
                "'{}' can't be uninstalled from Questkeep.",
                game.name
            ))
        };
        if !game.installed {
            return Err(CoreError::Invalid(format!(
                "'{}' is not installed.",
                game.name
            )));
        }
        let provider = self
            .providers
            .get(&game.source)
            .ok_or_else(not_uninstallable)?;
        let source_game_id = game
            .source_game_id
            .as_deref()
            .ok_or_else(not_uninstallable)?;
        provider
            .uninstall_action(source_game_id)
            .ok_or_else(not_uninstallable)
    }

    /// Hands the uninstall over to the store client or the game's uninstaller. Questkeep never
    /// deletes files itself and writes nothing to the database: once the game is gone, the next
    /// scan marks it as not installed.
    /// `copy` picks the store for a game installed in several; by default the copy Play starts.
    pub fn uninstall_game(&self, id: Uuid, copy: Option<Uuid>) -> Result<()> {
        let target = match copy {
            Some(copy) => self.copy_of(id, copy)?,
            None => self.play_target(id, None)?.id,
        };
        let action = self.uninstall_action(target)?;
        run_store_action(&action)
            .map_err(|err| CoreError::Launch(format!("Could not start the uninstall: {err}")))
    }

    /// The store action that shows a game on its page in the store's launcher.
    pub fn launcher_page_action(&self, id: Uuid) -> Result<PlayAction> {
        let game = self.db.get_game(id)?;
        let no_page = || {
            CoreError::Invalid(format!(
                "'{}' has no page in its store's launcher.",
                game.name
            ))
        };
        let provider = self.providers.get(&game.source).ok_or_else(no_page)?;
        let source_game_id = game.source_game_id.as_deref().ok_or_else(no_page)?;
        if !provider.has_launcher_pages() {
            return Err(no_page());
        }
        provider.launcher_page(source_game_id).ok_or_else(no_page)
    }

    /// Shows the game on its page in the store's launcher (e.g. `steam://nav/games/details/440`).
    /// `copy` picks the store for a game owned in several; by default the first copy (in play
    /// order) whose store has such a page.
    pub fn open_launcher_page(&self, id: Uuid, copy: Option<Uuid>) -> Result<()> {
        let action = match copy {
            Some(copy) => self.launcher_page_action(self.copy_of(id, copy)?)?,
            None => {
                let entry = self.db.get_entry(id)?;
                entry
                    .copies
                    .iter()
                    .find_map(|c| self.launcher_page_action(c.id).ok())
                    .map_or_else(|| self.launcher_page_action(entry.id), Ok)?
            }
        };
        run_store_action(&action)
            .map_err(|err| CoreError::Launch(format!("Could not open the launcher: {err}")))
    }

    /// Runs one of a provider's "Add game" menu entries: opens a way to add games (e.g. Prism
    /// Launcher's "new instance" dialog), the store's shop or its key redemption. For a way to add
    /// games it returns the ids the store's installed scan sees now, for
    /// [`Self::wait_for_new_games`]; `None` for the others, which install nothing.
    pub fn run_add_game_option(
        &self,
        provider_id: &str,
        option_id: &str,
    ) -> Result<Option<std::collections::HashSet<String>>> {
        let provider = self
            .providers
            .get(provider_id)
            .ok_or_else(|| CoreError::UnknownProvider(provider_id.to_string()))?;
        let settings = self.settings();
        let option = provider
            .add_game_options(settings.provider_config(provider_id))
            .into_iter()
            .find(|o| o.id == option_id)
            .unwrap_or_else(|| AddGameOption::new(option_id, ""));
        let adds = option.section == AddGameSection::Add;
        let before = || adds.then(|| self.installed_ids(provider_id));
        if let AddGameTarget::Browser { url } = &option.opens {
            if !is_https_url(url) {
                return Err(CoreError::Invalid(format!(
                    "{} gave a web address that isn't https: {url}",
                    provider.name()
                )));
            }
            let before = before();
            crate::platform::open_uri(url).map_err(|err| {
                CoreError::Launch(format!("Could not open {url} in the browser: {err}"))
            })?;
            return Ok(before);
        }
        if !provider.is_installed() {
            return Err(CoreError::Invalid(format!(
                "{} isn't installed on this PC.",
                provider.name()
            )));
        }
        let before = before();
        if let AddGameTarget::Uri { uri } = &option.opens {
            crate::providers::platform::allow_foreground_handoff();
            run_store_action(&PlayAction::uri(uri.clone())).map_err(|err| {
                CoreError::Launch(format!("Could not open {}: {err}", provider.name()))
            })?;
            return Ok(before);
        }
        if let AddGameTarget::Launcher { args, keys } = option.opens {
            let action = with_extra_args(
                provider.launcher().ok_or_else(|| {
                    CoreError::Invalid(format!("{} isn't installed on this PC.", provider.name()))
                })?,
                &args,
            );
            // The user just chose this in the menu: the launcher may come to the front.
            crate::providers::platform::allow_foreground_handoff();
            run_store_action(&action).map_err(|err| {
                CoreError::Launch(format!("Could not open {}: {err}", provider.name()))
            })?;
            if let Some(keys) = keys {
                press_launcher_keys(provider.name().to_string(), keys);
            }
            return Ok(before);
        }
        provider
            .run_add_game_option(option_id)
            .map_err(|err| match err {
                ProviderError::Unsupported => {
                    CoreError::Invalid(format!("{} cannot add games that way.", provider.name()))
                }
                other => CoreError::Launch(format!("Could not open {}: {other}", provider.name())),
            })?;
        Ok(before)
    }

    /// Source ids the provider's installed scan reports right now (empty when it fails).
    fn installed_ids(&self, provider_id: &str) -> std::collections::HashSet<String> {
        self.providers
            .get(provider_id)
            .and_then(|p| p.scan_installed().ok())
            .map(|games| games.into_iter().map(|g| g.source_game_id).collect())
            .unwrap_or_default()
    }

    /// Checks the provider every `interval` until a game that is not in `before` shows up (then
    /// scans it into the library and returns true) or `timeout` passes. Blocks; run it on a
    /// worker thread after [`Self::run_add_game_option`].
    pub fn wait_for_new_games(
        &self,
        provider_id: &str,
        before: &std::collections::HashSet<String>,
        interval: std::time::Duration,
        timeout: std::time::Duration,
    ) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        while std::time::Instant::now() < deadline {
            std::thread::sleep(interval);
            if self
                .installed_ids(provider_id)
                .iter()
                .any(|id| !before.contains(id))
            {
                if let Err(err) = self.sync(provider_id, SyncTrigger::AddGame) {
                    tracing::warn!(provider = provider_id, %err, "scan after adding a game failed");
                }
                return true;
            }
        }
        false
    }

    /// Dev tool: inserts `count` fake games to test performance.
    pub fn seed_fake_library(&self, count: usize) -> Result<usize> {
        let records = crate::seed::fake_games(count);
        let inserted = self.db.insert_many(&records, Utc::now())?;
        self.events
            .publish(CoreEvent::GamesChanged { ids: Vec::new() });
        Ok(inserted)
    }
}

/// A library-level activity entry about categories (no game), described by `args`.
fn library_note(args: serde_json::Value) -> NewEntry {
    NewEntry {
        game_id: None,
        game_name: String::new(),
        kind: EntryKind::Categories,
        changes: Vec::new(),
        args: Some(args),
    }
}

/// A play session as the activity log shows it.
fn session_value(started_at: chrono::DateTime<Utc>, duration_seconds: u64) -> serde_json::Value {
    serde_json::json!({ "startedAt": started_at, "durationSeconds": duration_seconds })
}

/// The activity entry of a session the user added (`before` none), changed or deleted.
fn session_entry(
    entry: Uuid,
    name: String,
    before: Option<serde_json::Value>,
    after: Option<serde_json::Value>,
) -> NewEntry {
    NewEntry {
        game_id: Some(entry),
        game_name: name,
        kind: EntryKind::Sessions,
        changes: vec![crate::activity::FieldChange::value(
            "session", before, after,
        )],
        args: None,
    }
}

/// Records "Restored the backup from <date>" on the first start after a restore (the restore
/// leaves a marker with the backup's date).
fn note_restored_backup(paths: &DataPaths, activity: &ActivityLog) {
    let marker = paths.restored_marker();
    let Ok(text) = std::fs::read_to_string(&marker) else {
        return;
    };
    let created_at = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v.get("createdAt").cloned())
        .unwrap_or(serde_json::Value::Null);
    activity.note(
        &Change::new(Actor::user(), reason::RESTORE_BACKUP)
            .args(serde_json::json!({ "createdAt": created_at })),
        EntryKind::Other,
        Vec::new(),
    );
    if let Err(err) = std::fs::remove_file(&marker) {
        tracing::warn!(%err, "could not remove the restore marker");
    }
}

/// Opens a store URI or starts a program (installer or uninstaller) without tracking it.
/// How long an add-game option's key presses wait for the launcher's window.
const KEYS_TIMEOUT: Duration = Duration::from_secs(20);

/// Presses an add-game option's keys in its launcher on a background thread, once the launcher's
/// window is in front (never in another program's window). Invalid keys are logged, not pressed.
fn press_launcher_keys(store: String, keys: questkeep_store_api::model::LauncherKeys) {
    let steps = match keys.parsed(questkeep_store_api::model::KeyPlatform::current()) {
        Ok(steps) => steps,
        Err(err) => {
            tracing::warn!(store, %err, "the add-game option's keys are not valid; none pressed");
            return;
        }
    };
    let spawned = std::thread::Builder::new()
        .name("launcher-keys".into())
        .spawn(move || {
            if let Err(err) = crate::providers::platform::press_keys_in(
                &keys.process,
                &keys.window_title,
                &steps,
                KEYS_TIMEOUT,
            ) {
                tracing::info!(store, process = keys.process, %err, "launcher keys not pressed");
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(%err, "could not start the launcher key presses");
    }
}

/// An `https://` address with a host: the only kind an add-game option may open in the browser.
fn is_https_url(url: &str) -> bool {
    url.get(..8)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
        && url[8..]
            .split(['/', '?', '#'])
            .next()
            .is_some_and(|host| !host.is_empty() && !host.contains(char::is_whitespace))
}

/// `action` with `extra` appended to its command-line arguments (a URI is left as it is).
fn with_extra_args(mut action: PlayAction, extra: &str) -> PlayAction {
    let extra = extra.trim();
    if extra.is_empty() || action.kind != ActionKind::File {
        return action;
    }
    action.args = Some(match action.args.as_deref().map(str::trim) {
        Some(args) if !args.is_empty() => format!("{args} {extra}"),
        _ => extra.to_string(),
    });
    action
}

fn run_store_action(action: &PlayAction) -> std::io::Result<()> {
    match action.kind {
        ActionKind::Uri => crate::platform::open_uri(&action.target),
        ActionKind::File => {
            let mut command = std::process::Command::new(&action.target);
            if let Some(args) = action.args.as_deref().filter(|a| !a.trim().is_empty()) {
                crate::platform::add_raw_args(&mut command, args);
            }
            if let Some(dir) = &action.working_dir {
                command.current_dir(dir);
            }
            match command.spawn() {
                Ok(_) => Ok(()),
                // Uninstallers like EA's Cleanup.exe insist on administrator rights: ask for
                // them through the usual UAC prompt.
                Err(err) if crate::platform::needs_elevation(&err) => {
                    crate::platform::run_elevated(
                        &action.target,
                        action.args.as_deref().filter(|a| !a.trim().is_empty()),
                        action.working_dir.as_deref(),
                    )
                }
                Err(err) => Err(err),
            }
        }
    }
}

/// Combines an installed scan with an owned scan: installed entries win, owned-only games are
/// added as not installed, and store playtime from the owned scan fills gaps.
fn merge_owned(mut installed: Vec<ImportedGame>, owned: Vec<ImportedGame>) -> Vec<ImportedGame> {
    let index: std::collections::HashMap<String, usize> = installed
        .iter()
        .enumerate()
        .map(|(i, g)| (g.source_game_id.clone(), i))
        .collect();
    for game in owned {
        match index.get(&game.source_game_id) {
            Some(&i) => {
                let target = &mut installed[i];
                target.playtime_seconds = target.playtime_seconds.max(game.playtime_seconds);
                target.last_played = target.last_played.max(game.last_played);
            }
            None => installed.push(ImportedGame {
                installed: false,
                ..game
            }),
        }
    }
    installed
}

/// What started a store sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncTrigger {
    /// The user (sync buttons).
    Manual,
    /// The automatic sync.
    Auto,
    /// The sync when Questkeep starts.
    Startup,
    /// Right after signing in to the store.
    SignIn,
    /// An install started from Questkeep finished.
    Install,
    /// The folder watch noticed an install or uninstall.
    InstallFolder,
    /// A game added through the store's own dialog (`run_add_game_option`).
    AddGame,
}

impl SyncTrigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Auto => "auto",
            Self::Startup => "startup",
            Self::SignIn => "signIn",
            Self::Install => "install",
            Self::InstallFolder => "installFolder",
            Self::AddGame => "addGame",
        }
    }

    /// Started by Questkeep itself: the UI shows no result message.
    pub fn is_background(self) -> bool {
        matches!(self, Self::Auto | Self::InstallFolder)
    }

    /// The activity log's reason: syncs the user asked for, or those Questkeep started.
    fn reason(self) -> &'static str {
        match self {
            Self::Manual | Self::SignIn | Self::Install | Self::AddGame => reason::SYNC,
            Self::Auto | Self::Startup | Self::InstallFolder => reason::AUTO_SYNC,
        }
    }
}

/// How long the automatic backup waits for a running sync.
/// Built-in stores that became plugins: store id, registry plugin id, store name. The plugin keeps
/// the store id, so the library's games match it again once installed.
const MOVED_TO_PLUGINS: &[(&str, &str, &str)] = &[("prism", "prism", "Prism Launcher")];

const SYNC_WAIT: Duration = Duration::from_secs(30 * 60);

/// Counts running scans so the automatic backup can wait until none runs.
#[derive(Default)]
struct ScanCount {
    running: Mutex<usize>,
    idle: Condvar,
}

impl ScanCount {
    fn enter(&self) -> ScanRunning<'_> {
        *self.running.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        ScanRunning(self)
    }

    fn is_idle(&self) -> bool {
        *self.running.lock().unwrap_or_else(PoisonError::into_inner) == 0
    }

    /// Blocks until no scan runs; false when `timeout` passed first.
    fn wait_idle(&self, timeout: Duration) -> bool {
        let running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        let (running, result) = self
            .idle
            .wait_timeout_while(running, timeout, |n| *n > 0)
            .unwrap_or_else(PoisonError::into_inner);
        drop(running);
        !result.timed_out()
    }
}

/// Marks a scan as running until dropped.
struct ScanRunning<'a>(&'a ScanCount);

impl Drop for ScanRunning<'_> {
    fn drop(&mut self) {
        let mut running = self
            .0
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *running = running.saturating_sub(1);
        if *running == 0 {
            self.0.idle.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    struct FakeStore(Vec<ImportedGame>);
    impl LibraryProvider for FakeStore {
        fn is_installed(&self) -> bool {
            true
        }
        fn id(&self) -> &str {
            "fake"
        }
        fn name(&self) -> &str {
            "Fake"
        }
        fn icon_svg(&self) -> &'static str {
            "<svg/>"
        }
        fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
            if self.0.is_empty() {
                Err(ProviderError::NotFound("Fake store not installed".into()))
            } else {
                Ok(self.0.clone())
            }
        }
    }

    /// A library without stores in a temporary data dir.
    pub(super) fn test_library() -> (tempfile::TempDir, Library) {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::default());
        (tmp, lib)
    }

    fn library(tmp: &Path, providers: ProviderRegistry) -> (Library, Arc<Mutex<Vec<CoreEvent>>>) {
        let paths = DataPaths::new(tmp.join("data"));
        paths.ensure_dirs().unwrap();
        let events = EventBus::new();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        // Activity events are checked by the activity tests.
        events.subscribe(move |e| {
            if !matches!(e, CoreEvent::ActivityAdded { .. }) {
                s.lock().unwrap().push(e.clone())
            }
        });
        let db = Arc::new(Database::open_in_memory().unwrap());
        let secrets = Arc::new(crate::auth::MemoryTokenStore::default());
        (
            Library::with_database(paths, db, providers, events, secrets),
            seen,
        )
    }

    #[test]
    fn importing_a_backup_backs_up_the_current_library_only_when_asked() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        // Test data is written straight to the database, outside recorded changes.
        let _setup = crate::activity::Scope::enter();
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        let archive = outside.join("from another pc.zip");
        std::fs::rename(lib.run_backup().unwrap().path, &archive).unwrap();
        assert!(lib.backups().is_empty());

        let check = lib.check_backup_import(&archive).unwrap();
        assert!(check.library_empty);
        assert_eq!(
            check.backup.app_version.as_deref(),
            Some(env!("CARGO_PKG_VERSION"))
        );

        lib.import_backup(&archive, false).unwrap();
        assert!(lib.backups().is_empty(), "no backup when not asked");
        assert!(lib.paths().root().join("restore-pending/READY").is_file());

        lib.db
            .upsert_imported(
                "steam",
                &[ImportedGame::installed("1", "Hades")],
                Utc::now(),
            )
            .unwrap();
        assert!(!lib.check_backup_import(&archive).unwrap().library_empty);
        lib.import_backup(&archive, true).unwrap();
        assert_eq!(
            lib.backups().len(),
            1,
            "the current state was backed up first"
        );
        assert!(lib.paths().root().join("restore-pending/READY").is_file());

        let foreign = outside.join("foreign.zip");
        std::fs::write(&foreign, b"PK not really").unwrap();
        assert!(lib.check_backup_import(&foreign).is_err());
        assert!(lib.import_backup(&foreign, true).is_err());
        assert_eq!(lib.backups().len(), 1, "no backup for a refused archive");
        assert!(
            lib.paths().root().join("restore-pending/READY").is_file(),
            "a refused archive leaves the staged restore alone"
        );
    }

    #[test]
    fn a_store_that_moved_to_a_plugin_is_noticed_once_while_its_games_are_unsynced() {
        use crate::notifications::NotificationAction;
        let (_tmp, lib) = test_library();
        // Test data is written straight to the database, outside recorded changes.
        let _setup = crate::activity::Scope::enter();
        lib.notice_moved_stores();
        assert!(
            lib.notifications().list().is_empty(),
            "no Prism games, no notice"
        );

        lib.db
            .upsert_imported(
                "prism",
                &[ImportedGame::installed("pack", "Modpack")],
                Utc::now(),
            )
            .unwrap();
        lib.notice_moved_stores();
        let list = lib.notifications().list();
        assert_eq!(list.len(), 1);
        assert_eq!(
            list[0].action,
            Some(NotificationAction::InstallPlugin { id: "prism".into() })
        );
        assert!(list[0].message.contains("(1)"));

        lib.notifications().clear();
        lib.notice_moved_stores();
        assert!(lib.notifications().list().is_empty(), "shown once only");
    }

    #[test]
    fn app_folder_resolves_known_kinds_only() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        assert_eq!(lib.app_folder("data").unwrap(), lib.paths().root());
        assert_eq!(lib.app_folder("logs").unwrap(), lib.paths().logs_dir());
        assert!(matches!(
            lib.app_folder("../etc"),
            Err(CoreError::Invalid(_))
        ));
        assert!(lib.app_folder("").is_err());
    }

    #[test]
    fn adds_manual_game_with_derived_name_and_cover() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, seen) = library(tmp.path(), ProviderRegistry::new());
        let game_dir = tmp.path().join("Outer Wilds");
        std::fs::create_dir_all(&game_dir).unwrap();
        let exe = game_dir.join("game.exe");
        std::fs::write(&exe, b"").unwrap();
        let cover = tmp.path().join("c.jpg");
        std::fs::write(&cover, b"jpg").unwrap();

        let game = lib
            .add_manual_game(&NewManualGame {
                name: None,
                executable: exe.display().to_string(),
                args: Some("  -windowed ".into()),
                working_dir: Some(" ".into()),
                cover_image: Some(cover.display().to_string()),
            })
            .unwrap();
        assert_eq!(game.name, "Outer Wilds");
        assert_eq!(game.source, MANUAL_SOURCE);
        let action = game.play_action.unwrap();
        assert_eq!(action.args.as_deref(), Some("-windowed"));
        assert_eq!(action.working_dir, None);
        let cover_path = game.cover_path.unwrap();
        assert!(Path::new(&cover_path).is_absolute() && Path::new(&cover_path).is_file());
        assert!(matches!(
            seen.lock().unwrap()[0],
            CoreEvent::GamesChanged { .. }
        ));
    }

    #[test]
    fn manual_add_validates_executable() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        let missing = lib.add_manual_game(&NewManualGame {
            name: None,
            executable: tmp.path().join("nope.exe").display().to_string(),
            args: None,
            working_dir: None,
            cover_image: None,
        });
        assert!(matches!(missing, Err(CoreError::Invalid(_))));
    }

    #[test]
    fn scan_merges_and_emits_events() {
        let tmp = tempfile::tempdir().unwrap();
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(FakeStore(vec![ImportedGame {
            play_action: Some(PlayAction::uri("fake://1")),
            ..ImportedGame::installed("1", "Fake Game")
        }])));
        let (lib, seen) = library(tmp.path(), providers);
        let summary = lib.scan("fake").unwrap();
        assert_eq!(summary.added, 1);
        assert_eq!(lib.scan("fake").unwrap().added, 0);
        assert_eq!(lib.list_games(&GameQuery::default()).unwrap().len(), 1);
        let events = seen.lock().unwrap();
        assert!(events.iter().any(
            |e| matches!(e, CoreEvent::LibraryScanned { provider, .. } if provider == "fake")
        ));
        // The next scan publishes events, and the recorder needs this lock.
        drop(events);
        assert!(matches!(
            lib.scan("nope"),
            Err(CoreError::UnknownProvider(_))
        ));
    }

    struct TaggingStore(std::sync::Mutex<Option<HashMap<String, Vec<String>>>>);
    impl LibraryProvider for TaggingStore {
        fn is_installed(&self) -> bool {
            true
        }
        fn id(&self) -> &str {
            "tags"
        }
        fn name(&self) -> &str {
            "Tags"
        }
        fn icon_svg(&self) -> &'static str {
            "<svg/>"
        }
        fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
            Ok(vec![
                ImportedGame::installed("1", "One"),
                ImportedGame::installed("2", "Two"),
            ])
        }
        fn scan_categories(
            &self,
            _: &serde_json::Value,
        ) -> Result<Option<HashMap<String, Vec<String>>>, ProviderError> {
            Ok(self.0.lock().unwrap().clone())
        }
    }

    #[test]
    fn scans_import_store_categories_and_keep_them_when_unreadable() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Arc::new(TaggingStore(std::sync::Mutex::new(Some(HashMap::from([
            (
                "1".to_string(),
                vec!["RPG".to_string(), "Co-op".to_string()],
            ),
            ("2".to_string(), vec!["RPG".to_string()]),
        ])))));
        let mut providers = ProviderRegistry::new();
        providers.register(store.clone());
        let (lib, seen) = library(tmp.path(), providers);
        lib.scan("tags").unwrap();
        let counts = |lib: &Library| {
            lib.list_categories()
                .unwrap()
                .into_iter()
                .map(|c| (c.name, c.game_count))
                .collect::<Vec<_>>()
        };
        assert_eq!(counts(&lib), vec![("Co-op".into(), 1), ("RPG".into(), 2)]);
        assert!(
            seen.lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, CoreEvent::CategoriesChanged))
        );

        // Unreadable this time: the imported categories stay.
        *store.0.lock().unwrap() = None;
        lib.scan("tags").unwrap();
        assert_eq!(counts(&lib), vec![("Co-op".into(), 1), ("RPG".into(), 2)]);

        // A user category survives the store dropping everything.
        let one = lib
            .list_games(&GameQuery::default())
            .unwrap()
            .into_iter()
            .find(|g| g.name == "One")
            .unwrap();
        let mine = lib.create_category("Backlog").unwrap();
        let mut ids = one.categories.clone();
        ids.push(mine.id.clone());
        assert_eq!(
            lib.set_game_categories(one.id, &ids)
                .unwrap()
                .categories
                .len(),
            3
        );
        *store.0.lock().unwrap() = Some(HashMap::new());
        lib.scan("tags").unwrap();
        assert_eq!(counts(&lib), vec![("Backlog".into(), 1)]);
    }

    #[test]
    fn combined_games_play_their_preferred_installed_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, seen) = library(tmp.path(), ProviderRegistry::new());
        // Test data is written straight to the database, outside recorded changes.
        let _setup = crate::activity::Scope::enter();
        let db = lib.database();
        let mut owned = ImportedGame::installed("1", "Rocket League");
        owned.installed = false;
        db.upsert_imported("steam", &[owned], Utc::now()).unwrap();
        db.upsert_imported(
            "epic",
            &[ImportedGame::installed("2", "Rocket League")],
            Utc::now(),
        )
        .unwrap();
        db.upsert_imported(
            "gog",
            &[ImportedGame::installed("3", "Rocket League")],
            Utc::now(),
        )
        .unwrap();
        let ids: Vec<Uuid> = lib
            .list_games(&GameQuery::default())
            .unwrap()
            .iter()
            .map(|g| g.id)
            .collect();
        let copy = |source: &str| {
            lib.list_games(&GameQuery::default())
                .unwrap()
                .iter()
                .flat_map(|g| g.copies.clone())
                .find(|c| c.source == source)
                .unwrap()
                .id
        };
        let (steam, epic, gog) = (copy("steam"), copy("epic"), copy("gog"));
        assert_eq!(ids.len(), 3);
        // Copies follow in the order given.
        let entry = lib.combine_games(steam, &[epic, gog]).unwrap();
        assert_eq!(entry.id, steam);
        assert!(
            seen.lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, CoreEvent::GameRemoved { id } if *id == epic))
        );
        // Steam's copy comes first but isn't installed: Epic's plays.
        assert_eq!(lib.play_target(steam, None).unwrap().id, epic);
        assert_eq!(lib.play_target(epic, Some(gog)).unwrap().source, "gog");
        lib.prefer_copy(gog).unwrap();
        assert_eq!(lib.play_target(steam, None).unwrap().id, gog);
        db.upsert_imported("xbox", &[ImportedGame::installed("4", "Other")], Utc::now())
            .unwrap();
        assert!(lib.play_target(steam, Some(copy("xbox"))).is_err());
        assert_eq!(lib.get_game(gog).unwrap().copies.len(), 3);
    }

    #[test]
    fn scans_announce_start_queue_and_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let mut providers = ProviderRegistry::new();
        // An empty FakeStore reports "store not installed".
        providers.register(Arc::new(FakeStore(Vec::new())));
        let (lib, seen) = library(tmp.path(), providers);
        let results = lib.scan_all();
        assert!(results[0].1.is_err());
        let events = seen.lock().unwrap();
        let kinds: Vec<_> = events
            .iter()
            .filter(|e| {
                !matches!(
                    e,
                    CoreEvent::Notified { .. } | CoreEvent::NotificationsChanged
                )
            })
            .map(|e| match e {
                CoreEvent::ScansQueued { providers, .. } => format!("queued {providers:?}"),
                CoreEvent::ScanStarted { provider, .. } => format!("started {provider}"),
                CoreEvent::ScanFailed { provider, message } => {
                    assert!(message.contains("not installed"));
                    format!("failed {provider}")
                }
                other => format!("{other:?}"),
            })
            .collect();
        assert_eq!(kinds, [r#"queued ["fake"]"#, "started fake", "failed fake"]);
    }

    /// Launcher whose "new instance" dialog adds a game once it was opened.
    struct DialogStore(Mutex<Vec<ImportedGame>>);
    impl LibraryProvider for DialogStore {
        fn is_installed(&self) -> bool {
            true
        }
        fn id(&self) -> &str {
            "dialog"
        }
        fn name(&self) -> &str {
            "Dialog"
        }
        fn icon_svg(&self) -> &'static str {
            "<svg/>"
        }
        fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn add_game_options(&self, _: &serde_json::Value) -> Vec<AddGameOption> {
            vec![AddGameOption::activate("key", "Dialog")]
        }
        fn run_add_game_option(&self, option_id: &str) -> Result<(), ProviderError> {
            if option_id == "key" {
                return Ok(());
            }
            if option_id != "new" {
                return Err(ProviderError::Unsupported);
            }
            self.0
                .lock()
                .unwrap()
                .push(ImportedGame::installed("2", "New Instance"));
            Ok(())
        }
    }

    /// A store plugin's way: its option opens the launcher with extra arguments; the provider
    /// itself is never asked to run it.
    struct LauncherOptionStore(PathBuf);
    impl LibraryProvider for LauncherOptionStore {
        fn is_installed(&self) -> bool {
            true
        }
        fn id(&self) -> &str {
            "opens"
        }
        fn name(&self) -> &str {
            "Opens"
        }
        fn icon_svg(&self) -> &'static str {
            "<svg/>"
        }
        fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
            Ok(Vec::new())
        }
        fn launcher(&self) -> Option<PlayAction> {
            let mut action = PlayAction::file(self.0.to_string_lossy());
            action.args = Some("--portable".into());
            Some(action)
        }
        fn add_game_options(&self, _: &serde_json::Value) -> Vec<AddGameOption> {
            vec![AddGameOption::new("new", "New thing").opening_launcher("--show-window")]
        }
        fn run_add_game_option(&self, _: &str) -> Result<(), ProviderError> {
            panic!("an option that opens the launcher must not reach the provider");
        }
    }

    #[test]
    fn an_add_game_option_can_open_the_launcher_with_extra_arguments() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("no-such-launcher.exe");
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(LauncherOptionStore(missing)));
        let (lib, _) = library(tmp.path(), providers);
        // The launcher is started (and fails here, as it does not exist) instead of the provider.
        assert!(matches!(
            lib.run_add_game_option("opens", "new"),
            Err(CoreError::Launch(_))
        ));

        let with = |args: Option<&str>, extra| {
            let mut action = PlayAction::file("launcher.exe");
            action.args = args.map(Into::into);
            with_extra_args(action, extra).args
        };
        assert_eq!(
            with(Some("--portable"), " --show-window "),
            Some("--portable --show-window".into())
        );
        assert_eq!(with(None, "--show-window"), Some("--show-window".into()));
        assert_eq!(with(Some("-x"), "  "), Some("-x".into()));
        let uri = PlayAction {
            kind: ActionKind::Uri,
            ..PlayAction::file("steam://open/main")
        };
        assert_eq!(with_extra_args(uri.clone(), "--x"), uri);

        assert!(is_https_url("https://example.com/new?x=1"));
        assert!(is_https_url("HTTPS://example.com"));
        for bad in [
            "http://example.com",
            "https://",
            "https:///x",
            "file:///C:/x",
            "steam://open",
            "https://a b",
        ] {
            assert!(!is_https_url(bad), "{bad}");
        }
    }

    #[test]
    fn add_game_option_imports_the_game_added_in_the_launcher() {
        let tmp = tempfile::tempdir().unwrap();
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(DialogStore(Mutex::new(vec![
            ImportedGame::installed("1", "Old Instance"),
        ]))));
        let (lib, _) = library(tmp.path(), providers);
        assert!(matches!(
            lib.run_add_game_option("dialog", "other"),
            Err(CoreError::Invalid(_))
        ));
        assert!(matches!(
            lib.run_add_game_option("nope", "new"),
            Err(CoreError::UnknownProvider(_))
        ));
        let short = std::time::Duration::from_millis(1);
        // Nothing new yet: gives up after the timeout.
        let before = lib.installed_ids("dialog");
        assert!(!lib.wait_for_new_games("dialog", &before, short, short * 5));

        assert_eq!(
            lib.run_add_game_option("dialog", "key").unwrap(),
            None,
            "activating a key installs nothing to watch for"
        );
        let before = lib.run_add_game_option("dialog", "new").unwrap().unwrap();
        assert_eq!(before.len(), 1);
        assert!(lib.wait_for_new_games(
            "dialog",
            &before,
            short,
            std::time::Duration::from_secs(5)
        ));
        let names: Vec<_> = lib
            .list_games(&GameQuery::default())
            .unwrap()
            .into_iter()
            .map(|g| g.name)
            .collect();
        assert_eq!(names.len(), 2);
        assert!(names.contains(&"New Instance".to_string()));
    }

    #[test]
    fn stores_follow_the_users_order() {
        let tmp = tempfile::tempdir().unwrap();
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(AccountStore));
        providers.register(Arc::new(DialogStore(Mutex::new(Vec::new()))));
        let (lib, _) = library(tmp.path(), providers);
        let ids = |lib: &Library| -> Vec<String> {
            lib.provider_infos()
                .into_iter()
                .map(|p| p.id)
                .filter(|id| id != "manual")
                .collect()
        };
        assert_eq!(ids(&lib), ["acct", "dialog"], "id order by default");

        let mut settings = lib.settings();
        settings.store_order = vec!["dialog".into()];
        lib.save_settings(&settings).unwrap();
        assert_eq!(ids(&lib), ["dialog", "acct"], "ordered stores first");
    }

    #[test]
    fn group_merges_are_kept_per_grouping_field() {
        let (_tmp, lib) = test_library();
        let member = |key: &str| GroupMergeMember {
            key: key.into(),
            label: key.to_uppercase(),
        };
        let merge = |id: &str, name: &str, keys: &[&str]| GroupMerge {
            id: id.into(),
            name: name.into(),
            members: keys.iter().map(|k| member(k)).collect(),
        };
        let all = lib
            .set_group_merges(
                GroupBy::Genre,
                vec![
                    merge("1", " Shooters ", &["fps", "tps"]),
                    // A key already in another merge, and a nameless merge, are dropped.
                    merge("2", "Again", &["fps"]),
                    merge("3", "  ", &["rpg"]),
                ],
            )
            .unwrap();
        assert_eq!(all["genre"], vec![merge("1", "Shooters", &["fps", "tps"])]);
        lib.set_group_merges(GroupBy::Tag, vec![merge("4", "Co-op", &["coop", "online"])])
            .unwrap();
        let saved = lib.settings().group_merges;
        assert_eq!(saved.len(), 2);
        assert_eq!(saved["tag"][0].name, "Co-op");
        // No merges left: the field is gone.
        let all = lib.set_group_merges(GroupBy::Genre, Vec::new()).unwrap();
        assert!(!all.contains_key("genre") && all.contains_key("tag"));
    }

    #[test]
    fn a_new_install_folder_is_announced_once_the_store_has_a_game_there() {
        let tmp = tempfile::tempdir().unwrap();
        let common = tmp.path().join("common");
        let old_dir = common.join("Old");
        let new_dir = common.join("New Game");
        std::fs::create_dir_all(&old_dir).unwrap();
        let in_dir = |id: &str, name: &str, dir: &Path| {
            let mut game = ImportedGame::installed(id, name);
            game.install_dir = Some(dir.to_string_lossy().into_owned());
            game
        };
        let store = Arc::new(DialogStore(Mutex::new(vec![in_dir("1", "Old", &old_dir)])));
        let mut providers = ProviderRegistry::new();
        providers.register(store.clone());
        let (lib, seen) = library(tmp.path(), providers);
        lib.scan("dialog").unwrap();

        // The store client creates the folder when the download starts.
        std::fs::create_dir_all(&new_dir).unwrap();
        let start = std::time::Instant::now();
        lib.folders.notice(
            notify::EventKind::Create(notify::event::CreateKind::Folder),
            std::slice::from_ref(&new_dir),
            start,
        );
        let round = |n: u32| start + crate::install_folders::CHECK_EVERY * n;
        assert!(!lib.poll_install_folders_at(round(1)), "nothing synced yet");
        assert!(
            lib.find_store_game("dialog", "2").unwrap().is_none(),
            "downloading"
        );

        store.0.lock().unwrap().push(in_dir("2", "New", &new_dir));
        assert!(
            lib.poll_install_folders_at(round(2)),
            "synced: the caller queues artwork and metadata"
        );
        let game = lib.find_store_game("dialog", "2").unwrap().unwrap();
        assert!(lib.get_game(game).unwrap().installed);
        let events = seen.lock().unwrap();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, CoreEvent::InstallFinished { id } if *id == game))
        );
        assert!(
            events.iter().any(|e| matches!(
                e,
                CoreEvent::ScanStarted {
                    background: true,
                    ..
                }
            )),
            "a background sync"
        );
        drop(events);
        assert!(lib.folders.due(round(4)).new_folders.is_empty(), "done");
    }

    #[test]
    fn auto_sync_is_due_after_its_interval() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        let now = Utc::now();
        assert!(lib.auto_sync_due(now), "never synced");
        lib.database().record_sync(None, now).unwrap();
        assert!(!lib.auto_sync_due(now + chrono::Duration::minutes(14)));
        assert!(lib.auto_sync_due(now + chrono::Duration::minutes(15)));
        let mut settings = lib.settings();
        settings.auto_sync_minutes = 0;
        lib.save_settings(&settings).unwrap();
        assert!(!lib.auto_sync_due(now + chrono::Duration::days(1)), "off");
    }

    #[test]
    fn a_watched_install_is_announced_once_the_store_has_it() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Arc::new(DialogStore(Mutex::new(vec![ImportedGame::installed(
            "1", "Old",
        )])));
        let mut providers = ProviderRegistry::new();
        providers.register(store.clone());
        let (lib, seen) = library(tmp.path(), providers);
        lib.scan("dialog").unwrap();

        lib.watch_install("dialog", "2");
        assert!(!lib.poll_installs(), "nothing synced yet");
        assert!(lib.has_install_watches(), "still downloading");

        store
            .0
            .lock()
            .unwrap()
            .push(ImportedGame::installed("2", "Bought"));
        assert!(
            lib.poll_installs(),
            "synced: the caller queues artwork and metadata"
        );
        assert!(!lib.has_install_watches());
        let game = lib.find_store_game("dialog", "2").unwrap().unwrap();
        assert!(
            seen.lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, CoreEvent::InstallFinished { id } if *id == game))
        );
        assert!(lib.get_game(game).unwrap().installed);
    }

    /// Store whose client is missing but whose account lists owned games when configured.
    struct AccountStore;
    impl LibraryProvider for AccountStore {
        fn is_installed(&self) -> bool {
            true
        }
        fn id(&self) -> &str {
            "acct"
        }
        fn name(&self) -> &str {
            "Account"
        }
        fn icon_svg(&self) -> &'static str {
            "<svg/>"
        }
        fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
            Ok(vec![ImportedGame {
                playtime_seconds: Some(10),
                ..ImportedGame::installed("1", "Installed")
            }])
        }
        fn can_scan_owned(&self) -> bool {
            true
        }
        fn scan_owned(
            &self,
            config: &serde_json::Value,
        ) -> Result<Vec<ImportedGame>, ProviderError> {
            if config["key"].as_str().is_none() {
                return Err(ProviderError::NotConfigured("no key".into()));
            }
            Ok(vec![
                ImportedGame {
                    playtime_seconds: Some(600),
                    ..ImportedGame::installed("1", "Installed")
                },
                ImportedGame::installed("2", "Owned"),
            ])
        }
        fn install_action(&self, id: &str) -> Option<PlayAction> {
            Some(PlayAction::uri(format!("acct://install/{id}")))
        }
        fn uninstall_action(&self, id: &str) -> Option<PlayAction> {
            (id == "1").then(|| PlayAction::uri(format!("acct://uninstall/{id}")))
        }
        fn has_launcher_pages(&self) -> bool {
            true
        }
        fn launcher_page(&self, id: &str) -> Option<PlayAction> {
            Some(PlayAction::uri(format!("acct://page/{id}")))
        }
    }

    #[test]
    fn owned_scan_adds_uninstalled_games_when_configured() {
        let tmp = tempfile::tempdir().unwrap();
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(AccountStore));
        let (lib, _) = library(tmp.path(), providers);

        assert_eq!(
            lib.scan("acct").unwrap().added,
            1,
            "unconfigured: installed only"
        );

        let mut settings = lib.settings();
        settings
            .providers
            .insert("acct".into(), serde_json::json!({ "key": "k" }));
        lib.save_settings(&settings).unwrap();
        assert_eq!(lib.scan("acct").unwrap().added, 1);

        let games = lib.list_games(&GameQuery::default()).unwrap();
        let installed = games.iter().find(|g| g.name == "Installed").unwrap();
        let owned = games.iter().find(|g| g.name == "Owned").unwrap();
        assert!(installed.installed && !owned.installed);
        assert_eq!(installed.playtime_seconds, 600, "store playtime merged");
        assert_eq!(
            lib.install_action(owned.id).unwrap().target,
            "acct://install/2"
        );
        assert_eq!(
            lib.uninstall_action(installed.id).unwrap().target,
            "acct://uninstall/1"
        );
        assert_eq!(
            lib.launcher_page_action(owned.id).unwrap().target,
            "acct://page/2"
        );
        let not_installed = lib.uninstall_action(owned.id).unwrap_err().to_string();
        assert!(not_installed.contains("not installed"), "{not_installed}");
        let jobs = lib.missing_metadata_jobs().unwrap();
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].game_id, installed.id, "installed games first");
        assert!(lib.metadata_jobs(owned.id).is_ok());
    }

    /// A store with an account: owned games appear after signing in with the right code.
    struct SignInStore {
        signed_in: std::sync::atomic::AtomicBool,
    }
    impl crate::auth::AccountAuth for SignInStore {
        fn status(&self) -> AccountStatus {
            AccountStatus {
                provider: "acct".into(),
                name: "Account".into(),
                signed_in: self.signed_in.load(std::sync::atomic::Ordering::SeqCst),
                display_name: None,
                supports_code_sign_in: true,
                code_url: None,
                code_hint: None,
            }
        }
        fn login_url(&self) -> String {
            "https://login.test/".into()
        }
        fn login_window(&self) -> crate::auth::LoginWindow {
            crate::auth::LoginWindow {
                title: "Sign in to Account",
                domains: &[],
                rule: None,
                user_agent: None,
                script: None,
                web_session: None,
                capture: |_| None,
            }
        }
        fn sign_in_with_code(&self, input: &str) -> Result<(), crate::auth::AuthError> {
            if input == "good-code-1234" {
                self.signed_in
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            } else {
                Err(crate::auth::AuthError::Rejected("bad code".into()))
            }
        }
        fn sign_out(&self) -> Result<(), crate::auth::AuthError> {
            self.signed_in
                .store(false, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        }
    }
    struct SignInProvider(Arc<SignInStore>);
    impl LibraryProvider for SignInProvider {
        fn is_installed(&self) -> bool {
            true
        }
        fn id(&self) -> &str {
            "acct"
        }
        fn name(&self) -> &str {
            "Account"
        }
        fn icon_svg(&self) -> &'static str {
            "<svg/>"
        }
        fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
            Ok(vec![ImportedGame::installed("1", "Installed")])
        }
        fn can_scan_owned(&self) -> bool {
            true
        }
        fn scan_owned(&self, _: &serde_json::Value) -> Result<Vec<ImportedGame>, ProviderError> {
            if crate::auth::AccountAuth::status(self.0.as_ref()).signed_in {
                Ok(vec![ImportedGame::installed("2", "Owned")])
            } else {
                Err(ProviderError::NotConfigured(
                    "Sign in to Account in Settings.".into(),
                ))
            }
        }
        fn account(&self) -> Option<&dyn crate::auth::AccountAuth> {
            Some(self.0.as_ref())
        }
    }

    /// A store whose client isn't installed; its account still reads owned games.
    struct ClientMissing(Arc<SignInStore>);
    impl LibraryProvider for ClientMissing {
        fn id(&self) -> &str {
            "acct"
        }
        fn name(&self) -> &str {
            "Account"
        }
        fn icon_svg(&self) -> &'static str {
            "<svg/>"
        }
        fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
            Err(ProviderError::NotFound("client not installed".into()))
        }
        fn can_scan_owned(&self) -> bool {
            true
        }
        fn scan_owned(&self, _: &serde_json::Value) -> Result<Vec<ImportedGame>, ProviderError> {
            let mut owned = ImportedGame::installed("2", "Owned");
            owned.installed = false;
            Ok(vec![owned])
        }
        fn account(&self) -> Option<&dyn crate::auth::AccountAuth> {
            Some(self.0.as_ref())
        }
        fn add_game_options(&self, _: &serde_json::Value) -> Vec<AddGameOption> {
            vec![
                AddGameOption::new("new", "New thing"),
                AddGameOption::buy("shop", "Account").opening_browser("https://example.com/"),
            ]
        }
    }

    #[test]
    fn an_expired_sign_in_warns_until_dismissed_or_signed_in_again() {
        use std::sync::atomic::Ordering;
        let tmp = tempfile::tempdir().unwrap();
        let store = Arc::new(SignInStore {
            signed_in: false.into(),
        });
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(SignInProvider(store.clone())));
        let (lib, _) = library(tmp.path(), providers);
        // Never signed in: nothing to warn about.
        assert!(lib.account_warnings().unwrap().is_empty());

        store.signed_in.store(true, Ordering::SeqCst);
        assert!(lib.account_warnings().unwrap().is_empty());
        // The session ends without the user signing out.
        store.signed_in.store(false, Ordering::SeqCst);
        let warnings = lib.account_warnings().unwrap();
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].provider, "acct");
        assert_eq!(warnings[0].name, "Account");

        lib.dismiss_account_warning("acct").unwrap();
        assert!(lib.account_warnings().unwrap().is_empty(), "dismissed");
        // Signing in again ends the dismissal; the next expiry warns again.
        store.signed_in.store(true, Ordering::SeqCst);
        assert!(lib.account_warnings().unwrap().is_empty());
        store.signed_in.store(false, Ordering::SeqCst);
        assert_eq!(lib.account_warnings().unwrap().len(), 1);

        // Signing out on purpose is no warning.
        store.signed_in.store(true, Ordering::SeqCst);
        lib.account_warnings().unwrap();
        lib.sign_out("acct").unwrap();
        assert!(lib.account_warnings().unwrap().is_empty());
    }

    #[test]
    fn stores_without_their_client_only_sync_when_signed_in() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Arc::new(SignInStore {
            signed_in: false.into(),
        });
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(ClientMissing(store)));
        let (lib, _) = library(tmp.path(), providers);

        let info = |lib: &Library| lib.provider_infos().remove(0);
        assert!(!info(&lib).installed);
        assert!(!info(&lib).syncable);
        let options: Vec<_> = info(&lib)
            .add_game_options
            .into_iter()
            .map(|o| o.id)
            .collect();
        assert_eq!(
            options,
            ["shop"],
            "only the web page works without the client"
        );
        assert!(lib.scan_all().is_empty(), "skipped by Sync all");
        let err = lib.scan("acct").unwrap_err().to_string();
        assert!(err.contains("isn't installed"), "{err}");
        assert!(lib.run_add_game_option("acct", "new").is_err());
        assert!(lib.launchers().is_empty());

        lib.sign_in_with_code("acct", "good-code-1234").unwrap();
        assert!(info(&lib).syncable);
        assert!(!info(&lib).installed);
        assert_eq!(lib.scan_all().len(), 1);
        assert_eq!(lib.database().count_games().unwrap(), 1, "the owned game");
    }

    #[test]
    fn sign_in_scans_owned_games_and_sign_out_keeps_them() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Arc::new(SignInStore {
            signed_in: false.into(),
        });
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(SignInProvider(store)));
        providers.register(Arc::new(FakeStore(vec![ImportedGame::installed("9", "X")])));
        let (lib, _) = library(tmp.path(), providers);

        let statuses = lib.account_statuses();
        assert_eq!(statuses.len(), 1, "only providers with an account");
        assert!(!statuses[0].signed_in);
        assert_eq!(lib.login("acct").unwrap().0, "https://login.test/");
        assert!(lib.login("fake").is_err());
        assert!(matches!(
            lib.login("nope"),
            Err(CoreError::UnknownProvider(_))
        ));

        assert_eq!(
            lib.scan("acct").unwrap().added,
            1,
            "signed out: installed only"
        );
        let err = lib.sign_in_with_code("acct", "wrong").unwrap_err();
        assert_eq!(err.to_string(), "bad code");

        let status = lib.sign_in_with_code("acct", "good-code-1234").unwrap();
        assert!(status.signed_in);
        assert_eq!(
            lib.database().count_games().unwrap(),
            2,
            "scan after sign-in"
        );

        assert!(!lib.sign_out("acct").unwrap().signed_in);
        assert_eq!(
            lib.database().count_games().unwrap(),
            2,
            "games are not deleted"
        );
    }

    #[test]
    fn sign_in_makes_games_without_description_fetch_metadata_again() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Arc::new(SignInStore {
            signed_in: false.into(),
        });
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(SignInProvider(store)));
        let (lib, _) = library(tmp.path(), providers);
        lib.scan("acct").unwrap();
        let id = lib.missing_metadata_jobs().unwrap()[0].game_id;
        // Signed out, the store answered "no data".
        {
            let _setup = crate::activity::Scope::enter();
            lib.database()
                .set_source_metadata(id, "acct", None, Utc::now())
                .unwrap();
        }
        assert!(lib.missing_metadata_jobs().unwrap().is_empty());
        lib.sign_in_with_code("acct", "good-code-1234").unwrap();
        assert_eq!(lib.missing_metadata_jobs().unwrap().len(), 2);
        // The store is really asked again: its old answer would make the job skip it.
        assert_eq!(lib.database().source_checked(id, "acct").unwrap(), None);
    }

    #[test]
    fn manual_games_get_cover_jobs_only_with_a_steamgriddb_key() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        std::fs::write(tmp.path().join("hades.exe"), b"x").unwrap();
        let game = lib
            .add_manual_game(&NewManualGame {
                name: Some("Hades".into()),
                executable: tmp.path().join("hades.exe").display().to_string(),
                args: None,
                working_dir: None,
                cover_image: None,
            })
            .unwrap();
        assert!(lib.missing_cover_jobs().unwrap().is_empty());
        assert!(
            lib.refetch_artwork(game.id).is_err(),
            "no key: readable error"
        );

        let mut settings = lib.settings();
        settings.steamgriddb_api_key = Some("test-key".into());
        lib.save_settings(&settings).unwrap();
        assert!(lib.artwork().is_configured());
        let jobs = lib.missing_cover_jobs().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].source_game_id, None);
        assert!(!jobs[0].force);

        lib.database()
            .set_extra_value(game.id, "steamGridDbCoverCheckedAt", Some("x".into()))
            .unwrap();
        let job = lib.refetch_artwork(game.id).unwrap();
        assert!(job.force);
        assert!(
            lib.database()
                .get_game(game.id)
                .unwrap()
                .extra
                .get("steamGridDbCoverCheckedAt")
                .is_none(),
            "marker cleared"
        );
    }

    #[test]
    fn fake_games_never_get_artwork_or_metadata_jobs() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        lib.seed_fake_library(20).unwrap();
        let mut settings = lib.settings();
        settings.steamgriddb_api_key = Some("test-key".into());
        settings.igdb_client_id = Some("id".into());
        settings.igdb_client_secret = Some("secret".into());
        lib.save_settings(&settings).unwrap();
        assert!(lib.artwork().is_configured() && lib.igdb().is_configured());

        assert!(lib.missing_cover_jobs().unwrap().is_empty());
        assert!(lib.missing_metadata_jobs().unwrap().is_empty());
        let fake = lib.database().list_games(&Default::default()).unwrap()[0].clone();
        assert!(lib.metadata_jobs(fake.id).is_err());
        assert!(lib.refetch_artwork(fake.id).is_err());
    }

    #[test]
    fn store_games_without_genres_get_igdb_only_jobs() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        // Test data is written straight to the database, outside recorded changes.
        let _setup = crate::activity::Scope::enter();
        let game = lib
            .database()
            .insert_game(
                &NewGameRecord {
                    name: "Alan Wake 2".into(),
                    source: "epic".into(),
                    source_game_id: Some("Bonsai".into()),
                    ..Default::default()
                },
                Utc::now(),
            )
            .unwrap();
        let store = crate::model::GameMetadata {
            description: Some("From Epic.".into()),
            ..Default::default()
        };
        lib.database()
            .set_source_metadata(game.id, "epic", Some(&store), Utc::now())
            .unwrap();
        lib.resolver().resolve(game.id).unwrap();
        let mut settings = lib.settings();
        settings.igdb_client_id = Some("id".into());
        settings.igdb_client_secret = Some("secret".into());
        lib.save_settings(&settings).unwrap();

        let jobs = lib.missing_metadata_jobs().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].game_id, game.id);
        assert_eq!(jobs[0].source_game_id, None, "the store was asked already");
    }

    #[test]
    fn igdb_credentials_enable_metadata_jobs_for_manual_games() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        std::fs::write(tmp.path().join("hades.exe"), b"x").unwrap();
        let game = lib
            .add_manual_game(&NewManualGame {
                name: Some("Hades".into()),
                executable: tmp.path().join("hades.exe").display().to_string(),
                args: None,
                working_dir: None,
                cover_image: None,
            })
            .unwrap();
        assert!(lib.missing_metadata_jobs().unwrap().is_empty());
        assert!(lib.metadata_jobs(game.id).is_err());

        let mut settings = lib.settings();
        settings.igdb_client_id = Some("id".into());
        assert!(!lib.igdb().is_configured(), "the secret is missing");
        settings.igdb_client_secret = Some("secret".into());
        lib.save_settings(&settings).unwrap();
        assert!(lib.igdb().is_configured());
        // Credentials come back through the keyring-backed settings.
        assert_eq!(lib.settings().igdb_client_secret.as_deref(), Some("secret"));

        let jobs = lib.missing_metadata_jobs().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].game_id, game.id);
        assert_eq!(jobs[0].source_game_id, None);

        // "IGDB had nothing" is remembered until the user asks for a refresh.
        lib.database()
            .set_extra_value(game.id, IGDB_CHECKED_KEY, Some("x".into()))
            .unwrap();
        assert!(lib.missing_metadata_jobs().unwrap().is_empty());
        assert!(lib.metadata_jobs(game.id).is_ok());
        assert_eq!(
            lib.missing_metadata_jobs().unwrap().len(),
            1,
            "marker cleared"
        );

        settings.igdb_client_secret = None;
        lib.save_settings(&settings).unwrap();
        assert!(!lib.igdb().is_configured());
        assert!(lib.missing_metadata_jobs().unwrap().is_empty());
    }

    struct Catalog;
    impl LibraryProvider for Catalog {
        fn id(&self) -> &str {
            "cat"
        }
        fn name(&self) -> &str {
            "Catalog"
        }
        fn icon_svg(&self) -> &'static str {
            "<svg/>"
        }
        fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
            Ok(Vec::new())
        }
        fn can_search_catalog(&self) -> bool {
            true
        }
        fn search_catalog(&self, query: &str) -> Result<Vec<CatalogHit>, ProviderError> {
            Ok(vec![CatalogHit {
                id: "42".into(),
                name: format!("{query} (found)"),
                release_year: Some(2020),
                detail: None,
                image: None,
            }])
        }
    }

    #[test]
    fn manual_games_take_metadata_and_covers_from_the_linked_game() {
        let tmp = tempfile::tempdir().unwrap();
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(Catalog));
        let (lib, _) = library(tmp.path(), providers);
        // Test data is written straight to the database, outside recorded changes.
        let _setup = crate::activity::Scope::enter();
        std::fs::write(tmp.path().join("hades.exe"), b"x").unwrap();
        let game = lib
            .add_manual_game(&NewManualGame {
                name: Some("Hades".into()),
                executable: tmp.path().join("hades.exe").display().to_string(),
                args: None,
                working_dir: None,
                cover_image: None,
            })
            .unwrap();

        let sources = lib.metadata_search_sources();
        assert_eq!(
            sources.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["cat"],
            "IGDB only with credentials"
        );
        let hits = lib.search_metadata("cat", "Hades").unwrap();
        assert_eq!(hits[0].name, "Hades (found)");
        assert!(lib.search_metadata("manual", "Hades").is_err());
        assert!(lib.search_metadata("cat", "  ").unwrap().is_empty());

        let link = MetadataLink {
            source: "cat".into(),
            id: " 42 ".into(),
            name: "Hades".into(),
            year: None,
        };
        let (jobs, cover) = lib.set_metadata_link(game.id, Some(link)).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].source, "cat");
        assert_eq!(jobs[0].source_game_id.as_deref(), Some("42"));
        assert!(jobs[0].igdb && jobs[0].force);
        let cover = cover.unwrap();
        assert_eq!(
            (cover.source.as_str(), cover.source_game_id.as_deref()),
            ("cat", Some("42"))
        );
        let info = lib.game_edit_info(game.id).unwrap();
        assert_eq!(info.metadata_link.unwrap().id, "42");

        // Refreshes, startup cover jobs and the retry of a failed fetch use the link too.
        assert_eq!(
            lib.metadata_jobs(game.id).unwrap()[0]
                .source_game_id
                .as_deref(),
            Some("42")
        );
        let missing = lib.missing_cover_jobs().unwrap();
        assert_eq!(missing[0].source, "cat");
        let retry = lib.missing_metadata_jobs().unwrap();
        assert_eq!(retry.len(), 1);
        assert_eq!(retry[0].source, "cat");
        lib.database()
            .set_source_metadata(game.id, "cat", None, Utc::now())
            .unwrap();
        assert!(lib.missing_metadata_jobs().unwrap().is_empty());

        // Unlinking drops the store's data.
        let (jobs, cover) = lib.set_metadata_link(game.id, None).unwrap();
        assert!(cover.is_none());
        assert_eq!(jobs[0].source_game_id, None);
        assert!(
            lib.database()
                .source_checked(game.id, "cat")
                .unwrap()
                .is_none()
        );
        assert!(lib.game_edit_info(game.id).unwrap().metadata_link.is_none());

        let unknown = MetadataLink {
            source: "nowhere".into(),
            id: "1".into(),
            name: String::new(),
            year: None,
        };
        assert!(lib.set_metadata_link(game.id, Some(unknown)).is_err());
    }

    #[test]
    fn store_games_can_be_pointed_at_an_igdb_game_but_not_at_a_store_game() {
        let tmp = tempfile::tempdir().unwrap();
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(FakeStore(vec![ImportedGame {
            play_action: Some(PlayAction::uri("fake://1")),
            ..ImportedGame::installed("1", "Fake Game")
        }])));
        providers.register(Arc::new(Catalog));
        let (lib, _) = library(tmp.path(), providers);
        let _setup = crate::activity::Scope::enter();
        lib.scan("fake").unwrap();
        let id = lib.list_games(&GameQuery::default()).unwrap()[0].id;

        let store = MetadataLink {
            source: "cat".into(),
            id: "42".into(),
            name: "Other".into(),
            year: None,
        };
        assert!(lib.set_metadata_link(id, Some(store)).is_err());

        let igdb = MetadataLink {
            source: IGDB_SOURCE.into(),
            id: "1942".into(),
            name: "Fake Game".into(),
            year: Some(2012),
        };
        let (jobs, cover) = lib.set_metadata_link(id, Some(igdb)).unwrap();
        assert!(cover.is_none(), "the store's own cover stays");
        assert_eq!(jobs[0].source, "fake");
        assert!(jobs[0].igdb);
        assert_eq!(
            lib.game_edit_info(id).unwrap().metadata_link.unwrap().id,
            "1942"
        );
        let linked = lib.db.get_game(id).unwrap();
        assert_eq!(linked.linked_igdb_id(), Some(1942));
        assert_eq!(
            linked.lookup_year(),
            Some(2012),
            "artwork searches know the year"
        );

        lib.set_metadata_link(id, None).unwrap();
        assert!(lib.game_edit_info(id).unwrap().metadata_link.is_none());
    }

    #[test]
    fn the_igdb_hint_waits_for_setup_and_goes_away_with_a_key_or_dismissal() {
        let (_tmp, lib) = test_library();
        let hidden = SetupState {
            show_setup: false,
            show_igdb_hint: false,
        };
        assert_eq!(
            lib.setup_state().unwrap(),
            SetupState {
                show_setup: true,
                show_igdb_hint: false
            }
        );
        lib.finish_setup().unwrap();
        assert!(lib.setup_state().unwrap().show_igdb_hint);

        let mut settings = lib.settings();
        settings.igdb_client_id = Some("id".into());
        settings.igdb_client_secret = Some("secret".into());
        lib.save_settings(&settings).unwrap();
        assert_eq!(lib.setup_state().unwrap(), hidden);

        settings.igdb_client_secret = None;
        lib.save_settings(&settings).unwrap();
        assert!(lib.setup_state().unwrap().show_igdb_hint);
        lib.dismiss_igdb_hint().unwrap();
        assert_eq!(lib.setup_state().unwrap(), hidden);
    }

    #[test]
    fn scan_failure_is_readable() {
        let tmp = tempfile::tempdir().unwrap();
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(FakeStore(vec![])));
        let (lib, _) = library(tmp.path(), providers);
        let err = lib.scan("fake").unwrap_err().to_string();
        assert_eq!(err, "Fake scan failed: Fake store not installed");
        assert_eq!(lib.scan_all().len(), 1);
    }

    #[test]
    fn games_without_icons_are_listed_for_the_icon_fetcher() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        // Test data is written straight to the database, outside recorded changes.
        let _setup = crate::activity::Scope::enter();
        lib.seed_fake_library(5).unwrap();
        let exe = tmp.path().join("x.exe");
        std::fs::write(&exe, b"").unwrap();
        let game = lib
            .add_manual_game(&NewManualGame {
                name: Some("A".into()),
                executable: exe.display().to_string(),
                args: None,
                working_dir: None,
                cover_image: None,
            })
            .unwrap();
        assert_eq!(
            lib.missing_icon_ids().unwrap(),
            [game.id],
            "fake games skipped"
        );
        lib.db
            .set_icon_path(game.id, Some("images/icons/a.png"))
            .unwrap();
        assert!(lib.missing_icon_ids().unwrap().is_empty());
    }

    #[test]
    fn new_cover_drops_only_icons_made_from_the_old_cover() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        // Test data is written straight to the database, outside recorded changes.
        let _setup = crate::activity::Scope::enter();
        let exe = tmp.path().join("x.exe");
        std::fs::write(&exe, b"").unwrap();
        let add = |name: &str| {
            lib.add_manual_game(&NewManualGame {
                name: Some(name.into()),
                executable: exe.display().to_string(),
                args: None,
                working_dir: None,
                cover_image: None,
            })
            .unwrap()
        };
        let (cover_icon, own_icon) = (add("A"), add("B"));
        for (game, from_cover) in [(&cover_icon, true), (&own_icon, false)] {
            let rel = lib
                .images
                .store_image(ImageKind::Icon, game.id, "png", b"icon")
                .unwrap();
            lib.db.set_icon_path(game.id, Some(&rel)).unwrap();
            if from_cover {
                lib.db
                    .set_extra_value(
                        game.id,
                        crate::images::ICON_FROM_COVER_KEY,
                        Some(serde_json::Value::Bool(true)),
                    )
                    .unwrap();
            }
        }
        let img = tmp.path().join("i.png");
        std::fs::write(&img, b"png").unwrap();
        let a = lib.set_cover(cover_icon.id, Some(&img)).unwrap();
        assert!(
            a.icon_path.is_none(),
            "icon cut from the old cover is dropped"
        );
        assert!(a.extra.get(crate::images::ICON_FROM_COVER_KEY).is_none());
        let b = lib.set_cover(own_icon.id, Some(&img)).unwrap();
        assert!(b.icon_path.is_some(), "store/executable icons stay");
    }

    #[test]
    fn remove_and_cover_management() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        let exe = tmp.path().join("x.exe");
        std::fs::write(&exe, b"").unwrap();
        let game = lib
            .add_manual_game(&NewManualGame {
                name: Some("X".into()),
                executable: exe.display().to_string(),
                args: None,
                working_dir: None,
                cover_image: None,
            })
            .unwrap();
        assert!(game.cover_path.is_none());
        let img = tmp.path().join("i.png");
        std::fs::write(&img, b"png").unwrap();
        assert!(
            lib.set_cover(game.id, Some(&img))
                .unwrap()
                .cover_path
                .is_some()
        );
        assert!(lib.set_cover(game.id, None).unwrap().cover_path.is_none());
        lib.remove_game(game.id, false).unwrap();
        assert!(matches!(
            lib.get_game(game.id),
            Err(CoreError::GameNotFound(_))
        ));
    }

    #[test]
    fn seed_inserts_requested_count() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        assert_eq!(lib.seed_fake_library(250).unwrap(), 250);
        assert_eq!(lib.database().count_games().unwrap(), 250);
    }

    #[test]
    fn install_folder_is_the_games_install_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let (lib, _) = library(tmp.path(), ProviderRegistry::new());
        // Test data is written straight to the database, outside recorded changes.
        let _setup = crate::activity::Scope::enter();
        let mut known = ImportedGame::installed("1", "Known");
        known.install_dir = Some(r"C:\Games\Known".into());
        let unknown = ImportedGame::installed("2", "Unknown");
        lib.database()
            .upsert_imported("steam", &[known, unknown], Utc::now())
            .unwrap();
        let games = lib.list_games(&GameQuery::default()).unwrap();
        let id = |name: &str| games.iter().find(|g| g.name == name).unwrap().id;
        assert_eq!(
            lib.install_folder(id("Known")).unwrap(),
            std::path::PathBuf::from(r"C:\Games\Known")
        );
        assert!(lib.install_folder(id("Unknown")).is_err());
    }
}

#[cfg(test)]
mod scan_count_tests {
    use super::*;

    #[test]
    fn waits_until_the_last_scan_ends() {
        let count = Arc::new(ScanCount::default());
        assert!(count.wait_idle(Duration::ZERO));
        let outer = count.enter();
        let inner = count.enter();
        assert!(!count.wait_idle(Duration::from_millis(10)));
        drop(inner);
        assert!(!count.wait_idle(Duration::from_millis(10)));
        let waiter = {
            let count = Arc::clone(&count);
            std::thread::spawn(move || count.wait_idle(Duration::from_secs(10)))
        };
        drop(outer);
        assert!(waiter.join().unwrap());
    }
}
