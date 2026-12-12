use std::collections::HashSet;
use std::sync::mpsc::{self};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;
use uuid::Uuid;

use crate::activity::RunBatches;
use crate::db::Database;
use crate::events::{CoreEvent, EventBus, WorkQueue};
use crate::images::igdb::{CHECKED_KEY as IGDB_CHECKED_KEY, Igdb};
use crate::images::steamgriddb::SteamGridDb;
use crate::images::{ImageCache, ImageKind};
use crate::metadata::MetadataResolver;
use crate::model::{GameMetadata, IGDB_SOURCE};
use crate::providers::{ImageCandidate, LibraryProvider, ProviderRegistry};

use super::artwork::fetch_icon;
use super::metadata::{MetadataShared, fetch_igdb};
use super::*;
use crate::db::NewGameRecord;
use crate::model::ImportedGame;
use crate::paths::DataPaths;
use crate::providers::ProviderError;

struct LocalCovers(std::path::PathBuf);
impl LibraryProvider for LocalCovers {
    fn id(&self) -> &str {
        "local"
    }
    fn name(&self) -> &str {
        "Local"
    }
    fn icon_svg(&self) -> &'static str {
        "<svg/>"
    }
    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        Ok(vec![])
    }
    fn cover_candidates(&self, id: &str) -> Vec<ImageCandidate> {
        vec![
            ImageCandidate::File(self.0.join("missing.jpg")),
            ImageCandidate::File(self.0.join(format!("{id}.bin"))),
        ]
    }
}

#[test]
fn detects_image_types() {
    assert_eq!(image_extension(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
    assert_eq!(image_extension(b"\x89PNG\r\n"), Some("png"));
    assert_eq!(image_extension(b"RIFF\0\0\0\0WEBPVP8"), Some("webp"));
    assert_eq!(image_extension(b"<html>"), None);
    assert_eq!(image_extension(b""), None);
}

#[test]
fn fetches_first_valid_local_candidate_once() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(tmp.path().join("data"));
    paths.ensure_dirs().unwrap();
    let covers = tmp.path().join("covers");
    std::fs::create_dir_all(&covers).unwrap();
    std::fs::write(covers.join("1.bin"), [0xFF, 0xD8, 0xFF, 0xE0, 1, 2]).unwrap();
    std::fs::write(covers.join("2.bin"), b"not an image").unwrap();

    let db = Arc::new(Database::open_in_memory().unwrap());
    let mk = |id: &str| {
        db.insert_game(
            &NewGameRecord {
                name: id.into(),
                source: "local".into(),
                source_game_id: Some(id.into()),
                ..Default::default()
            },
            Utc::now(),
        )
        .unwrap()
    };
    let (g1, g2) = (mk("1"), mk("2"));
    let mut providers = ProviderRegistry::new();
    providers.register(Arc::new(LocalCovers(covers)));
    let fetcher = CoverFetcher::new(
        db.clone(),
        ImageCache::new(paths),
        providers,
        EventBus::new(),
        SteamGridDb::new(None),
        2,
    );
    let job = |g: &crate::model::Game| CoverJob {
        game_id: g.id,
        source: "local".into(),
        source_game_id: g.source_game_id.clone(),
        force: false,
        by: crate::activity::Actor::app(),
    };
    assert_eq!(fetcher.enqueue([job(&g1), job(&g2)]), 2);
    assert_eq!(
        fetcher.enqueue([job(&g1)]),
        0,
        "not retried in the same run"
    );

    let start = Instant::now();
    while db.get_game(g1.id).unwrap().cover_path.is_none() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        db.get_game(g1.id).unwrap().cover_path.unwrap(),
        format!("images/covers/{}.jpg", g1.id)
    );
    std::thread::sleep(Duration::from_millis(50));
    assert!(db.get_game(g2.id).unwrap().cover_path.is_none());
}

#[test]
fn fake_games_are_skipped_even_when_queued() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(tmp.path().join("data"));
    paths.ensure_dirs().unwrap();
    let covers = tmp.path().join("covers");
    std::fs::create_dir_all(&covers).unwrap();
    std::fs::write(covers.join("1.bin"), [0xFF, 0xD8, 0xFF, 0xE0, 1, 2]).unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let mk = |source: &str| {
        db.insert_game(
            &NewGameRecord {
                name: source.into(),
                source: source.into(),
                source_game_id: Some("1".into()),
                ..Default::default()
            },
            Utc::now(),
        )
        .unwrap()
    };
    let (fake, real) = (mk(crate::seed::FAKE_SOURCE), mk("local"));
    let mut providers = ProviderRegistry::new();
    providers.register(Arc::new(LocalCovers(covers)));
    let fetcher = CoverFetcher::new(
        db.clone(),
        ImageCache::new(paths),
        providers,
        EventBus::new(),
        SteamGridDb::new(None),
        1,
    );
    // Both jobs point at a provider with a cover; only the real game gets it.
    let job = |g: &crate::model::Game| CoverJob {
        game_id: g.id,
        source: "local".into(),
        source_game_id: Some("1".into()),
        force: false,
        by: crate::activity::Actor::app(),
    };
    fetcher.enqueue([job(&fake), job(&real)]);
    let start = Instant::now();
    while db.get_game(real.id).unwrap().cover_path.is_none() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(db.get_game(fake.id).unwrap().cover_path.is_none());
}

struct MetaStore(std::path::PathBuf);
impl LibraryProvider for MetaStore {
    fn id(&self) -> &str {
        "meta"
    }
    fn name(&self) -> &str {
        "Meta"
    }
    fn icon_svg(&self) -> &'static str {
        "<svg/>"
    }
    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        Ok(vec![])
    }
    fn metadata(&self, id: &str) -> Result<Option<GameMetadata>, ProviderError> {
        match id {
            "1" => Ok(Some(GameMetadata {
                description: Some("A game.".into()),
                genres: vec!["Puzzle".into()],
                ..Default::default()
            })),
            "2" => Ok(None),
            _ => Err(ProviderError::Network("offline".into())),
        }
    }
    fn background_candidates(&self, _id: &str) -> Vec<ImageCandidate> {
        vec![ImageCandidate::File(self.0.clone())]
    }
    fn logo_candidates(&self, _id: &str) -> Vec<ImageCandidate> {
        vec![ImageCandidate::File(self.0.clone())]
    }
}

#[test]
fn fetches_metadata_background_and_logo() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(tmp.path().join("data"));
    paths.ensure_dirs().unwrap();
    let bg = tmp.path().join("bg.png");
    std::fs::write(&bg, b"\x89PNG\r\n\x1a\n").unwrap();

    let db = Arc::new(Database::open_in_memory().unwrap());
    let mk = |id: &str| {
        db.insert_game(
            &NewGameRecord {
                name: id.into(),
                source: "meta".into(),
                source_game_id: Some(id.into()),
                ..Default::default()
            },
            Utc::now(),
        )
        .unwrap()
    };
    let games = [mk("1"), mk("2"), mk("3")];
    let mut providers = ProviderRegistry::new();
    providers.register(Arc::new(MetaStore(bg)));
    let fetcher = MetadataFetcher::new(
        db.clone(),
        ImageCache::new(paths),
        providers,
        EventBus::new(),
        SteamGridDb::new(None),
        Igdb::new(None, None),
        MetadataResolver::new(db.clone(), &ProviderRegistry::new(), Default::default()),
        Duration::ZERO,
    );
    let jobs = games.iter().map(|g| MetadataJob {
        game_id: g.id,
        source: "meta".into(),
        source_game_id: g.source_game_id.clone(),
        igdb: false,
        force: false,
        by: crate::activity::Actor::app(),
    });
    assert_eq!(fetcher.enqueue(jobs), 3);

    let start = Instant::now();
    while db.get_game(games[2].id).unwrap().logo_path.is_none() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(10));
    }
    let g1 = db.get_game(games[0].id).unwrap();
    assert_eq!(g1.description.as_deref(), Some("A game."));
    assert_eq!(g1.genres, vec!["Puzzle".to_string()]);
    assert!(g1.background_path.is_some());
    assert!(
        g1.logo_path.is_some(),
        "the store's logo is stored after the background"
    );
    let g2 = db.get_game(games[1].id).unwrap();
    assert!(
        g2.metadata_updated_at.is_some(),
        "no data still marks checked"
    );
    let g3 = db.get_game(games[2].id).unwrap();
    assert!(g3.metadata_updated_at.is_none(), "errors are retried later");
}

/// Answers every metadata request with the same game and counts the requests.
struct CountingStore(std::sync::atomic::AtomicUsize);
impl LibraryProvider for CountingStore {
    fn id(&self) -> &str {
        "count"
    }
    fn name(&self) -> &str {
        "Count"
    }
    fn icon_svg(&self) -> &'static str {
        "<svg/>"
    }
    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        Ok(vec![])
    }
    fn metadata(&self, _id: &str) -> Result<Option<GameMetadata>, ProviderError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(None)
    }
}

#[test]
fn automatic_jobs_skip_sites_already_read_until_forced() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(tmp.path().join("data"));
    paths.ensure_dirs().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let game = db
        .insert_game(
            &NewGameRecord {
                name: "Delisted".into(),
                source: "count".into(),
                source_game_id: Some("7".into()),
                ..Default::default()
            },
            Utc::now(),
        )
        .unwrap();
    let store = Arc::new(CountingStore(std::sync::atomic::AtomicUsize::new(0)));
    let mut providers = ProviderRegistry::new();
    providers.register(store.clone());
    let fetcher = MetadataFetcher::new(
        db.clone(),
        ImageCache::new(paths),
        providers,
        EventBus::new(),
        SteamGridDb::new(None),
        Igdb::new(None, None),
        MetadataResolver::new(db.clone(), &ProviderRegistry::new(), Default::default()),
        Duration::ZERO,
    );
    let job = |force: bool| MetadataJob {
        game_id: game.id,
        source: "count".into(),
        source_game_id: Some("7".into()),
        igdb: true,
        force,
        by: crate::activity::Actor::app(),
    };
    let asked = || store.0.load(std::sync::atomic::Ordering::SeqCst);
    let wait_for = |count: usize| {
        let start = Instant::now();
        while asked() < count || !fetcher.shared.queued.lock().unwrap().is_empty() {
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(10));
        }
    };

    fetcher.enqueue([job(false)]);
    wait_for(1);
    fetcher.enqueue([job(false)]);
    wait_for(1);
    assert_eq!(asked(), 1, "the store's answer (none) is remembered");

    // The game's marker was cleared although the store's answer is kept (libraries from
    // before sign-in also dropped the answer): the skipped job marks the game checked, so it
    // is not queued again on every sync.
    db.conn()
        .execute("UPDATE games SET metadata_updated_at = NULL", [])
        .unwrap();
    fetcher.enqueue([job(false)]);
    wait_for(1);
    assert_eq!(asked(), 1);
    assert!(
        db.get_game(game.id).unwrap().metadata_updated_at.is_some(),
        "marked checked again"
    );

    fetcher.enqueue([job(true)]);
    wait_for(2);
    assert_eq!(asked(), 2, "a manual refresh asks again");
}

struct IconStore(std::path::PathBuf);
impl LibraryProvider for IconStore {
    fn id(&self) -> &str {
        "icons"
    }
    fn name(&self) -> &str {
        "Icons"
    }
    fn icon_svg(&self) -> &'static str {
        "<svg/>"
    }
    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        Ok(vec![])
    }
    fn icon_candidates(&self, id: &str) -> Vec<ImageCandidate> {
        vec![
            ImageCandidate::File(self.0.join("missing.png")),
            // Wide images are not icons and are skipped.
            ImageCandidate::File(self.0.join("wide.png")),
            ImageCandidate::File(self.0.join(format!("{id}.png"))),
        ]
    }
}

fn png_bytes(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(w, h, image::Rgb(rgb))
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

#[test]
fn icon_jobs_use_the_store_icon_then_the_cover_and_retry_without_a_cover() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(tmp.path().join("data"));
    paths.ensure_dirs().unwrap();
    let src = tmp.path().join("icons");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("1.png"), png_bytes(64, 64, [200, 30, 30])).unwrap();
    std::fs::write(src.join("wide.png"), png_bytes(200, 50, [0, 0, 0])).unwrap();

    let db = Arc::new(Database::open_in_memory().unwrap());
    let images = ImageCache::new(paths);
    let mk = |id: &str, source: &str, source_id: Option<&str>| {
        db.insert_game(
            &NewGameRecord {
                name: id.into(),
                source: source.into(),
                source_game_id: source_id.map(str::to_string),
                ..Default::default()
            },
            Utc::now(),
        )
        .unwrap()
    };
    let from_store = mk("store", "icons", Some("1"));
    let from_cover = mk("cover", "manual", None);
    let nothing = mk("nothing", "manual", None);
    let rel = images
        .store_image(
            ImageKind::Cover,
            from_cover.id,
            "png",
            &png_bytes(40, 60, [10, 200, 10]),
        )
        .unwrap();
    db.set_cover_path(from_cover.id, Some(&rel)).unwrap();

    let mut providers = ProviderRegistry::new();
    providers.register(Arc::new(IconStore(src)));
    let events = EventBus::new();
    let (tx, rx) = mpsc::sync_channel(4096);
    events.subscribe(move |event| {
        let _ = tx.send(event.clone());
    });
    let fetcher = MetadataFetcher::new(
        db.clone(),
        images.clone(),
        providers,
        events,
        SteamGridDb::new(None),
        Igdb::new(None, None),
        MetadataResolver::new(db.clone(), &ProviderRegistry::new(), Default::default()),
        Duration::ZERO,
    );
    let ids = [from_store.id, from_cover.id, nothing.id];
    assert_eq!(
        fetcher.enqueue_icons([ids[0], ids[1], ids[2], ids[0]]),
        3,
        "queued once"
    );

    let start = Instant::now();
    loop {
        let done = |id| db.get_game(id).unwrap().icon_path.is_some();
        let forgotten = !fetcher
            .shared
            .icons_seen
            .lock()
            .unwrap()
            .contains(&nothing.id);
        if done(from_store.id) && done(from_cover.id) && forgotten {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "icons were not made"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let pixel = |id: Uuid| {
        let rel = db.get_game(id).unwrap().icon_path.unwrap();
        assert_eq!(rel, format!("images/icons/{id}.png"));
        let img = image::open(images.resolve(&rel).unwrap())
            .unwrap()
            .to_rgba8();
        assert_eq!(img.dimensions(), (32, 32));
        img.get_pixel(16, 16).0
    };
    assert_eq!(pixel(from_store.id), [200, 30, 30, 255]);
    assert_eq!(pixel(from_cover.id), [10, 200, 10, 255]);
    assert!(db.get_game(nothing.id).unwrap().icon_path.is_none());
    // Nothing to make an icon of, and no cover yet: asking again later is allowed.
    assert_eq!(fetcher.enqueue_icons([nothing.id]), 1);
    // Only the icon cut from the cover is marked, so only it follows a new cover.
    let marked = |id| {
        db.get_game(id)
            .unwrap()
            .extra
            .get(super::super::ICON_FROM_COVER_KEY)
            .is_some()
    };
    assert!(marked(from_cover.id));
    assert!(!marked(from_store.id));
    let changed = std::iter::from_fn(|| rx.try_recv().ok())
        .filter(|e| matches!(e, CoreEvent::GamesChanged { .. }))
        .count();
    assert!(changed >= 2, "icons announce themselves");
}

#[test]
fn pending_jobs_report_new_work_the_end_and_throttled_progress() {
    let events = EventBus::new();
    let (tx, rx) = mpsc::sync_channel(4096);
    events.subscribe(move |event| {
        if let CoreEvent::BackgroundWork { queue, pending } = event {
            let _ = tx.send((*queue, *pending));
        }
    });
    let pending = PendingJobs::new(WorkQueue::Covers);
    pending.added(&events, 0);
    pending.added(&events, 1);
    pending.added(&events, 2);
    pending.finished(&events);
    pending.finished(&events);
    pending.finished(&events);
    pending.finished(&events);
    let sent: Vec<_> = rx.try_iter().collect();
    // Every addition (1, 3); 2 and 1 fall inside the throttle window, 0 (done) always; a
    // stray extra `finished` stays at 0.
    assert_eq!(
        sent,
        [
            (WorkQueue::Covers, 1),
            (WorkQueue::Covers, 3),
            (WorkQueue::Covers, 0),
            (WorkQueue::Covers, 0)
        ]
    );
    // After the interval the next count goes out again.
    pending.added(&events, 3);
    pending.finished(&events);
    std::thread::sleep(PROGRESS_INTERVAL);
    pending.finished(&events);
    pending.finished(&events);
    let sent: Vec<u32> = rx.try_iter().map(|(_, n)| n).collect();
    assert_eq!(sent, [3, 1, 0]);
}

#[test]
fn a_deleted_icon_file_is_made_again() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(tmp.path().join("data"));
    paths.ensure_dirs().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let images = ImageCache::new(paths);
    let game = db
        .insert_game(
            &NewGameRecord {
                name: "g".into(),
                source: "manual".into(),
                ..Default::default()
            },
            Utc::now(),
        )
        .unwrap();
    let cover = images
        .store_image(
            ImageKind::Cover,
            game.id,
            "png",
            &png_bytes(60, 90, [1, 2, 3]),
        )
        .unwrap();
    db.set_cover_path(game.id, Some(&cover)).unwrap();
    let shared = MetadataShared {
        db: db.clone(),
        images: images.clone(),
        providers: ProviderRegistry::new(),
        events: EventBus::new(),
        artwork: SteamGridDb::new(None),
        igdb: Igdb::new(None, None),
        hltb: None,
        resolver: MetadataResolver::new(db.clone(), &ProviderRegistry::new(), Default::default()),
        http: http_agent(),
        interval: Duration::ZERO,
        queued: Mutex::new(HashSet::new()),
        icons_seen: Mutex::new(HashSet::new()),
        pending: PendingJobs::new(WorkQueue::Details),
        runs: RunBatches::default(),
    };
    assert!(fetch_icon(&shared, game.id));
    assert!(
        !fetch_icon(&shared, game.id),
        "present icons are left alone"
    );
    let rel = db.get_game(game.id).unwrap().icon_path.unwrap();
    std::fs::remove_file(images.resolve(&rel).unwrap()).unwrap();
    assert!(fetch_icon(&shared, game.id));
    assert!(images.resolve(&rel).is_some());
}

/// A store that has metadata for "has", none for "none" and fails for "err".
struct PartialStore;
impl LibraryProvider for PartialStore {
    fn id(&self) -> &str {
        "partial"
    }
    fn name(&self) -> &str {
        "Partial"
    }
    fn icon_svg(&self) -> &'static str {
        "<svg/>"
    }
    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        Ok(vec![])
    }
    fn metadata(&self, id: &str) -> Result<Option<GameMetadata>, ProviderError> {
        match id {
            "has" => Ok(Some(GameMetadata {
                description: Some("From the store.".into()),
                ..Default::default()
            })),
            "none" => Ok(None),
            _ => Err(ProviderError::Network("offline".into())),
        }
    }
}

#[test]
fn jobs_of_linked_manual_games_ask_the_linked_store() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(tmp.path().join("data"));
    paths.ensure_dirs().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let game = db
        .insert_game(
            &NewGameRecord {
                name: "my.exe".into(),
                source: "manual".into(),
                ..Default::default()
            },
            Utc::now(),
        )
        .unwrap();
    // A by-name IGDB guess from before the link.
    let guess = GameMetadata {
        description: Some("Another game.".into()),
        ..Default::default()
    };
    db.set_source_metadata(game.id, IGDB_SOURCE, Some(&guess), Utc::now())
        .unwrap();
    // Linked after its by-name job was queued: the job still says "manual".
    let link = serde_json::json!({ "source": "partial", "id": "has", "name": "Has" });
    db.set_extra_value(game.id, crate::model::METADATA_LINK_KEY, Some(link))
        .unwrap();
    let mut providers = ProviderRegistry::new();
    providers.register(Arc::new(PartialStore));
    let fetcher = MetadataFetcher::new(
        db.clone(),
        ImageCache::new(paths),
        providers,
        EventBus::new(),
        SteamGridDb::new(None),
        // Configured, but never reached: no requests may be made.
        Igdb::with_endpoints(
            Some("id".into()),
            Some("secret".into()),
            Duration::ZERO,
            "http://127.0.0.1:9/token".into(),
            "http://127.0.0.1:9/games".into(),
        ),
        MetadataResolver::new(db.clone(), &ProviderRegistry::new(), Default::default()),
        Duration::ZERO,
    );
    fetcher.enqueue([MetadataJob {
        game_id: game.id,
        source: "manual".into(),
        source_game_id: None,
        igdb: true,
        force: true,
        by: crate::activity::Actor::app(),
    }]);
    let start = Instant::now();
    while !fetcher.shared.queued.lock().unwrap().is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "job did not finish"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        db.source_checked(game.id, IGDB_SOURCE).unwrap().is_none(),
        "guess dropped"
    );
    let stored = db.source_metadata(game.id, "partial").unwrap().unwrap();
    assert_eq!(stored.description.as_deref(), Some("From the store."));
    let game = db.get_game(game.id).unwrap();
    assert_eq!(game.description.as_deref(), Some("From the store."));
}

const IGDB_TOKEN: &str = r#"{"access_token":"t","expires_in":3600,"token_type":"bearer"}"#;
const IGDB_ALPHA: &str = r#"[{"id":1,"name":"Alpha","summary":"From IGDB.",
    "first_release_date":1431993600,"genres":[{"name":"Puzzle"}],
    "involved_companies":[{"developer":true,"publisher":false,"company":{"name":"Dev Co"}}]}]"#;
const IGDB_GAMMA: &str = r#"[{"id":2,"name":"Gamma","summary":"IGDB text.",
    "genres":[{"name":"Strategy"}],"involved_companies":[]}]"#;

#[test]
fn store_and_igdb_answers_are_stored_as_sources() {
    use super::super::igdb::test_server::serve;
    let tmp = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(tmp.path().join("data"));
    paths.ensure_dirs().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let mk = |name: &str, source: &str, id: Option<&str>| {
        db.insert_game(
            &NewGameRecord {
                name: name.into(),
                source: source.into(),
                source_game_id: id.map(str::to_string),
                ..Default::default()
            },
            Utc::now(),
        )
        .unwrap()
    };
    // Queue order is request order.
    let none = mk("Alpha", "partial", Some("none"));
    let manual = mk("Beta", "manual", None);
    let has = mk("Gamma", "partial", Some("has"));
    let err = mk("Delta", "partial", Some("err"));

    // Token, then per game IGDB is asked about a search and, for a hit, its time to beat.
    let server = serve(vec![
        (200, IGDB_TOKEN),
        (200, IGDB_ALPHA),
        (200, r#"[{"hastily":3600,"normally":7200}]"#),
        (200, "[]"),
        (200, IGDB_GAMMA),
        (200, "[]"),
    ]);
    let igdb = Igdb::with_endpoints(
        Some("id".into()),
        Some("secret".into()),
        Duration::ZERO,
        format!("{}/token", server.base),
        format!("{}/games", server.base),
    );
    let mut providers = ProviderRegistry::new();
    providers.register(Arc::new(PartialStore));
    let fetcher = MetadataFetcher::new(
        db.clone(),
        ImageCache::new(paths),
        providers,
        EventBus::new(),
        SteamGridDb::new(None),
        igdb,
        MetadataResolver::new(db.clone(), &ProviderRegistry::new(), Default::default()),
        Duration::ZERO,
    );
    let jobs = [&none, &manual, &has, &err].map(|g| MetadataJob {
        game_id: g.id,
        source: g.source.clone(),
        source_game_id: g.source_game_id.clone(),
        igdb: g.id != err.id,
        force: false,
        by: crate::activity::Actor::app(),
    });
    assert_eq!(fetcher.enqueue(jobs), 4);

    let start = Instant::now();
    while !fetcher.shared.queued.lock().unwrap().is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "jobs did not finish"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let none = db.get_game(none.id).unwrap();
    assert_eq!(none.description.as_deref(), Some("From IGDB."));
    assert_eq!(none.developers, vec!["Dev Co".to_string()]);
    assert_eq!(none.genres, vec!["Puzzle".to_string()]);
    assert_eq!(none.release_date.as_deref(), Some("2015-05-19"));
    assert_eq!(none.time_to_beat.as_ref().and_then(|t| t.extra), Some(7200));
    assert!(none.metadata_updated_at.is_some());
    assert!(none.extra.get(IGDB_CHECKED_KEY).is_none());

    let manual = db.get_game(manual.id).unwrap();
    assert!(manual.description.is_none());
    assert!(
        manual.extra.get(IGDB_CHECKED_KEY).is_some(),
        "no IGDB data is remembered"
    );

    // Both answered: IGDB comes first by default, the store's text stays stored.
    let has = db.get_game(has.id).unwrap();
    assert_eq!(has.description.as_deref(), Some("IGDB text."));
    assert_eq!(has.field_sources["description"], "igdb");
    assert_eq!(has.genres, vec!["Strategy".to_string()]);
    assert_eq!(
        db.source_metadata(has.id, "partial")
            .unwrap()
            .and_then(|m| m.description)
            .as_deref(),
        Some("From the store.")
    );
    let err = db.get_game(err.id).unwrap();
    assert!(
        err.metadata_updated_at.is_none(),
        "store errors are retried"
    );
    assert_eq!(server.requests.lock().unwrap().len(), 6);
}

#[test]
fn igdb_errors_are_not_remembered_and_unconfigured_igdb_is_skipped() {
    use super::super::igdb::test_server::serve;
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let game = db
        .insert_game(
            &NewGameRecord {
                name: "Alpha".into(),
                source: "manual".into(),
                ..Default::default()
            },
            Utc::now(),
        )
        .unwrap();
    let shared_with = |igdb: Igdb| MetadataShared {
        db: db.clone(),
        images: ImageCache::new(DataPaths::new(tmp.path())),
        providers: ProviderRegistry::new(),
        events: EventBus::new(),
        artwork: SteamGridDb::new(None),
        igdb,
        hltb: None,
        resolver: MetadataResolver::new(db.clone(), &ProviderRegistry::new(), Default::default()),
        http: http_agent(),
        interval: Duration::ZERO,
        queued: Mutex::new(HashSet::new()),
        icons_seen: Mutex::new(HashSet::new()),
        pending: PendingJobs::new(WorkQueue::Details),
        runs: RunBatches::default(),
    };
    let marked = || {
        db.get_game(game.id)
            .unwrap()
            .extra
            .get(IGDB_CHECKED_KEY)
            .is_some()
    };

    assert!(!fetch_igdb(&shared_with(Igdb::new(None, None)), game.id));
    assert!(!marked(), "not configured: nothing recorded");

    let server = serve(vec![
        (200, IGDB_TOKEN),
        (429, "{}"),
        (200, IGDB_ALPHA),
        (200, "[]"),
    ]);
    let igdb = Igdb::with_endpoints(
        Some("id".into()),
        Some("secret".into()),
        Duration::ZERO,
        format!("{}/token", server.base),
        format!("{}/games", server.base),
    );
    let shared = shared_with(igdb);
    assert!(!fetch_igdb(&shared, game.id));
    assert!(!marked(), "a rate limit is retried later");
    assert!(fetch_igdb(&shared, game.id), "the retry succeeds");
    assert_eq!(
        db.source_metadata(game.id, IGDB_SOURCE)
            .unwrap()
            .and_then(|m| m.description)
            .as_deref(),
        Some("From IGDB.")
    );
}
