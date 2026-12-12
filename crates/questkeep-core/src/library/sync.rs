//! Store syncs: scanning stores, importing their games and categories.

use std::collections::{HashMap, HashSet};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use chrono::Utc;
use uuid::Uuid;

use crate::activity::{Actor, Change, reason};
use crate::error::{CoreError, Result};
use crate::events::CoreEvent;
use crate::model::{ImportedGame, ScanSummary};
use crate::providers::{LibraryProvider, ProviderError};

use super::{Library, shortcuts};

impl Library {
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

    /// Puts a store's data back as it was before the last [`Self::write_store_categories`] that
    /// changed it, unless its client is running: then nothing is restored and the outcome says so.
    pub fn restore_store_categories(
        &self,
        provider_id: &str,
    ) -> Result<crate::category_write_back::CategoryRestoreOutcome> {
        let provider = self
            .providers
            .get(provider_id)
            .ok_or_else(|| CoreError::UnknownProvider(provider_id.to_string()))?;
        let settings = self.settings();
        let config = settings.provider_config(provider_id);
        provider.configure(config);
        let outcome = crate::category_write_back::restore_store(
            provider.as_ref(),
            config,
            &crate::launcher::SystemProbe::new(),
        )?;
        tracing::info!(
            target: "activity",
            source = format!("store:{provider_id}").as_str(),
            kind = "categoriesRestored",
            store = provider_id,
            outcome = ?outcome,
            "store categories restored from the backup"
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
        // Asked before the recording turn: a plugin's network call must not hold up edits.
        let store_categories = store_categories(provider.as_ref(), config);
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
            if let Some(by_game) = &store_categories {
                self.import_categories(provider.id(), by_game, &mut summary);
            }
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
        provider: &str,
        by_game: &HashMap<String, Vec<String>>,
        summary: &mut ScanSummary,
    ) {
        match self.db.sync_imported_categories(provider, by_game) {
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
                tracing::warn!(provider, %err, "importing categories failed")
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

/// Counts running scans so the automatic backup can wait until none runs.
#[derive(Default)]
pub(super) struct ScanCount {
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
    pub(super) fn wait_idle(&self, timeout: Duration) -> bool {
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

/// The store's own categories by store game id, if it has any. Failures only cost the categories.
fn store_categories(
    provider: &dyn LibraryProvider,
    config: &serde_json::Value,
) -> Option<HashMap<String, Vec<String>>> {
    match provider.scan_categories(config) {
        Ok(by_game) => by_game,
        Err(err) => {
            tracing::warn!(provider = provider.id(), %err, "reading store categories failed");
            None
        }
    }
}

#[cfg(test)]
mod scan_count_tests {
    use std::sync::Arc;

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
