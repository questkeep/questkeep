//! Writing the library's categories back to a store ("Write categories to <store>" in the
//! store's settings): the user edits categories here as they like, then asks once for Steam's
//! collections or GOG Galaxy's tags to follow. The store's client must not be running (Steam
//! keeps and rewrites its collections file, Galaxy holds its database), so the call reports that
//! instead of writing, and the UI asks the user to close it and try again.

use questkeep_store_api::LibraryProvider;
use questkeep_store_api::model::LauncherProcess;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::db::Database;
use crate::error::{CoreError, Result};
use crate::launcher::ProcessProbe;

/// What asking a store to take over the library's categories did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "status", rename_all = "camelCase")]
#[ts(export)]
pub enum CategoryWriteOutcome {
    /// The store's categories now match: `games` of its games were written.
    Written { games: u32 },
    /// Nothing was written: the store's client is running and must be closed first.
    ClientRunning,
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

/// Gives the store the categories of its games, unless its client is running.
pub fn write_store(
    db: &Database,
    provider: &dyn LibraryProvider,
    config: &serde_json::Value,
    probe: &dyn ProcessProbe,
) -> Result<CategoryWriteOutcome> {
    if !provider.can_write_categories() {
        return Err(CoreError::Invalid(format!(
            "{} can't receive categories.",
            provider.name()
        )));
    }
    if provider
        .launcher_process()
        .is_some_and(|launcher| client_running(&launcher, probe))
    {
        return Ok(CategoryWriteOutcome::ClientRunning);
    }
    let desired = db.store_categories(provider.id())?;
    provider
        .write_categories(config, &desired)
        .map_err(|err| CoreError::Invalid(err.to_string()))?;
    Ok(CategoryWriteOutcome::Written {
        games: u32::try_from(desired.len()).unwrap_or(u32::MAX),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::ProcInfo;
    use questkeep_store_api::ProviderError;
    use questkeep_store_api::model::{ImportedGame, LauncherClose};
    use std::collections::HashMap;
    use std::sync::Mutex;

    struct Store {
        written: Mutex<Vec<HashMap<String, Vec<String>>>>,
    }
    impl LibraryProvider for Store {
        fn id(&self) -> &str {
            "fake"
        }
        fn name(&self) -> &str {
            "Fake"
        }
        fn icon_svg(&self) -> &'static str {
            "<svg/>"
        }
        fn scan_installed(&self) -> std::result::Result<Vec<ImportedGame>, ProviderError> {
            Ok(vec![])
        }
        fn launcher_process(&self) -> Option<LauncherProcess> {
            Some(LauncherProcess {
                process_names: vec!["Fake.exe".into()],
                close: LauncherClose::ForceQuit,
            })
        }
        fn can_write_categories(&self) -> bool {
            true
        }
        fn write_categories(
            &self,
            _: &serde_json::Value,
            desired: &HashMap<String, Vec<String>>,
        ) -> std::result::Result<(), ProviderError> {
            self.written.lock().unwrap().push(desired.clone());
            Ok(())
        }
    }

    struct Probe(Vec<&'static str>);
    impl ProcessProbe for Probe {
        fn snapshot(&self) -> Vec<ProcInfo> {
            self.0
                .iter()
                .map(|name| ProcInfo {
                    pid: 1,
                    parent: None,
                    exe: None,
                    name: (*name).into(),
                    hint_paths: Vec::new(),
                    cmd: Vec::new(),
                    cwd: None,
                })
                .collect()
        }
    }

    #[test]
    fn nothing_is_written_while_the_client_runs() {
        let db = Database::open_in_memory().unwrap();
        let store = Store {
            written: Mutex::default(),
        };
        let null = serde_json::Value::Null;
        let running = write_store(&db, &store, &null, &Probe(vec!["fake.EXE"])).unwrap();
        assert_eq!(running, CategoryWriteOutcome::ClientRunning);
        assert!(store.written.lock().unwrap().is_empty());
        let done = write_store(&db, &store, &null, &Probe(vec!["other.exe"])).unwrap();
        assert_eq!(done, CategoryWriteOutcome::Written { games: 0 });
        assert_eq!(store.written.lock().unwrap().len(), 1);
    }
}
