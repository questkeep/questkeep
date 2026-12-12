//! Backups: listing, running, restoring and importing them.

use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::Utc;

use crate::activity::{ActivityLog, Actor, Change, EntryKind, reason};
use crate::backup::{self, BackupImportCheck, BackupInfo};
use crate::error::{CoreError, Result};
use crate::events::CoreEvent;
use crate::paths::DataPaths;

use super::Library;

/// How long the automatic backup waits for a running sync.
const SYNC_WAIT: Duration = Duration::from_secs(30 * 60);

impl Library {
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
}

/// Records "Restored the backup from <date>" on the first start after a restore (the restore
/// leaves a marker with the backup's date).
pub(super) fn note_restored_backup(paths: &DataPaths, activity: &ActivityLog) {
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
