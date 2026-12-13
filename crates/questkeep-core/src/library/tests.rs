use std::collections::HashMap;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use uuid::Uuid;

use crate::auth::AccountStatus;
use crate::db::{Database, NewGameRecord};
use crate::error::{CoreError, Result};
use crate::events::{CoreEvent, EventBus};
use crate::images::{IGDB_CHECKED_KEY, ImageKind};
use crate::model::{
    ActionKind, CatalogHit, GameQuery, GroupBy, GroupMerge, GroupMergeMember, IGDB_SOURCE,
    ImportedGame, MANUAL_SOURCE, MetadataLink, NewManualGame, PlayAction, SetupState,
};
use crate::paths::DataPaths;
use crate::providers::{LibraryProvider, ProviderError, ProviderRegistry};
use questkeep_store_api::model::AddGameOption;

use super::installs::{is_https_url, with_extra_args};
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
    assert!(
        events
            .iter()
            .any(|e| matches!(e, CoreEvent::LibraryScanned { provider, .. } if provider == "fake"))
    );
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
        // Asked before the sync's recording turn: a slow store must not hold up edits.
        assert!(
            !crate::activity::in_scope(),
            "asked inside a recorded change"
        );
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
            .any(|e| matches!(e, CoreEvent::GamesRemoved { ids } if ids.contains(&epic)))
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
    assert!(lib.wait_for_new_games("dialog", &before, short, std::time::Duration::from_secs(5)));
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
    fn scan_owned(&self, config: &serde_json::Value) -> Result<Vec<ImportedGame>, ProviderError> {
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
            title: "Sign in to Account".into(),
            domains: Default::default(),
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
fn list_items_leave_out_long_texts_and_image_changes_are_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, seen) = library(tmp.path(), ProviderRegistry::new());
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
    let img = tmp.path().join("i.png");
    std::fs::write(&img, b"png").unwrap();
    seen.lock().unwrap().clear();
    let full = lib.set_cover(game.id, Some(&img)).unwrap();
    assert_eq!(
        *seen.lock().unwrap(),
        [
            CoreEvent::GamesChanged { ids: vec![game.id] },
            CoreEvent::ImagesChanged { ids: vec![game.id] },
        ]
    );
    // An edit without pictures reports no image change.
    seen.lock().unwrap().clear();
    lib.update_game(
        game.id,
        &crate::model::GameUpdate {
            favorite: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        *seen.lock().unwrap(),
        [CoreEvent::GamesChanged { ids: vec![game.id] }]
    );

    let items = lib
        .list_game_items(&GameQuery::default(), Some(&[game.id]))
        .unwrap();
    let [item] = &items[..] else {
        panic!("one item expected: {items:?}")
    };
    assert_eq!(item.cover_path, full.cover_path, "absolute like the game's");
    let json = serde_json::to_value(item).unwrap();
    for left_out in [
        "description",
        "notes",
        "links",
        "fieldSources",
        "extra",
        "playAction",
    ] {
        assert!(json.get(left_out).is_none(), "{left_out} is left out");
    }
    // A missing file still gets its path: the UI falls back when it fails to load.
    std::fs::remove_file(full.cover_path.as_deref().unwrap()).unwrap();
    let items = lib.list_game_items(&GameQuery::default(), None).unwrap();
    assert!(items[0].cover_path.is_some());
    assert!(lib.get_game(game.id).unwrap().cover_path.is_none());
}

#[test]
fn removing_games_sends_one_event_and_drops_their_cached_data() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, seen) = library(tmp.path(), ProviderRegistry::new());
    lib.seed_fake_library(3).unwrap();
    let ids: Vec<Uuid> = lib
        .list_games(&GameQuery::default())
        .unwrap()
        .iter()
        .map(|g| g.id)
        .collect();
    let cached = |id: &Uuid| {
        lib.paths
            .cache_dir()
            .join("achievements")
            .join(format!("{id}.json"))
    };
    std::fs::create_dir_all(cached(&ids[0]).parent().unwrap()).unwrap();
    for id in &ids {
        std::fs::write(cached(id), "{}").unwrap();
    }
    seen.lock().unwrap().clear();
    lib.remove_games(&ids[..2], false).unwrap();
    let removals: Vec<Vec<Uuid>> = seen
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            CoreEvent::GamesRemoved { ids } => Some(ids.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(removals, vec![ids[..2].to_vec()]);
    assert!(!cached(&ids[0]).exists() && !cached(&ids[1]).exists());
    assert!(cached(&ids[2]).exists(), "a kept game keeps its cache");
}

#[test]
fn a_store_game_is_found_by_its_store_id_also_as_a_combined_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let (lib, _) = library(tmp.path(), ProviderRegistry::new());
    let _setup = crate::activity::Scope::enter();
    let db = lib.database();
    db.upsert_imported(
        "steam",
        &[ImportedGame::installed("1", "Hades")],
        Utc::now(),
    )
    .unwrap();
    db.upsert_imported(
        "epic",
        &[ImportedGame::installed("e1", "Hades")],
        Utc::now(),
    )
    .unwrap();
    let mut app = ImportedGame::installed("app", "Tool");
    app.app = Some(true);
    db.upsert_imported(
        "epic",
        &[ImportedGame::installed("e1", "Hades"), app],
        Utc::now(),
    )
    .unwrap();
    let steam = lib.find_store_game("steam", "1").unwrap().unwrap();
    let epic = lib.find_store_game("epic", "e1").unwrap().unwrap();
    assert_ne!(steam, epic);
    db.combine_games(steam, &[epic]).unwrap();
    assert_eq!(lib.find_store_game("epic", "e1").unwrap(), Some(steam));
    assert_eq!(lib.find_store_game("steam", "1").unwrap(), Some(steam));
    assert_eq!(lib.find_store_game("steam", "e1").unwrap(), None);
    assert_eq!(
        lib.find_store_game("epic", "app").unwrap(),
        None,
        "apps are not games"
    );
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
