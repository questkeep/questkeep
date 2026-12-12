//! `Library`: the facade the Tauri shell talks to. Wires database, providers, images and events.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::{Local, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::activity::{ActivityLog, Actor, Change, EntryKind, NewEntry, reason};
use crate::auth::TokenStore;
use crate::backup::{self, BackupRun};
use crate::db::{Database, NewGameRecord, playtime_by_day};
use crate::error::{CoreError, Result};
use crate::events::{CoreEvent, EventBus};
use crate::images::{Igdb, ImageCache, ImageKind, SteamGridDb};
use crate::live::LiveData;
use crate::metadata::MetadataResolver;
use crate::model::{
    Achievements, BulkChange, Game, GameListItem, GameNews, GameQuery, GameUpdate, GroupBy,
    GroupMerge, GroupMergeMember, HLTB_SOURCE, IGDB_SOURCE, ImportExclusion, KindFilter, ListField,
    MANUAL_SOURCE, NewManualGame, PlayAction, SetupState, StartPage, TriState, ValueCount,
    display_name_from_path, set_ignored_prefixes,
};
use crate::paths::DataPaths;
use crate::providers::{ProviderInfo, ProviderRegistry};
use crate::settings::{Settings, SettingsStore};
use crate::tray::{self, TrayGames};

mod accounts;
mod backups;
mod categories;
mod combine;
mod edit;
mod installs;
mod metadata;
mod sessions;
mod shortcuts;
mod sync;
#[cfg(test)]
mod tests;
mod tools;
mod views;

pub use installs::AddGameWatches;
pub use shortcuts::ShortcutResult;
pub use sync::SyncTrigger;

use backups::note_restored_backup;
use installs::run_store_action;
use sync::ScanCount;

/// Built-in stores that became plugins: store id, registry plugin id, store name. The plugin keeps
/// the store id, so the library's games match it again once installed.
const MOVED_TO_PLUGINS: &[(&str, &str, &str)] = &[("prism", "prism", "Prism Launcher")];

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
            Err(err) => {
                tracing::error!(
                    target: "activity",
                    source = "app",
                    kind = "restoreFailed",
                    "could not restore the backup: {err}"
                );
                // Halfway through, the library files may be set aside: opening would start an
                // empty library. The next start goes on with the swap.
                if backup::restore_unfinished(&paths) {
                    return Err(err);
                }
            }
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
        let settings = self.settings.load();
        let mut posted = Vec::new();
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
            posted.push(store);
        }
        if posted.is_empty() {
            return;
        }
        let remembered = self.settings.update(|settings| {
            for store in posted {
                if !settings.moved_store_notices.iter().any(|s| s == store) {
                    settings.moved_store_notices.push(store.into());
                }
            }
        });
        if let Err(err) = remembered {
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
        let before = self
            .settings
            .update(|current| std::mem::replace(current, settings.clone()).activity)?;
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
        self.settings.update(|settings| {
            if cleaned.is_empty() {
                settings.group_merges.remove(&key);
            } else {
                settings.group_merges.insert(key, cleaned);
            }
            settings.group_merges.clone()
        })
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

    /// The games of `query` as the grid and the list show them (see [`GameListItem`]); with
    /// `ids`, only those library entries (or the entries holding those copies) that match.
    /// Image paths are made absolute without checking the files: the UI falls back on a picture
    /// that fails to load, and a list of thousands of games skips thousands of file checks.
    pub fn list_game_items(
        &self,
        query: &GameQuery,
        ids: Option<&[Uuid]>,
    ) -> Result<Vec<GameListItem>> {
        let absolute = |p: Option<String>| p.map(|p| self.paths.absolute(&p).display().to_string());
        Ok(self
            .db
            .list_matching(query, ids)?
            .into_iter()
            .map(|mut game| {
                game.cover_path = absolute(game.cover_path.take());
                game.icon_path = absolute(game.icon_path.take());
                game.background_path = absolute(game.background_path.take());
                game.logo_path = absolute(game.logo_path.take());
                GameListItem::from(game)
            })
            .collect())
    }

    /// The library entry holding this store game (its own row or a combined copy), hidden ones
    /// included.
    pub fn find_store_game(&self, source: &str, source_game_id: &str) -> Result<Option<Uuid>> {
        self.db.find_store_entry(source, source_game_id)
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
        run_store_action(&action, &crate::platform::UriPolicy::store(&*provider))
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
        self.events
            .publish(CoreEvent::ImagesChanged { ids: vec![id] });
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
        for id in ids.iter().chain(&copies) {
            self.live.forget(*id);
        }
        if !ids.is_empty() {
            self.events
                .publish(CoreEvent::GamesRemoved { ids: ids.to_vec() });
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

    /// Dev tool: inserts `count` fake games to test performance.
    pub fn seed_fake_library(&self, count: usize) -> Result<usize> {
        let records = crate::seed::fake_games(count);
        let inserted = self.db.insert_many(&records, Utc::now())?;
        self.events
            .publish(CoreEvent::GamesChanged { ids: Vec::new() });
        Ok(inserted)
    }
}
