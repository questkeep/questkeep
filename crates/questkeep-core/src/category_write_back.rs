//! Writing the library's categories back to a store ("Write categories to <store>" in the
//! store's settings, off by default): after categories change, and after a sync, a worker thread
//! gives every store that opted in the categories of its games, so Steam collections or GOG
//! Galaxy tags follow what the user did here. The store's client must not be running (Steam keeps
//! and rewrites its collections file, Galaxy holds its database): then it waits for the next
//! change or sync and says so once.

use std::collections::HashSet;
use std::sync::mpsc;
use std::time::Duration;

use questkeep_store_api::LibraryProvider;
use questkeep_store_api::model::LauncherProcess;

use crate::db::Database;
use crate::events::{CoreEvent, EventBus};
use crate::launcher::{ProcessProbe, SystemProbe};
use crate::notifications::{NewNotification, NotificationSource, Notifications};
use crate::providers::ProviderRegistry;
use crate::settings::SettingsStore;
use std::sync::Arc;

/// The key of the store option in `settings.providers.<id>`.
pub const OPTION_KEY: &str = questkeep_store_api::WRITE_CATEGORIES_OPTION;

/// Changes arriving within this time are written together.
const SETTLE: Duration = Duration::from_secs(2);

/// Starts the worker; it ends with the event bus.
pub fn watch(
    db: Arc<Database>,
    providers: ProviderRegistry,
    settings: SettingsStore,
    notifications: Notifications,
    events: &EventBus,
) {
    let (sender, receiver) = mpsc::channel::<()>();
    let spawned = std::thread::Builder::new()
        .name("category-write-back".into())
        .spawn(move || run(&db, &providers, &settings, &notifications, &receiver));
    if let Err(err) = spawned {
        tracing::warn!(%err, "could not start the category write-back worker");
        return;
    }
    events.subscribe(move |event| {
        if matches!(
            event,
            CoreEvent::CategoriesChanged | CoreEvent::LibraryScanned { .. }
        ) {
            let _ = sender.send(());
        }
    });
}

fn run(
    db: &Database,
    providers: &ProviderRegistry,
    settings: &SettingsStore,
    notifications: &Notifications,
    receiver: &mpsc::Receiver<()>,
) {
    let probe = SystemProbe::new();
    // Stores whose write waits for the client to close; each is announced once.
    let mut waiting: HashSet<String> = HashSet::new();
    while receiver.recv().is_ok() {
        std::thread::sleep(SETTLE);
        while receiver.try_recv().is_ok() {}
        let all = settings.load();
        for provider in providers.iter() {
            let config = all.provider_config(provider.id());
            if !wants(provider.as_ref(), config) {
                continue;
            }
            write_store(
                db,
                provider.as_ref(),
                config,
                &probe,
                notifications,
                &mut waiting,
            );
        }
    }
}

/// Whether the user turned the option on and the store can do it.
fn wants(provider: &dyn LibraryProvider, config: &serde_json::Value) -> bool {
    config
        .get(OPTION_KEY)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
        && provider.can_write_categories()
}

/// Whether the store's client is running now.
fn client_running(launcher: &LauncherProcess, probe: &dyn ProcessProbe) -> bool {
    probe.snapshot().iter().any(|p| {
        launcher
            .process_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&p.name))
    })
}

fn write_store(
    db: &Database,
    provider: &dyn LibraryProvider,
    config: &serde_json::Value,
    probe: &dyn ProcessProbe,
    notifications: &Notifications,
    waiting: &mut HashSet<String>,
) {
    let id = provider.id().to_string();
    if provider
        .launcher_process()
        .is_some_and(|launcher| client_running(&launcher, probe))
    {
        if waiting.insert(id) {
            notifications.post(NewNotification::info(
                NotificationSource::Sync,
                format!("Categories wait for {}", provider.name()),
                format!(
                    "{} is running, so your categories are not written to it yet. Close it and sync, or change a category, to write them.",
                    provider.name()
                ),
            ));
        }
        return;
    }
    let desired = match db.store_categories(provider.id()) {
        Ok(desired) => desired,
        Err(err) => {
            tracing::warn!(store = provider.id(), %err, "could not read the categories to write");
            return;
        }
    };
    match provider.write_categories(config, &desired) {
        Ok(()) => {
            waiting.remove(&id);
        }
        Err(err) => {
            tracing::warn!(store = provider.id(), %err, "could not write categories to the store");
            if waiting.insert(id) {
                notifications.post(NewNotification::warning(
                    NotificationSource::Sync,
                    format!("Categories not written to {}", provider.name()),
                    err.to_string(),
                ));
            }
        }
    }
}
