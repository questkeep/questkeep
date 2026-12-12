//! The metadata queue: one worker asks stores, IGDB and HowLongToBeat one game at a time,
//! measures install folders, then hands over to the artwork steps.

use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use chrono::Utc;
use uuid::Uuid;

use crate::activity::{Actor, ActorKind, RunBatches, reason};
use crate::db::Database;
use crate::events::{CoreEvent, EventBus, WorkQueue};
use crate::images::ImageCache;
use crate::images::hltb::Hltb;
use crate::images::igdb::{CHECKED_KEY as IGDB_CHECKED_KEY, Igdb, IgdbLookup};
use crate::images::steamgriddb::SteamGridDb;
use crate::metadata::MetadataResolver;
use crate::model::{GameKind, GameMetadata, HLTB_SOURCE, IGDB_SOURCE, MEASURED_SOURCE};
use crate::providers::ProviderRegistry;
use crate::seed::is_fake_source;

use super::artwork::{backfill_logo, fetch_background, fetch_icon, fetch_logo};
use super::{PendingJobs, http_agent};

/// One game whose metadata (and background) should be fetched: from its store, or, when the
/// store has none (or the game has no store), from IGDB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataJob {
    pub game_id: Uuid,
    pub source: String,
    /// `None`: the store is not asked (manual games, or the store was asked before).
    pub source_game_id: Option<String>,
    /// Ask IGDB about the game's library entry too.
    pub igdb: bool,
    /// Ask every site again (a manual refresh). Automatic jobs skip the sites that already
    /// answered for the game, whether they found something or not.
    pub force: bool,
    /// Who asked for it (the activity log's actor); Questkeep for automatic jobs.
    pub by: crate::activity::Actor,
}

pub(super) struct MetadataShared {
    pub(super) db: Arc<Database>,
    pub(super) images: ImageCache,
    pub(super) providers: ProviderRegistry,
    pub(super) events: EventBus,
    pub(super) artwork: SteamGridDb,
    pub(super) igdb: Igdb,
    /// Time to beat when IGDB has none; `None` in unit tests, which must not go online.
    pub(super) hltb: Option<Hltb>,
    pub(super) resolver: MetadataResolver,
    pub(super) http: ureq::Agent,
    pub(super) interval: Duration,
    /// Games waiting in the queue, so repeated enqueues don't pile up duplicates.
    pub(super) queued: Mutex<HashSet<Uuid>>,
    /// Games whose icon is queued or was already attempted in this run. A failed attempt for a
    /// game without a cover is forgotten, so it is retried once the cover exists.
    pub(super) icons_seen: Mutex<HashSet<Uuid>>,
    pub(super) pending: PendingJobs,
    /// The activity batches of the current run of the queue.
    pub(super) runs: RunBatches,
}

/// Work of the metadata worker.
enum Job {
    Metadata(MetadataJob),
    /// Make the game's tray icon.
    Icon(Uuid),
    /// Look for a logo once more (games of libraries from before logos, see
    /// [`LOGO_BACKFILL_KEY`]).
    Logo(Uuid),
}

/// `games.extra` key of games that still get one logo search: set by the migration that came
/// with logos, removed once the game was searched.
pub const LOGO_BACKFILL_KEY: &str = "logoBackfill";

/// Single-worker metadata queue. Like [`CoverFetcher`], closing it stops the worker after its
/// current job.
pub struct MetadataFetcher {
    sender: Mutex<Option<Sender<Job>>>,
    pub(super) shared: Arc<MetadataShared>,
}

impl MetadataFetcher {
    /// `interval` is the minimum time between two store requests.
    // One handle per shared service; a parameter struct would only move the list elsewhere.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Arc<Database>,
        images: ImageCache,
        providers: ProviderRegistry,
        events: EventBus,
        artwork: SteamGridDb,
        igdb: Igdb,
        resolver: MetadataResolver,
        interval: Duration,
    ) -> Self {
        let shared = Arc::new(MetadataShared {
            db,
            images,
            providers,
            events,
            artwork,
            igdb,
            hltb: (!cfg!(test)).then(Hltb::new),
            resolver,
            http: http_agent(),
            interval,
            queued: Mutex::new(HashSet::new()),
            icons_seen: Mutex::new(HashSet::new()),
            pending: PendingJobs::new(WorkQueue::Details),
            runs: RunBatches::default(),
        });
        #[expect(
            clippy::disallowed_methods,
            reason = "a work queue bounded by the library: each game is queued once per run, and \
                      a full bounded queue would block the scan that fills it"
        )]
        let (sender, receiver) = mpsc::channel::<Job>();
        let worker_shared = shared.clone();
        let spawned = std::thread::Builder::new()
            .name("metadata-fetch".into())
            .spawn(move || metadata_worker(&worker_shared, &receiver));
        if let Err(err) = spawned {
            tracing::error!(%err, "could not spawn metadata worker");
        }
        Self {
            sender: Mutex::new(Some(sender)),
            shared,
        }
    }

    /// Queues jobs, skipping games already waiting. Returns how many were queued.
    pub fn enqueue(&self, jobs: impl IntoIterator<Item = MetadataJob>) -> usize {
        let guard = self.sender.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(sender) = guard.as_ref() else {
            return 0;
        };
        let mut queued = self
            .shared
            .queued
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let jobs = jobs
            .into_iter()
            .filter(|job| queued.insert(job.game_id))
            .map(Job::Metadata)
            .collect();
        self.send_all(sender, jobs)
    }

    /// Queues icon jobs for games that lack an icon, skipping games already queued or attempted
    /// in this run. Returns how many were queued. Cheap enough for the tray to call whenever it
    /// lists a game without an icon; the work happens on the worker thread.
    pub fn enqueue_icons(&self, ids: impl IntoIterator<Item = Uuid>) -> usize {
        let guard = self.sender.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(sender) = guard.as_ref() else {
            return 0;
        };
        let mut seen = self
            .shared
            .icons_seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let jobs = ids
            .into_iter()
            .filter(|id| seen.insert(*id))
            .map(Job::Icon)
            .collect();
        self.send_all(sender, jobs)
    }

    /// Queues one logo search for each of these games, skipping games already queued.
    /// Returns how many were queued.
    pub fn enqueue_logos(&self, ids: impl IntoIterator<Item = Uuid>) -> usize {
        let guard = self.sender.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(sender) = guard.as_ref() else {
            return 0;
        };
        let mut queued = self
            .shared
            .queued
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let jobs = ids
            .into_iter()
            .filter(|id| queued.insert(*id))
            .map(Job::Logo)
            .collect();
        self.send_all(sender, jobs)
    }

    /// Counts and sends jobs; returns how many were sent. Counted before sending, so the worker
    /// can't finish a job before it is counted.
    fn send_all(&self, sender: &Sender<Job>, jobs: Vec<Job>) -> usize {
        let shared = &self.shared;
        shared.pending.added(&shared.events, jobs.len());
        let mut count = 0;
        for job in jobs {
            if sender.send(job).is_ok() {
                count += 1;
            } else {
                shared.pending.finished(&shared.events);
            }
        }
        count
    }

    /// Stops accepting jobs; the worker exits after its current job.
    pub fn close(&self) {
        self.sender
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }
}

impl Drop for MetadataFetcher {
    fn drop(&mut self) {
        self.close();
    }
}

fn metadata_worker(shared: &MetadataShared, receiver: &Receiver<Job>) {
    let mut last_request: Option<Instant> = None;
    while let Ok(job) = receiver.recv() {
        // The web requests of plugins for this job: one activity line per host.
        let _requests = crate::traffic::begin_run();
        match job {
            Job::Metadata(job) => {
                let reason = if job.by.kind == ActorKind::App {
                    reason::METADATA_FETCH
                } else {
                    reason::METADATA_REFRESH
                };
                let change = shared.runs.change(&shared.db, job.by.clone(), reason);
                let _ = shared.db.record_long(&change, &[job.game_id], || {
                    process_metadata(shared, &job, &mut last_request);
                    Ok(())
                });
            }
            Job::Logo(id) => {
                let change = shared
                    .runs
                    .change(&shared.db, Actor::app(), reason::METADATA_FETCH);
                let stored = shared
                    .db
                    .record_long(&change, &[id], || {
                        let stored = backfill_logo(shared, id);
                        shared.db.set_extra_value(id, LOGO_BACKFILL_KEY, None)?;
                        Ok(stored)
                    })
                    .unwrap_or(false);
                shared
                    .queued
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&id);
                if stored {
                    shared
                        .events
                        .publish(CoreEvent::GamesChanged { ids: vec![id] });
                    shared
                        .events
                        .publish(CoreEvent::ImagesChanged { ids: vec![id] });
                }
            }
            Job::Icon(id) => {
                let change = shared
                    .runs
                    .change(&shared.db, Actor::app(), reason::METADATA_FETCH);
                let stored = shared
                    .db
                    .record_long(&change, &[id], || Ok(fetch_icon(shared, id)))
                    .unwrap_or(false);
                if stored {
                    shared
                        .events
                        .publish(CoreEvent::GamesChanged { ids: vec![id] });
                    shared
                        .events
                        .publish(CoreEvent::ImagesChanged { ids: vec![id] });
                }
            }
        }
        if shared.pending.finished(&shared.events) {
            shared.runs.finish_all(&shared.db);
        }
    }
}

fn process_metadata(
    shared: &MetadataShared,
    job: &MetadataJob,
    last_request: &mut Option<Instant>,
) {
    if !is_fake_source(&job.source) {
        fetch_metadata(shared, job, last_request);
    }
    shared
        .queued
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&job.game_id);
}

fn fetch_metadata(shared: &MetadataShared, job: &MetadataJob, last_request: &mut Option<Instant>) {
    // A game added by hand may have been linked to a store game after its job was queued (the
    // queue keeps one job per game), so the link is read when the job runs.
    let linked;
    let job = match shared.db.find_game(job.game_id) {
        Ok(Some(game)) if job.source_game_id.is_none() => match game.linked_store_game() {
            Some((source, id)) if shared.providers.get(&source).is_some() => {
                linked = MetadataJob {
                    source,
                    source_game_id: Some(id),
                    ..job.clone()
                };
                &linked
            }
            _ => job,
        },
        _ => job,
    };
    // Automatic jobs ask each site once per game; a manual refresh (`force`) asks again.
    let unread = |game_id: Uuid, source: &str| {
        job.force || !matches!(shared.db.source_checked(game_id, source), Ok(Some(_)))
    };
    let known = job
        .source_game_id
        .as_deref()
        .and_then(|id| shared.providers.get(&job.source).map(|p| (p, id)));
    let already_read = known
        .as_ref()
        .is_some_and(|(provider, _)| !unread(job.game_id, provider.id()));
    let store = known.filter(|_| !already_read);
    if already_read {
        // The store answered before, but the game was queued as never fetched (its marker was
        // cleared without the answer): mark it, or it is queued again on every sync.
        let own_store =
            matches!(shared.db.find_game(job.game_id), Ok(Some(g)) if g.source == job.source);
        if own_store && let Err(err) = shared.db.mark_metadata_checked(job.game_id, Utc::now()) {
            tracing::warn!(game = %job.game_id, %err, "could not mark metadata as checked");
        }
    }
    let mut changed = false;
    if let Some((provider, source_id)) = &store {
        if let Some(elapsed) = last_request.map(|t| t.elapsed())
            && elapsed < shared.interval
        {
            std::thread::sleep(shared.interval - elapsed);
        }
        *last_request = Some(Instant::now());
        match provider.metadata(source_id) {
            Ok(meta) => {
                changed = shared
                    .db
                    .set_source_metadata(job.game_id, provider.id(), meta.as_ref(), Utc::now())
                    .inspect_err(
                        |err| tracing::warn!(game = %job.game_id, %err, "could not store metadata"),
                    )
                    .is_ok()
                    && meta.is_some();
            }
            // Not marked as checked, so it is retried on the next start.
            Err(err) => tracing::debug!(game = %job.game_id, %err, "metadata fetch failed"),
        }
    }
    changed |= measure_install_size(shared, job.game_id);
    if job.igdb {
        let entry = shared.db.entry_of(job.game_id).unwrap_or(job.game_id);
        if unread(entry, IGDB_SOURCE) {
            changed |= fetch_igdb(shared, job.game_id);
        }
        if unread(entry, HLTB_SOURCE) {
            changed |= fetch_hltb(shared, job.game_id);
        }
    }
    if changed && let Err(err) = shared.resolver.resolve(job.game_id) {
        tracing::warn!(game = %job.game_id, %err, "could not compute metadata");
    }
    let mut images = false;
    if let Some((provider, source_id)) = &store {
        images |= fetch_background(shared, provider.as_ref(), job.game_id, source_id);
        images |= fetch_logo(shared, Some((provider.as_ref(), source_id)), job.game_id);
        // Last step: the store data is cached by now, so this adds no request for most stores.
        shared
            .icons_seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(job.game_id);
        images |= fetch_icon(shared, job.game_id);
    }
    if changed || images {
        let id = shared.db.entry_of(job.game_id).unwrap_or(job.game_id);
        shared
            .events
            .publish(CoreEvent::GamesChanged { ids: vec![id] });
        if images {
            shared
                .events
                .publish(CoreEvent::ImagesChanged { ids: vec![id] });
        }
    }
}

/// Asks IGDB about the game's library entry (never for apps) and stores the answer as the entry's `igdb` source.
/// "IGDB had nothing" is stored too (and remembered in `extra`, which the automatic jobs check);
/// errors (offline, rate limit, bad credentials) are only logged so they are retried later.
/// Returns whether data was stored.
pub(super) fn fetch_igdb(shared: &MetadataShared, id: Uuid) -> bool {
    if !shared.igdb.is_configured() {
        return false;
    }
    let Ok(entry) = shared.db.entry_of(id) else {
        return false;
    };
    let Ok(Some(game)) = shared.db.find_game(entry) else {
        return false;
    };
    // The user picked the game in a store: a by-name guess on IGDB could only add a wrong game.
    // An earlier guess (from before the link) goes.
    if game.linked_store_game().is_some() {
        let guessed = matches!(shared.db.source_checked(entry, IGDB_SOURCE), Ok(Some(_)));
        return guessed && shared.db.delete_source_metadata(entry, IGDB_SOURCE).is_ok();
    }
    let linked = game.linked_igdb_id();
    // Apps keep their store metadata: IGDB only knows games (unless the user linked one).
    if game.kind == GameKind::App && linked.is_none() {
        return false;
    }
    let name = game.lookup_name();
    let lookup = IgdbLookup {
        name: &name,
        year: game.lookup_year(),
        id: linked,
    };
    match shared.igdb.fetch_metadata(&lookup) {
        Ok(found) => {
            if found.is_none() {
                let marker = serde_json::Value::String(Utc::now().to_rfc3339());
                if let Err(err) = shared
                    .db
                    .set_extra_value(entry, IGDB_CHECKED_KEY, Some(marker))
                {
                    tracing::warn!(game = %entry, %err, "could not remember the IGDB miss");
                }
            }
            shared
                .db
                .set_source_metadata(entry, IGDB_SOURCE, found.as_ref(), Utc::now())
                .inspect_err(
                    |err| tracing::warn!(game = %entry, %err, "could not store IGDB metadata"),
                )
                .is_ok()
                && found.is_some()
        }
        Err(err) => {
            tracing::debug!(game = %entry, %err, "IGDB lookup failed");
            false
        }
    }
}

/// Asks HowLongToBeat for the time to beat when IGDB has none for the entry, and stores the
/// answer as the entry's `hltb` source. Failures are only logged (the game page then hides the
/// section). Returns whether data was stored.
fn fetch_hltb(shared: &MetadataShared, id: Uuid) -> bool {
    let Some(hltb) = &shared.hltb else {
        return false;
    };
    let Ok(entry) = shared.db.entry_of(id) else {
        return false;
    };
    let from_igdb = shared
        .db
        .source_metadata(entry, IGDB_SOURCE)
        .ok()
        .flatten()
        .and_then(|m| m.time_to_beat)
        .is_some_and(|t| !t.is_empty());
    if from_igdb {
        return false;
    }
    let Ok(Some(game)) = shared.db.find_game(entry) else {
        return false;
    };
    match hltb.time_to_beat(&game.lookup_name(), game.lookup_year()) {
        Ok(found) => {
            let meta = found.map(|times| GameMetadata {
                time_to_beat: Some(times.into()),
                ..GameMetadata::default()
            });
            shared
                .db
                .set_source_metadata(entry, HLTB_SOURCE, meta.as_ref(), Utc::now())
                .inspect_err(|err| tracing::warn!(game = %entry, %err, "could not store HLTB data"))
                .is_ok()
                && meta.is_some()
        }
        Err(err) => {
            tracing::debug!(game = %entry, %err, "HowLongToBeat lookup failed");
            false
        }
    }
}

/// Files counted at most when measuring an install folder, so a huge folder can't stall the
/// worker.
const MAX_MEASURED_FILES: usize = 500_000;

/// Measures the install folder of an installed game row and stores it as the `measured` source.
/// Returns whether a size was stored.
fn measure_install_size(shared: &MetadataShared, id: Uuid) -> bool {
    let Ok(Some(game)) = shared.db.find_game(id) else {
        return false;
    };
    let Some(dir) = game.install_dir.as_deref().filter(|_| game.installed) else {
        return false;
    };
    let Some(size) = folder_size(std::path::Path::new(dir)) else {
        return false;
    };
    let meta = GameMetadata {
        install_size: Some(size),
        ..GameMetadata::default()
    };
    shared
        .db
        .set_source_metadata(id, MEASURED_SOURCE, Some(&meta), Utc::now())
        .is_ok()
}

/// Total size of the files under `dir` (symbolic links are not followed). `None` when the
/// folder can't be read or has too many files.
pub(crate) fn folder_size(dir: &std::path::Path) -> Option<u64> {
    let mut total = 0u64;
    let mut files = 0usize;
    let mut stack = vec![dir.to_path_buf()];
    let mut first = true;
    while let Some(path) = stack.pop() {
        let entries = match std::fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(_) if !first => continue,
            Err(_) => return None,
        };
        first = false;
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                stack.push(entry.path());
            } else if kind.is_file() {
                files += 1;
                if files > MAX_MEASURED_FILES {
                    return None;
                }
                total += entry.metadata().map(|m| m.len()).unwrap_or_default();
            }
        }
    }
    Some(total)
}
