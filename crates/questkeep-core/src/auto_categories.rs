//! Auto categories: whenever games are added or change (a sync, new metadata, an edit), a worker
//! thread gives them the categories whose filter they now match. See
//! [`Database::apply_auto_categories`] for what is left alone.

use std::collections::HashSet;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};

use uuid::Uuid;

use crate::activity::{Actor, Change, EntryKind, reason};
use crate::db::Database;
use crate::events::{CoreEvent, EventBus, WeakEventBus};

/// Games changed since the worker last looked: a set, so a burst of changes stays one entry per
/// game however slow the worker is.
type Pending = Arc<Mutex<HashSet<Uuid>>>;

/// Starts the worker; it ends with the event bus.
pub fn watch(db: Arc<Database>, events: &EventBus) {
    let pending: Pending = Arc::default();
    // A signal: one waiting is enough, the ids are in `pending`.
    let (sender, receiver) = mpsc::sync_channel::<()>(1);
    let bus = events.downgrade();
    let worker_pending = pending.clone();
    let spawned = std::thread::Builder::new()
        .name("auto-categories".into())
        .spawn(move || run(&db, &bus, &worker_pending, &receiver));
    if let Err(err) = spawned {
        tracing::warn!(%err, "could not start the auto category worker");
        return;
    }
    events.subscribe(move |event| {
        if let CoreEvent::GamesChanged { ids } = event {
            pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend(ids.iter().copied());
            let _ = sender.try_send(());
        }
    });
}

fn run(db: &Database, bus: &WeakEventBus, pending: &Pending, receiver: &mpsc::Receiver<()>) {
    while receiver.recv().is_ok() {
        // Changes arriving together (a sync) are handled at once.
        let ids = std::mem::take(&mut *pending.lock().unwrap_or_else(PoisonError::into_inner));
        if ids.is_empty() {
            continue;
        }
        // Without an auto category there is nothing to give, and no snapshots to take.
        match db.has_auto_categories() {
            Ok(true) => {}
            Ok(false) => continue,
            Err(err) => {
                tracing::warn!(%err, "could not read the auto categories");
                continue;
            }
        }
        let ids: Vec<Uuid> = ids.into_iter().collect();
        let change = Change::new(Actor::app(), reason::AUTO_CATEGORIES).kind(EntryKind::Categories);
        let applied = db.record_group(&change, &ids, || db.apply_auto_categories(Some(&ids)));
        match applied {
            Ok(changed) if !changed.is_empty() => {
                tracing::info!(games = changed.len(), "gave games their auto categories");
                bus.publish(CoreEvent::CategoriesChanged);
                // Heard by this worker again; nothing changes the second time.
                bus.publish(CoreEvent::GamesChanged { ids: changed });
            }
            Ok(_) => {}
            Err(err) => tracing::warn!(%err, "could not apply auto categories"),
        }
    }
}
