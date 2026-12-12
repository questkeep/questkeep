//! Installing and uninstalling through the stores, install watches and Add game options.

use std::time::Duration;

use uuid::Uuid;

use crate::error::{CoreError, Result};
use crate::events::CoreEvent;
use crate::model::{ActionKind, PlayAction};
use crate::platform::UriPolicy;
use crate::providers::ProviderError;
use questkeep_store_api::model::{AddGameOption, AddGameSection, AddGameTarget};

use super::{Library, SyncTrigger};

impl Library {
    /// Programs on this PC that are not in the library yet, for adding one as a game.
    pub fn installed_programs(&self) -> Result<Vec<crate::programs::InstalledProgram>> {
        let rows = self.db.install_targets()?;
        Ok(crate::programs::not_in_library(
            crate::programs::installed_programs(),
            &rows,
        ))
    }

    /// The store action that installs a game that is owned but not installed. The caller opens
    /// it; installation itself happens in the store client.
    pub fn install_action(&self, id: Uuid) -> Result<PlayAction> {
        let game = self.db.get_game(id)?;
        let not_installable = || {
            CoreError::Invalid(format!(
                "'{}' can't be installed from Questkeep.",
                game.name
            ))
        };
        let provider = self
            .providers
            .get(&game.source)
            .ok_or_else(not_installable)?;
        let source_game_id = game.source_game_id.as_deref().ok_or_else(not_installable)?;
        provider
            .install_action(source_game_id)
            .ok_or_else(not_installable)
    }

    /// Hands the install over to the store client (e.g. opens `steam://install/440`). The next
    /// scan picks the game up as installed.
    /// `copy` picks the store for a game owned in several; by default the first copy (in play
    /// order) that isn't installed and that its store can install.
    pub fn install_game(&self, id: Uuid, copy: Option<Uuid>) -> Result<()> {
        let target = match copy {
            Some(copy) => self.copy_of(id, copy)?,
            None => {
                let entry = self.db.get_entry(id)?;
                entry
                    .copies
                    .iter()
                    .filter(|c| !c.installed)
                    .find(|c| self.install_action(c.id).is_ok())
                    .map_or(entry.id, |c| c.id)
            }
        };
        let action = self.install_action(target)?;
        run_store_action(&action, &self.store_uris(target)?)
            .map_err(|err| CoreError::Launch(format!("Could not start the install: {err}")))?;
        let game = self.db.get_game(target)?;
        if let Some(source_game_id) = &game.source_game_id {
            self.watch_install(&game.source, source_game_id);
        }
        Ok(())
    }

    /// Watches a store game until its store reports it installed (see [`Self::poll_installs`]).
    pub fn watch_install(&self, source: &str, source_game_id: &str) {
        tracing::info!(source, source_game_id, "watching an install");
        self.installs
            .add(source, source_game_id, std::time::Instant::now());
    }

    pub fn has_install_watches(&self) -> bool {
        !self.installs.is_empty()
    }

    /// Checks the stores with watched installs (their installed games only, which is cheap). A
    /// store with a finished install is synced, and each finished game announced as
    /// `InstallFinished`. Call it every few seconds while [`Self::has_install_watches`].
    /// Returns whether a store was synced: the caller then queues the new games' artwork and
    /// metadata, as after any other sync.
    pub fn poll_installs(&self) -> bool {
        let mut synced = false;
        for (source, ids) in self.installs.due(std::time::Instant::now()) {
            let Some(provider) = self.providers.get(&source) else {
                ids.iter().for_each(|id| self.installs.finish(&source, id));
                continue;
            };
            provider.configure(self.settings().provider_config(&source));
            let installed = match provider.scan_installed() {
                Ok(games) => games,
                Err(err) => {
                    tracing::debug!(%source, %err, "install watch: scan failed");
                    continue;
                }
            };
            let done: Vec<&String> = ids
                .iter()
                .filter(|id| installed.iter().any(|g| &g.source_game_id == *id))
                .collect();
            if done.is_empty() {
                continue;
            }
            if let Err(err) = self.sync(&source, SyncTrigger::Install) {
                tracing::warn!(%source, %err, "install watch: sync failed");
                continue;
            }
            synced = true;
            for id in done {
                self.installs.finish(&source, id);
                match self.find_store_game(&source, id) {
                    Ok(Some(game)) => self.events.publish(CoreEvent::InstallFinished { id: game }),
                    Ok(None) => {}
                    Err(err) => tracing::warn!(%err, "install watch: lookup failed"),
                }
            }
        }
        synced
    }

    /// Watches the folders the installed store games are in (or stops, when the setting is
    /// off). Called after every scan, so new install folders are covered.
    pub fn watch_install_folders(&self) {
        if !self.settings().watch_install_folders {
            self.folders.stop();
            return;
        }
        match self.db.installed_store_dirs() {
            Ok(dirs) => {
                let dirs: Vec<(String, String)> = dirs
                    .into_iter()
                    .filter(|(store, _)| self.providers.get(store).is_some())
                    .collect();
                self.folders.watch(&dirs);
            }
            Err(err) => tracing::warn!(%err, "could not list the install folders"),
        }
    }

    /// Acts on what the install folder watch noticed: a store whose install folder was removed is
    /// synced; a new folder is checked against its store's installed games, and once a game is
    /// installed in it the store is synced and the game announced as `InstallFinished`. Call it
    /// every few seconds; it checks each new folder only every
    /// [`crate::install_folders::CHECK_EVERY`]. Returns whether a store was synced: the caller
    /// then queues the new games' artwork and metadata, as after any other sync.
    pub fn poll_install_folders(&self) -> bool {
        self.poll_install_folders_at(std::time::Instant::now())
    }

    pub(super) fn poll_install_folders_at(&self, now: std::time::Instant) -> bool {
        let due = self.folders.due(now);
        let mut synced = false;
        for store in &due.removed {
            match self.sync(store, SyncTrigger::InstallFolder) {
                Ok(_) => synced = true,
                Err(err) => tracing::warn!(%store, %err, "sync after an uninstall failed"),
            }
        }
        for (store, folders) in due.new_folders {
            let Some(provider) = self.providers.get(&store) else {
                continue;
            };
            provider.configure(self.settings().provider_config(&store));
            let installed = match provider.scan_installed() {
                Ok(games) => games,
                Err(err) => {
                    tracing::debug!(%store, %err, "install folder check: scan failed");
                    continue;
                }
            };
            let found: Vec<(&std::path::PathBuf, &str)> = folders
                .iter()
                .filter_map(|folder| {
                    installed
                        .iter()
                        .filter(|g| g.installed)
                        .find(|g| {
                            g.install_dir.as_deref().is_some_and(|dir| {
                                crate::install_folders::InstallFolders::contains(
                                    folder,
                                    std::path::Path::new(dir),
                                )
                            })
                        })
                        .map(|g| (folder, g.source_game_id.as_str()))
                })
                .collect();
            if found.is_empty() {
                continue;
            }
            if let Err(err) = self.sync(&store, SyncTrigger::InstallFolder) {
                tracing::warn!(%store, %err, "sync after an install failed");
                continue;
            }
            synced = true;
            for (folder, id) in found {
                self.folders.finish(folder);
                // Questkeep may be watching it too (installed from here).
                self.installs.finish(&store, id);
                match self.find_store_game(&store, id) {
                    Ok(Some(game)) => self.events.publish(CoreEvent::InstallFinished { id: game }),
                    Ok(None) => {}
                    Err(err) => tracing::warn!(%err, "install folder check: lookup failed"),
                }
            }
        }
        synced
    }

    /// The store action that uninstalls an installed game (a store URI or the game's own
    /// uninstaller). The caller runs it; the store asks the user to confirm.
    pub fn uninstall_action(&self, id: Uuid) -> Result<PlayAction> {
        let game = self.db.get_game(id)?;
        let not_uninstallable = || {
            CoreError::Invalid(format!(
                "'{}' can't be uninstalled from Questkeep.",
                game.name
            ))
        };
        if !game.installed {
            return Err(CoreError::Invalid(format!(
                "'{}' is not installed.",
                game.name
            )));
        }
        let provider = self
            .providers
            .get(&game.source)
            .ok_or_else(not_uninstallable)?;
        let source_game_id = game
            .source_game_id
            .as_deref()
            .ok_or_else(not_uninstallable)?;
        provider
            .uninstall_action(source_game_id)
            .ok_or_else(not_uninstallable)
    }

    /// Hands the uninstall over to the store client or the game's uninstaller. Questkeep never
    /// deletes files itself and writes nothing to the database: once the game is gone, the next
    /// scan marks it as not installed.
    /// `copy` picks the store for a game installed in several; by default the copy Play starts.
    pub fn uninstall_game(&self, id: Uuid, copy: Option<Uuid>) -> Result<()> {
        let target = match copy {
            Some(copy) => self.copy_of(id, copy)?,
            None => self.play_target(id, None)?.id,
        };
        let action = self.uninstall_action(target)?;
        run_store_action(&action, &self.store_uris(target)?)
            .map_err(|err| CoreError::Launch(format!("Could not start the uninstall: {err}")))
    }

    /// The links the store of game `id` may open (https only for a store that is gone).
    pub(super) fn store_uris(&self, id: Uuid) -> Result<UriPolicy> {
        let source = self.db.get_game(id)?.source;
        Ok(match self.providers.get(&source) {
            Some(provider) => UriPolicy::store(&*provider),
            None => UriPolicy::Store {
                name: source,
                schemes: Vec::new(),
            },
        })
    }

    /// The store action that shows a game on its page in the store's launcher.
    pub fn launcher_page_action(&self, id: Uuid) -> Result<PlayAction> {
        let game = self.db.get_game(id)?;
        let no_page = || {
            CoreError::Invalid(format!(
                "'{}' has no page in its store's launcher.",
                game.name
            ))
        };
        let provider = self.providers.get(&game.source).ok_or_else(no_page)?;
        let source_game_id = game.source_game_id.as_deref().ok_or_else(no_page)?;
        if !provider.has_launcher_pages() {
            return Err(no_page());
        }
        provider.launcher_page(source_game_id).ok_or_else(no_page)
    }

    /// Shows the game on its page in the store's launcher (e.g. `steam://nav/games/details/440`).
    /// `copy` picks the store for a game owned in several; by default the first copy (in play
    /// order) whose store has such a page.
    pub fn open_launcher_page(&self, id: Uuid, copy: Option<Uuid>) -> Result<()> {
        let (target, action) = match copy {
            Some(copy) => {
                let copy = self.copy_of(id, copy)?;
                (copy, self.launcher_page_action(copy)?)
            }
            None => {
                let entry = self.db.get_entry(id)?;
                entry
                    .copies
                    .iter()
                    .find_map(|c| self.launcher_page_action(c.id).ok().map(|a| (c.id, a)))
                    .map_or_else(
                        || {
                            self.launcher_page_action(entry.id)
                                .map(|action| (entry.id, action))
                        },
                        Ok,
                    )?
            }
        };
        run_store_action(&action, &self.store_uris(target)?)
            .map_err(|err| CoreError::Launch(format!("Could not open the launcher: {err}")))
    }

    /// Runs one of a provider's "Add game" menu entries: opens a way to add games (e.g. Prism
    /// Launcher's "new instance" dialog), the store's shop or its key redemption. For a way to add
    /// games it returns the ids the store's installed scan sees now, for
    /// [`Self::wait_for_new_games`]; `None` for the others, which install nothing.
    pub fn run_add_game_option(
        &self,
        provider_id: &str,
        option_id: &str,
    ) -> Result<Option<std::collections::HashSet<String>>> {
        let provider = self
            .providers
            .get(provider_id)
            .ok_or_else(|| CoreError::UnknownProvider(provider_id.to_string()))?;
        let settings = self.settings();
        let option = provider
            .add_game_options(settings.provider_config(provider_id))
            .into_iter()
            .find(|o| o.id == option_id)
            .unwrap_or_else(|| AddGameOption::new(option_id, ""));
        let adds = option.section == AddGameSection::Add;
        let before = || adds.then(|| self.installed_ids(provider_id));
        if let AddGameTarget::Browser { url } = &option.opens {
            if !is_https_url(url) {
                return Err(CoreError::Invalid(format!(
                    "{} gave a web address that isn't https: {url}",
                    provider.name()
                )));
            }
            let before = before();
            crate::platform::open_uri(url, &UriPolicy::Web).map_err(|err| {
                CoreError::Launch(format!("Could not open {url} in the browser: {err}"))
            })?;
            return Ok(before);
        }
        if !provider.is_installed() {
            return Err(CoreError::Invalid(format!(
                "{} isn't installed on this PC.",
                provider.name()
            )));
        }
        let before = before();
        if let AddGameTarget::Uri { uri } = &option.opens {
            crate::providers::platform::allow_foreground_handoff();
            run_store_action(&PlayAction::uri(uri.clone()), &UriPolicy::store(&*provider))
                .map_err(|err| {
                    CoreError::Launch(format!("Could not open {}: {err}", provider.name()))
                })?;
            return Ok(before);
        }
        if let AddGameTarget::Launcher { args, keys } = option.opens {
            let action = with_extra_args(
                provider.launcher().ok_or_else(|| {
                    CoreError::Invalid(format!("{} isn't installed on this PC.", provider.name()))
                })?,
                &args,
            );
            // The user just chose this in the menu: the launcher may come to the front.
            crate::providers::platform::allow_foreground_handoff();
            run_store_action(&action, &UriPolicy::store(&*provider)).map_err(|err| {
                CoreError::Launch(format!("Could not open {}: {err}", provider.name()))
            })?;
            if let Some(keys) = keys {
                press_launcher_keys(provider.name().to_string(), keys);
            }
            return Ok(before);
        }
        provider
            .run_add_game_option(option_id)
            .map_err(|err| match err {
                ProviderError::Unsupported => {
                    CoreError::Invalid(format!("{} cannot add games that way.", provider.name()))
                }
                other => CoreError::Launch(format!("Could not open {}: {other}", provider.name())),
            })?;
        Ok(before)
    }

    /// Source ids the provider's installed scan reports right now (empty when it fails).
    pub(super) fn installed_ids(&self, provider_id: &str) -> std::collections::HashSet<String> {
        self.providers
            .get(provider_id)
            .and_then(|p| p.scan_installed().ok())
            .map(|games| games.into_iter().map(|g| g.source_game_id).collect())
            .unwrap_or_default()
    }

    /// Checks the provider every `interval` until a game that is not in `before` shows up (then
    /// scans it into the library and returns true) or `timeout` passes. Blocks; run it on a
    /// worker thread after [`Self::run_add_game_option`].
    pub fn wait_for_new_games(
        &self,
        provider_id: &str,
        before: &std::collections::HashSet<String>,
        interval: std::time::Duration,
        timeout: std::time::Duration,
    ) -> bool {
        let watches = AddGameWatches::new();
        watches.begin(provider_id, std::time::Instant::now() + timeout);
        self.wait_for_new_games_in(&watches, provider_id, before, interval)
    }

    /// [`Self::wait_for_new_games`] for the watch of `provider_id` in `watches`, until its
    /// deadline, which another click may move (see [`AddGameWatches::begin`]). Ends the watch.
    pub fn wait_for_new_games_in(
        &self,
        watches: &AddGameWatches,
        provider_id: &str,
        before: &std::collections::HashSet<String>,
        interval: std::time::Duration,
    ) -> bool {
        while !watches.end_if_due(provider_id, std::time::Instant::now()) {
            std::thread::sleep(interval);
            if self
                .installed_ids(provider_id)
                .iter()
                .any(|id| !before.contains(id))
            {
                watches.end(provider_id);
                if let Err(err) = self.sync(provider_id, SyncTrigger::AddGame) {
                    tracing::warn!(provider = provider_id, %err, "scan after adding a game failed");
                }
                return true;
            }
        }
        false
    }
}

/// The stores whose Add game option is being watched for a new game, with when each watch ends:
/// one watch per store, however often the option is clicked (review finding L13).
#[derive(Debug, Default)]
pub struct AddGameWatches(std::sync::Mutex<std::collections::BTreeMap<String, std::time::Instant>>);

impl AddGameWatches {
    pub const fn new() -> Self {
        Self(std::sync::Mutex::new(std::collections::BTreeMap::new()))
    }

    fn watches(
        &self,
    ) -> std::sync::MutexGuard<'_, std::collections::BTreeMap<String, std::time::Instant>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Watches `store` until `until`. `true`: a new watch, the caller starts its worker;
    /// `false`: a watch runs already and now lasts until `until` (if that is later).
    pub fn begin(&self, store: &str, until: std::time::Instant) -> bool {
        let mut watches = self.watches();
        match watches.get_mut(store) {
            Some(deadline) => {
                *deadline = (*deadline).max(until);
                false
            }
            None => {
                watches.insert(store.to_string(), until);
                true
            }
        }
    }

    /// Ends the watch of `store` when its time is up at `now` (in one step with the check, so an
    /// extension can't get lost); `true` when it ended or isn't there.
    pub fn end_if_due(&self, store: &str, now: std::time::Instant) -> bool {
        let mut watches = self.watches();
        match watches.get(store) {
            Some(deadline) if *deadline > now => false,
            _ => {
                watches.remove(store);
                true
            }
        }
    }

    pub fn end(&self, store: &str) {
        self.watches().remove(store);
    }

    pub fn is_watching(&self, store: &str) -> bool {
        self.watches().contains_key(store)
    }
}

/// How long an add-game option's key presses wait for the launcher's window.
const KEYS_TIMEOUT: Duration = Duration::from_secs(20);

/// Presses an add-game option's keys in its launcher on a background thread, once the launcher's
/// window is in front (never in another program's window). Invalid keys are logged, not pressed.
fn press_launcher_keys(store: String, keys: questkeep_store_api::model::LauncherKeys) {
    let steps = match keys.parsed(questkeep_store_api::model::KeyPlatform::current()) {
        Ok(steps) => steps,
        Err(err) => {
            tracing::warn!(store, %err, "the add-game option's keys are not valid; none pressed");
            return;
        }
    };
    let spawned = std::thread::Builder::new()
        .name("launcher-keys".into())
        .spawn(move || {
            if let Err(err) = crate::providers::platform::press_keys_in(
                &keys.process,
                &keys.window_title,
                &steps,
                KEYS_TIMEOUT,
            ) {
                tracing::info!(store, process = keys.process, %err, "launcher keys not pressed");
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(%err, "could not start the launcher key presses");
    }
}

/// An `https://` address with a host: the only kind an add-game option may open in the browser.
pub(super) fn is_https_url(url: &str) -> bool {
    url.get(..8)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
        && url[8..]
            .split(['/', '?', '#'])
            .next()
            .is_some_and(|host| !host.is_empty() && !host.contains(char::is_whitespace))
}

/// `action` with `extra` appended to its command-line arguments (a URI is left as it is).
pub(super) fn with_extra_args(mut action: PlayAction, extra: &str) -> PlayAction {
    let extra = extra.trim();
    if extra.is_empty() || action.kind != ActionKind::File {
        return action;
    }
    action.args = Some(match action.args.as_deref().map(str::trim) {
        Some(args) if !args.is_empty() => format!("{args} {extra}"),
        _ => extra.to_string(),
    });
    action
}

/// Opens a store URI (one `uris` allows) or starts a program (installer or uninstaller) without
/// tracking it.
pub(super) fn run_store_action(action: &PlayAction, uris: &UriPolicy) -> std::io::Result<()> {
    match action.kind {
        ActionKind::Uri => crate::platform::open_uri(&action.target, uris),
        ActionKind::File => {
            let mut command = std::process::Command::new(&action.target);
            if let Some(args) = action.args.as_deref().filter(|a| !a.trim().is_empty()) {
                crate::platform::add_raw_args(&mut command, args);
            }
            if let Some(dir) = &action.working_dir {
                command.current_dir(dir);
            }
            match command.spawn() {
                Ok(_) => Ok(()),
                // Uninstallers like EA's Cleanup.exe insist on administrator rights: ask for
                // them through the usual UAC prompt.
                Err(err) if crate::platform::needs_elevation(&err) => {
                    crate::platform::run_elevated(
                        &action.target,
                        action.args.as_deref().filter(|a| !a.trim().is_empty()),
                        action.working_dir.as_deref(),
                    )
                }
                Err(err) => Err(err),
            }
        }
    }
}

#[cfg(test)]
mod watch_tests {
    use std::time::{Duration, Instant};

    use super::AddGameWatches;

    #[test]
    fn one_watch_per_store_and_a_click_extends_it() {
        let watches = AddGameWatches::new();
        let now = Instant::now();
        assert!(watches.begin("prism", now + Duration::from_secs(600)));
        // A second click: no second watch, the time is extended.
        assert!(!watches.begin("prism", now + Duration::from_secs(900)));
        assert!(watches.begin("other", now + Duration::from_secs(600)));
        assert!(!watches.end_if_due("prism", now + Duration::from_secs(700)));
        assert!(watches.end_if_due("prism", now + Duration::from_secs(900)));
        assert!(!watches.is_watching("prism"));
        // An earlier deadline never shortens a watch.
        assert!(!watches.begin("other", now));
        assert!(!watches.end_if_due("other", now + Duration::from_secs(1)));
        watches.end("other");
        assert!(watches.end_if_due("other", now), "gone counts as ended");
    }
}
