//! The cover queue: worker threads that store each game's first valid cover candidate,
//! with SteamGridDB as the fallback.

use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use chrono::Utc;
use uuid::Uuid;

use crate::activity::{RunBatches, reason};
use crate::db::Database;
use crate::events::{CoreEvent, EventBus, WorkQueue};
use crate::images::steamgriddb::{Lookup, SteamGridDb, checked_key};
use crate::images::{ImageCache, ImageKind};
use crate::model::Game;
use crate::providers::ProviderRegistry;
use crate::seed::is_fake_source;

use super::{PendingJobs, first_image, http_agent};

/// One game whose cover should be fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverJob {
    pub game_id: Uuid,
    pub source: String,
    /// `None` for manual games and other games without a store id; those only get SteamGridDB.
    pub source_game_id: Option<String>,
    /// Replace existing artwork with SteamGridDB's (cover and background), ignoring the
    /// provider, the "checked" marker and the once-per-run limit. Used for manual re-fetching.
    pub force: bool,
    /// Who asked for it (the activity log's actor); Questkeep for automatic jobs.
    pub by: crate::activity::Actor,
}

struct Shared {
    db: Arc<Database>,
    images: ImageCache,
    providers: ProviderRegistry,
    events: EventBus,
    artwork: SteamGridDb,
    http: ureq::Agent,
    /// Games already attempted in this run, so failures aren't retried in a loop.
    attempted: Mutex<HashSet<Uuid>>,
    pending: PendingJobs,
    /// The activity batches of the current run of the queue.
    runs: RunBatches,
}

/// Owns the worker threads. Dropping it closes the queue; workers finish their current job and
/// exit. They are not joined: a half-finished download only leaves a `.part` file behind.
pub struct CoverFetcher {
    sender: Mutex<Option<Sender<CoverJob>>>,
    shared: Arc<Shared>,
}

impl CoverFetcher {
    pub fn new(
        db: Arc<Database>,
        images: ImageCache,
        providers: ProviderRegistry,
        events: EventBus,
        artwork: SteamGridDb,
        workers: usize,
    ) -> Self {
        let http = http_agent();
        let shared = Arc::new(Shared {
            db,
            images,
            providers,
            events,
            artwork,
            http,
            attempted: Mutex::new(HashSet::new()),
            pending: PendingJobs::new(WorkQueue::Covers),
            runs: RunBatches::default(),
        });
        #[expect(
            clippy::disallowed_methods,
            reason = "a work queue bounded by the library: each game is queued once per run \
                      (`attempted`), and a full bounded queue would block the scan that fills it"
        )]
        let (sender, receiver) = mpsc::channel::<CoverJob>();
        let receiver = Arc::new(Mutex::new(receiver));
        for i in 0..workers.max(1) {
            let shared = shared.clone();
            let receiver = receiver.clone();
            let spawned = std::thread::Builder::new()
                .name(format!("cover-fetch-{i}"))
                .spawn(move || worker(&shared, &receiver));
            if let Err(err) = spawned {
                tracing::error!(%err, "could not spawn cover worker");
            }
        }
        Self {
            sender: Mutex::new(Some(sender)),
            shared,
        }
    }

    /// Queues jobs, skipping games already attempted in this run.
    pub fn enqueue(&self, jobs: impl IntoIterator<Item = CoverJob>) -> usize {
        let guard = self.sender.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(sender) = guard.as_ref() else {
            return 0;
        };
        let mut attempted = self
            .shared
            .attempted
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let jobs: Vec<CoverJob> = jobs
            .into_iter()
            .filter(|job| attempted.insert(job.game_id) || job.force)
            .collect();
        // Counted before sending, so a worker can't finish a job before it is counted.
        self.shared.pending.added(&self.shared.events, jobs.len());
        let mut queued = 0;
        for job in jobs {
            if sender.send(job).is_ok() {
                queued += 1;
            } else {
                self.shared.pending.finished(&self.shared.events);
            }
        }
        queued
    }

    /// Stops accepting jobs; workers exit after their current job.
    pub fn close(&self) {
        self.sender
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }

    /// Lets a game be queued again in this run (its cover source changed).
    pub fn forget(&self, id: Uuid) {
        self.shared
            .attempted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
    }
}

impl Drop for CoverFetcher {
    fn drop(&mut self) {
        self.close();
    }
}

fn worker(shared: &Shared, receiver: &Mutex<Receiver<CoverJob>>) {
    loop {
        // Hold the lock only while waiting for the next job.
        let job = {
            let rx = receiver.lock().unwrap_or_else(PoisonError::into_inner);
            rx.recv()
        };
        let Ok(job) = job else {
            return; // queue closed
        };
        // The web requests of plugins for this job: one activity line per host.
        let _requests = crate::traffic::begin_run();
        let reason = if job.force {
            reason::ARTWORK_REFETCH
        } else {
            reason::ARTWORK_FETCH
        };
        let change = shared.runs.change(&shared.db, job.by.clone(), reason);
        let _ = shared.db.record_long(&change, &[job.game_id], || {
            process(shared, &job);
            Ok(())
        });
        if shared.pending.finished(&shared.events) {
            shared.runs.finish_all(&shared.db);
        }
    }
}

fn process(shared: &Shared, job: &CoverJob) {
    let Ok(Some(game)) = shared.db.find_game(job.game_id) else {
        return;
    };
    if (game.cover_path.is_some() && !job.force)
        || is_fake_source(&game.source)
        || crate::images::is_user_image(&game, ImageKind::Cover)
    {
        return;
    }
    let provider = job
        .source_game_id
        .as_deref()
        .and_then(|_| shared.providers.get(&job.source));
    let sgdb = |kind| steamgriddb_image(shared, &game, kind);
    let sgdb_wanted =
        shared.artwork.is_configured() && (job.force || !is_checked(&game, ImageKind::Cover));

    let found = if job.force {
        sgdb(ImageKind::Cover)
    } else {
        let from_provider = || {
            let provider = provider.as_ref()?;
            let id = job.source_game_id.as_deref()?;
            first_image(&shared.http, &provider.cover_candidates(id))
        };
        let low_quality = provider
            .as_ref()
            .zip(job.source_game_id.as_deref())
            .is_some_and(|(p, id)| p.covers_are_low_quality(id));
        if low_quality && sgdb_wanted {
            // Square logos and the like: real box art first, the logo only as a fallback.
            sgdb(ImageKind::Cover).or_else(from_provider)
        } else {
            from_provider().or_else(|| sgdb_wanted.then(|| sgdb(ImageKind::Cover)).flatten())
        }
    };
    let mut changed = match found {
        Some((ext, bytes)) => store(shared, &game, ImageKind::Cover, ext, &bytes),
        None => {
            tracing::debug!(game = %job.game_id, "no cover found");
            false
        }
    };

    // Games with a store background get it from the metadata worker, which also falls back to
    // SteamGridDB itself. Games without a provider never reach that worker and providers without
    // any background source would only get it on first metadata fetch, so do it here.
    let provider_has_background = || {
        let (Some(provider), Some(id)) = (provider.as_ref(), job.source_game_id.as_deref()) else {
            return false;
        };
        !provider.background_candidates(id).is_empty()
    };
    let wants_background = shared.artwork.is_configured()
        && (job.force
            || (game.background_path.is_none()
                && !is_checked(&game, ImageKind::Background)
                && !provider_has_background()));
    if wants_background && let Some((ext, bytes)) = sgdb(ImageKind::Background) {
        changed |= store(shared, &game, ImageKind::Background, ext, &bytes);
    }
    // The logo follows the same rule: the metadata worker does it for stores that offer logos.
    let provider_has_logo = || {
        let (Some(provider), Some(id)) = (provider.as_ref(), job.source_game_id.as_deref()) else {
            return false;
        };
        !provider.logo_candidates(id).is_empty()
    };
    let wants_logo = shared.artwork.is_configured()
        && (job.force
            || (game.logo_path.is_none()
                && !is_checked(&game, ImageKind::Logo)
                && !provider_has_logo()));
    if wants_logo && let Some((ext, bytes)) = sgdb(ImageKind::Logo) {
        changed |= store(shared, &game, ImageKind::Logo, ext, &bytes);
    }
    if changed {
        shared.events.publish(CoreEvent::GamesChanged {
            ids: vec![job.game_id],
        });
        shared.events.publish(CoreEvent::ImagesChanged {
            ids: vec![job.game_id],
        });
    }
}

/// Stores a downloaded image and updates the game row. The game may have been removed
/// meanwhile, which is only logged.
fn store(shared: &Shared, game: &Game, kind: ImageKind, ext: &str, bytes: &[u8]) -> bool {
    if crate::images::is_user_image(game, kind) {
        return false;
    }
    shared
        .images
        .store_image(kind, game.id, ext, bytes)
        .and_then(|rel| match kind {
            ImageKind::Cover => shared
                .db
                .set_cover_path(game.id, Some(&rel))
                .and_then(|()| {
                    // A replaced cover (e.g. re-fetched from SteamGridDB) invalidates an icon cut
                    // from the old one.
                    crate::images::drop_cover_icon(&shared.db, &shared.images, game).map(|_| ())
                }),
            ImageKind::Background => shared.db.set_background_path(game.id, Some(&rel)),
            ImageKind::Logo => shared.db.set_logo_path(game.id, Some(&rel)),
            ImageKind::Icon => shared.db.set_icon_path(game.id, Some(&rel)),
        })
        .inspect_err(|err| tracing::warn!(game = %game.id, %err, "could not store image"))
        .is_ok()
}

pub(super) fn is_checked(game: &Game, kind: ImageKind) -> bool {
    game.extra.get(checked_key(kind)).is_some()
}

/// Asks SteamGridDB for the game's cover or background. "Nothing found" is remembered in
/// `extra`; errors (offline, rate limit, bad key) are only logged so they are retried later.
fn steamgriddb_image(
    shared: &Shared,
    game: &Game,
    kind: ImageKind,
) -> Option<(&'static str, Vec<u8>)> {
    steamgriddb_lookup(&shared.db, &shared.artwork, &shared.http, game, kind)
}

pub(super) fn steamgriddb_lookup(
    db: &Database,
    artwork: &SteamGridDb,
    http: &ureq::Agent,
    game: &Game,
    kind: ImageKind,
) -> Option<(&'static str, Vec<u8>)> {
    let name = game.lookup_name();
    let lookup = Lookup {
        name: &name,
        source: &game.source,
        source_game_id: game.source_game_id.as_deref(),
        year: game.lookup_year(),
    };
    match artwork.fetch_image(http, &lookup, kind) {
        Ok(Some(image)) => Some(image),
        Ok(None) => {
            let marker = serde_json::Value::String(Utc::now().to_rfc3339());
            if let Err(err) = db.set_extra_value(game.id, checked_key(kind), Some(marker)) {
                tracing::warn!(game = %game.id, %err, "could not remember the SteamGridDB miss");
            }
            None
        }
        Err(err) => {
            tracing::debug!(game = %game.id, %err, "SteamGridDB lookup failed");
            None
        }
    }
}
