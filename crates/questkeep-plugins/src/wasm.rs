//! Stores that run as sandboxed WebAssembly components.
//!
//! A [`WasmProvider`] is a [`LibraryProvider`] whose work happens inside a plugin. The plugin
//! sees its own folders and the folders and web hosts its manifest declares, nothing else; a
//! call that crashes or takes too long is stopped, its instance thrown away and the next call
//! starts a fresh one.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, Instant};

use questkeep_plugin_sdk::wire::{self, CallArgs, Method, ProviderDescriptor};
use questkeep_store_api::auth::{AccountAuth, AccountStatus, AuthError, LoginWindow, WebSession};
use questkeep_store_api::model::{
    AccountInfo, Achievements, ActionKind, AddGameOption, AddGameSection, GameMetadata, GameNews,
    ImportedGame, LauncherClose, LauncherProcess, PlayAction, TrackingMode,
};
use questkeep_store_api::settings::StoreSettings;
use questkeep_store_api::traffic::Traffic;
use questkeep_store_api::{ImageCandidate, LibraryProvider, ProviderError};
use serde::de::DeserializeOwned;
use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Engine, Store};
use wasmtime_wasi::{FsPerms, WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};

use crate::access::{
    LoginSetup, PluginServices, StoreId, check_secret, gate_launcher, is_protected,
    known_folder_path, secret_entry,
};
use crate::compiled::{self, CompiledCache};
use crate::error::{PluginError, Result};
use crate::manifest::{DATA_MOUNT, HostRule, PLUGIN_MOUNT, host_allowed, is_valid_id};
use crate::mounts::{Mount, MountPolicy};

mod bindings {
    wasmtime::component::bindgen!({
        world: "provider",
        path: "../questkeep-plugin-sdk/wit",
    });
}

use bindings::questkeep::plugin::host;

/// How often the engine's clock advances; call deadlines are counted in these steps.
const TICK: Duration = Duration::from_millis(100);
/// How many ticks the clock keeps going after the last call ended (calls come in bursts).
const LINGER_TICKS: u32 = 10;
/// What one instance may allocate as linear memory, all its memories together.
const MEMORY_LIMIT: usize = 256 * 1024 * 1024;
/// How many linear memories, tables and core instances one instance may create, and how large a
/// table may grow. Generous: the five published store plugins (SDK builds, 2026-12) each start
/// with 3 core instances, 1 memory, 2 tables of at most 180 elements and about 1 MiB of memory
/// (`measure_store_plugins`); only a component made to exhaust the host comes near these.
const MAX_MEMORIES: usize = 16;
const MAX_TABLES: usize = 32;
const MAX_TABLE_ELEMENTS: usize = 100_000;
const MAX_INSTANCES: usize = 64;
/// The largest answer a plugin may download.
const MAX_RESPONSE_BYTES: u64 = 16 * 1024 * 1024;
const HTTP_TIMEOUT: Duration = Duration::from_secs(20);

/// Shown for stores without a usable icon of their own: a puzzle piece.
pub const GENERIC_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9h4a2.5 2.5 0 1 1 5 0h4v4a2.5 2.5 0 1 1 0 5v3H4z"/></svg>"#;

/// How long a plugin call may take before it is stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallLimits {
    /// Scans, metadata, images and everything else that may read many files or use the network.
    pub slow: Duration,
    /// Everything that must answer right away.
    pub quick: Duration,
}

impl Default for CallLimits {
    fn default() -> Self {
        Self {
            slow: Duration::from_secs(120),
            quick: Duration::from_secs(10),
        }
    }
}

fn is_slow(method: Method) -> bool {
    match method {
        Method::ScanInstalled
        | Method::ScanOwned
        | Method::ScanCategories
        | Method::WriteCategories
        | Method::Metadata
        | Method::PlayerCount
        | Method::News
        | Method::Achievements
        | Method::CoverCandidates
        | Method::BackgroundCandidates
        | Method::IconCandidates
        | Method::SignInWithCode => true,
        Method::InstallAction
        | Method::UninstallAction
        | Method::LauncherPage
        | Method::LaunchWithArgs
        | Method::CoversAreLowQuality
        | Method::HasOwnedSource
        | Method::Configure
        | Method::RunAddGameOption
        | Method::AccountStatus
        | Method::SignOut => false,
    }
}

/// The engine all plugins share, and the clock that stops runaway calls.
pub(crate) struct Runtime {
    engine: Engine,
    linker: Linker<HostState>,
    limits: CallLimits,
    /// Plugin calls under way (instantiating counts too); the clock only ticks while there are
    /// some, and a moment after.
    busy: Arc<AtomicUsize>,
    ticking: Arc<Mutex<bool>>,
}

impl Runtime {
    pub(crate) fn new(limits: CallLimits) -> Result<Self> {
        let failed = |err: wasmtime::Error| {
            PluginError::Load(format!("The plugin engine could not start: {err}."))
        };
        let mut config = wasmtime::Config::new();
        config.epoch_interruption(true);
        let engine = Engine::new(&config).map_err(failed)?;
        let mut linker = Linker::new(&engine);
        wasmtime_wasi::p2::add_to_linker_sync(&mut linker).map_err(failed)?;
        bindings::Provider::add_to_linker::<_, HasSelf<_>>(&mut linker, |state| state)
            .map_err(failed)?;
        Ok(Self {
            engine,
            linker,
            limits,
            busy: Arc::new(AtomicUsize::new(0)),
            ticking: Arc::new(Mutex::new(false)),
        })
    }

    /// Counts a call that is under way and makes sure the clock runs while it does. Idle plugins
    /// cost no wake-ups: the clock stops [`LINGER_TICKS`] after the last call ended.
    fn busy(&self) -> BusyGuard {
        self.busy.fetch_add(1, Ordering::SeqCst);
        let mut ticking = self.ticking.lock().unwrap_or_else(PoisonError::into_inner);
        if !*ticking {
            let engine = self.engine.clone();
            let busy = self.busy.clone();
            let flag = self.ticking.clone();
            let spawned = std::thread::Builder::new()
                .name("plugin-clock".into())
                .spawn(move || {
                    let mut idle = 0;
                    loop {
                        std::thread::sleep(TICK);
                        {
                            // Decided under the lock `busy()` takes after counting a call: a call
                            // either is seen here or finds the clock stopped and starts it.
                            let mut ticking = flag.lock().unwrap_or_else(PoisonError::into_inner);
                            if busy.load(Ordering::SeqCst) == 0 {
                                idle += 1;
                                if idle >= LINGER_TICKS {
                                    *ticking = false;
                                    return;
                                }
                            } else {
                                idle = 0;
                            }
                        }
                        engine.increment_epoch();
                    }
                });
            match spawned {
                Ok(_) => *ticking = true,
                Err(err) => tracing::error!(%err, "could not start the plugin clock"),
            }
        }
        BusyGuard(self.busy.clone())
    }

    #[cfg(test)]
    fn is_ticking(&self) -> bool {
        *self.ticking.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn ticks(deadline: Duration) -> u64 {
        // One more: the first tick may come right after the call starts.
        (deadline.as_millis() / TICK.as_millis()) as u64 + 2
    }
}

/// A plugin call under way (see [`Runtime::busy`]).
struct BusyGuard(Arc<AtomicUsize>);

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// How much an instance has used so far (see [`PluginLimiter`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Usage {
    /// Linear memories created.
    pub memories: usize,
    /// Tables created.
    pub tables: usize,
    /// The largest table, in elements.
    pub table_elements: usize,
    /// Linear memory of all memories together, at its peak, in bytes.
    pub memory_bytes: usize,
}

/// Caps what one instance may allocate (see [`MEMORY_LIMIT`] and the `MAX_*` limits) and notes
/// what it used. wasmtime asks it for every memory and table, also when one is created.
struct PluginLimiter {
    usage: Usage,
    /// Core instances one instance may create ([`MAX_INSTANCES`]; lower in the measurement).
    max_instances: usize,
    /// Linear memory of all memories now, in bytes.
    memory_now: usize,
    /// The growth approved last, taken back if it fails.
    pending: usize,
}

impl PluginLimiter {
    fn new() -> Self {
        Self {
            usage: Usage::default(),
            max_instances: MAX_INSTANCES,
            memory_now: 0,
            pending: 0,
        }
    }
}

impl wasmtime::ResourceLimiter for PluginLimiter {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let grow = desired.saturating_sub(current);
        let total = self.memory_now.saturating_add(grow);
        let allowed = total <= MEMORY_LIMIT && maximum.is_none_or(|max| desired <= max);
        if allowed {
            // A memory starts as a growth from nothing.
            if current == 0 {
                self.usage.memories += 1;
            }
            self.memory_now = total;
            self.pending = grow;
            self.usage.memory_bytes = self.usage.memory_bytes.max(total);
        }
        Ok(allowed)
    }

    fn memory_grow_failed(&mut self, _error: wasmtime::Error) -> wasmtime::Result<()> {
        self.memory_now = self.memory_now.saturating_sub(self.pending);
        self.pending = 0;
        Ok(())
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        if current == 0 {
            self.usage.tables += 1;
        }
        let allowed = desired <= MAX_TABLE_ELEMENTS && maximum.is_none_or(|max| desired <= max);
        if allowed {
            self.usage.table_elements = self.usage.table_elements.max(desired);
        }
        Ok(allowed)
    }

    fn instances(&self) -> usize {
        self.max_instances
    }

    fn tables(&self) -> usize {
        MAX_TABLES
    }

    fn memories(&self) -> usize {
        MAX_MEMORIES
    }
}

/// What one plugin's stores may reach.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sandbox {
    pub plugin_id: String,
    /// The installed copy, mounted read-only at `/plugin`.
    pub plugin_dir: PathBuf,
    /// The plugin's own data, mounted read-write at `/data`.
    pub data_dir: PathBuf,
    /// The folders the plugin may see besides its own (`permissions.read`, the chosen or default
    /// `permissions.folders`, the drives of `permissions.filesystem`), each checked by the
    /// [`MountPolicy`]; writable only for `permissions.folders[].write`.
    pub mounts: Vec<Mount>,
    /// Checks the mounts again whenever an instance starts (`None` in tests that mount nothing).
    pub policy: Option<MountPolicy>,
    pub hosts: Vec<HostRule>,
    /// `permissions.launcher.uriSchemes`: the URI schemes the store's actions may open.
    pub uri_schemes: Vec<String>,
    /// `permissions.filesystem`: the whole file system is in `mounts` (below `/host`).
    pub filesystem: bool,
    /// `permissions.registry`.
    pub registry: bool,
    pub home: Option<PathBuf>,
    /// Folders no path of a store may lead into when Questkeep launches or installs something:
    /// the installed plugins and their data, which plugins write to.
    pub protected: Vec<PathBuf>,
    /// `permissions.launcher.processNames`.
    pub launcher_names: Vec<String>,
    /// `permissions.login`, built into the window the shell opens.
    pub login: Option<LoginSetup>,
    pub services: PluginServices,
    /// The id of the store this sandbox belongs to, known once the plugin has said it.
    pub store_id: StoreId,
}

impl Sandbox {
    fn wasi(&self) -> std::result::Result<WasiCtx, String> {
        std::fs::create_dir_all(&self.data_dir).map_err(|e| {
            format!(
                "the plugin's data folder {} could not be created: {e}",
                self.data_dir.display()
            )
        })?;
        // Nothing is inherited: no environment, arguments, stdio or network.
        let mut builder = WasiCtxBuilder::new();
        builder
            .allow_blocking_current_thread(true)
            .allow_tcp(false)
            .allow_udp(false)
            .allow_ip_name_lookup(false);
        let mount = |builder: &mut WasiCtxBuilder, dir: &Path, guest: &str, perms: FsPerms| {
            builder
                .preopened_dir(dir, guest, perms)
                .map(|_| ())
                .map_err(|e| format!("the folder {} could not be opened: {e}", dir.display()))
        };
        mount(
            &mut builder,
            &self.plugin_dir,
            PLUGIN_MOUNT,
            FsPerms::ReadOnly,
        )?;
        mount(&mut builder, &self.data_dir, DATA_MOUNT, FsPerms::ReadWrite)?;
        for entry in &self.mounts {
            let dir = entry.host();
            // A store that is not installed has no folder: the plugin sees no mount.
            if !dir.is_dir() {
                continue;
            }
            // The folder may have turned into a link to Questkeep's data since the plugin loaded.
            if self
                .policy
                .as_ref()
                .is_some_and(|policy| !policy.still_allowed(entry))
            {
                tracing::warn!(
                    plugin = %self.plugin_id,
                    folder = %dir.display(),
                    "skipped a folder that leads into Questkeep's data folder"
                );
                continue;
            }
            let perms = if entry.writable() {
                FsPerms::ReadWrite
            } else {
                FsPerms::ReadOnly
            };
            if let Err(err) = mount(&mut builder, dir, entry.guest(), perms) {
                tracing::warn!(plugin = %self.plugin_id, %err, "skipped a folder permission");
            }
        }
        Ok(builder.build())
    }

    /// The real file behind a path the plugin sees, or `None` for a path outside its mounts.
    /// Good for what the host only reads (images).
    fn host_path(&self, guest: &str) -> Option<PathBuf> {
        self.resolve(guest, true)
    }

    /// What a path the plugin returns as a file of a game is on this PC: below a folder mount
    /// (`permissions.read` and `folders`) it is the real path, anything else is returned as it
    /// is. `/plugin` and `/data` never translate: the plugin writes `/data`, so a path there
    /// must not become something Questkeep launches. The same goes for every path that leads into
    /// the installed plugins or their data, also through the whole-file-system mount.
    fn translate(&self, path: &str) -> String {
        match self.resolve(path, false) {
            Some(host) if is_protected(&host, &self.protected) => path.to_string(),
            Some(host) => host.display().to_string(),
            None => path.to_string(),
        }
    }

    fn translate_action(&self, mut action: PlayAction) -> PlayAction {
        if action.kind == ActionKind::File {
            action.target = self.translate(&action.target);
        }
        action.working_dir = action.working_dir.map(|dir| self.translate(&dir));
        if matches!(
            action.tracking,
            TrackingMode::Directory | TrackingMode::CommandLine
        ) {
            action.tracking_path = action.tracking_path.map(|dir| self.translate(&dir));
        }
        action
    }

    fn translate_game(&self, mut game: ImportedGame) -> ImportedGame {
        game.install_dir = game.install_dir.map(|dir| self.translate(&dir));
        game.play_action = game.play_action.map(|a| self.translate_action(a));
        game
    }

    /// The launcher as far as the manifest declares its processes, its command's paths
    /// translated.
    fn translate_launcher(&self, process: LauncherProcess) -> Option<LauncherProcess> {
        let mut process = gate_launcher(process, &self.launcher_names)?;
        if let LauncherClose::Command(action) = process.close {
            process.close = LauncherClose::Command(self.translate_action(action));
        }
        Some(process)
    }

    /// `own`: `/plugin` and `/data` count as mounts too.
    fn resolve(&self, guest: &str, own: bool) -> Option<PathBuf> {
        let guest = guest.replace('\\', "/");
        if !guest.starts_with('/') || guest.split('/').any(|part| part == "..") {
            return None;
        }
        let mut roots: Vec<(&str, &Path)> = Vec::new();
        if own {
            roots.push((PLUGIN_MOUNT, &self.plugin_dir));
            roots.push((DATA_MOUNT, &self.data_dir));
        }
        roots.extend(self.mounts.iter().map(|m| (m.guest(), m.host())));
        roots
            .into_iter()
            .filter_map(|(root, dir)| {
                let below = guest.strip_prefix(root)?;
                (below.is_empty() || below.starts_with('/')).then(|| {
                    let mut path = dir.to_path_buf();
                    path.extend(below.split('/').filter(|p| !p.is_empty() && *p != "."));
                    (root.len(), path)
                })
            })
            .max_by_key(|(len, _)| *len)
            .map(|(_, path)| path)
    }
}

/// What the host functions of one instance work with.
struct HostState {
    wasi: WasiCtx,
    table: ResourceTable,
    limits: PluginLimiter,
    plugin_id: Arc<str>,
    hosts: Arc<[HostRule]>,
    http: ureq::Agent,
    sandbox: Arc<Sandbox>,
    /// Requests of the running call per host, reported to the activity log when it ends.
    traffic: BTreeMap<String, Traffic>,
    /// When the running call's deadline passes; host functions that can run long (SQLite)
    /// stop there, since the engine's interruption can't stop host code.
    call_ends: Instant,
}

/// What a store needs for its website session: its login setup, the service and the store id.
type WebSessionParts<'a> = (&'a LoginSetup, &'a Arc<dyn WebSession>, &'a str);

impl HostState {
    fn registry_allowed(&self) -> std::result::Result<(), String> {
        if self.sandbox.registry {
            Ok(())
        } else {
            Err(
                "the plugin has no permission to read the registry (permissions.registry in \
                 plugin.json)"
                    .into(),
            )
        }
    }

    fn filesystem_allowed(&self) -> std::result::Result<(), String> {
        if self.sandbox.filesystem {
            Ok(())
        } else {
            Err(
                "the plugin has no permission to read the file system (permissions.filesystem \
                 in plugin.json)"
                    .into(),
            )
        }
    }

    fn web_session(&self) -> std::result::Result<WebSessionParts<'_>, String> {
        let login = self.sandbox.login.as_ref().ok_or(
            "the plugin has no permission to use a website session (permissions.login in \
             plugin.json)",
        )?;
        if login.window.web_session.is_none() {
            return Err(
                "the plugin declares no website session (permissions.login.session)".into(),
            );
        }
        let web = self
            .sandbox
            .services
            .web
            .as_ref()
            .ok_or("website sessions are not available here")?;
        let store = self
            .sandbox
            .store_id
            .get()
            .ok_or("the store is not ready yet")?;
        Ok((login, web, store))
    }
}

/// A path of this PC as the plugin sees it.
fn guest(native: &Path) -> String {
    questkeep_plugin_sdk::host_path(&native.to_string_lossy())
        .unwrap_or_else(|| native.display().to_string())
}

impl WasiView for HostState {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

impl host::Host for HostState {
    fn log(&mut self, level: host::LogLevel, message: String) {
        let plugin = &*self.plugin_id;
        // Warnings and errors also go to the activity log (its system part).
        let source = format!("plugin:{plugin}");
        match level {
            host::LogLevel::Debug => tracing::debug!(plugin, "{message}"),
            host::LogLevel::Info => tracing::info!(plugin, "{message}"),
            host::LogLevel::Warn => {
                tracing::warn!(target: "activity", source = source.as_str(), kind = "log", "{message}");
            }
            host::LogLevel::Error => {
                tracing::error!(target: "activity", source = source.as_str(), kind = "log", "{message}");
            }
        }
    }

    fn platform(&mut self) -> String {
        if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        }
        .into()
    }

    fn known_folder(&mut self, name: String) -> Option<String> {
        self.filesystem_allowed().ok()?;
        known_folder_path(&name, self.sandbox.home.as_deref()).map(|p| guest(&p))
    }

    fn registry_read(&mut self, path: String) -> std::result::Result<Option<String>, String> {
        self.registry_allowed()?;
        Ok(questkeep_store_api::platform::registry_value(&path))
    }

    fn registry_enum(&mut self, path: String) -> std::result::Result<Vec<String>, String> {
        self.registry_allowed()?;
        Ok(questkeep_store_api::platform::registry_subkeys(&path))
    }

    fn uninstall_entries(&mut self) -> std::result::Result<Vec<host::UninstallEntry>, String> {
        self.registry_allowed()?;
        Ok(questkeep_store_api::platform::uninstall_entries()
            .into_iter()
            .map(|e| host::UninstallEntry {
                key: e.key,
                display_name: e.display_name,
                publisher: e.publisher,
                install_location: e.install_location,
                uninstall_string: e.uninstall_string,
                display_icon: e.display_icon,
            })
            .collect())
    }

    fn appx_packages(&mut self) -> std::result::Result<Vec<host::AppxPackage>, String> {
        self.registry_allowed()?;
        Ok(questkeep_store_api::platform::appx_packages()
            .into_iter()
            .map(|p| host::AppxPackage {
                full_name: p.full_name,
                root: guest(&p.root),
                app_ids: p.app_ids,
            })
            .collect())
    }

    fn sqlite_query(
        &mut self,
        path: String,
        sql: String,
        params: Vec<String>,
    ) -> std::result::Result<String, String> {
        self.filesystem_allowed()?;
        let host_path = self
            .sandbox
            .host_path(&path)
            .ok_or_else(|| format!("\"{path}\" is not a path below /host"))?;
        let rows = questkeep_store_api::sqlite::query_rows(
            &host_path,
            "database",
            &sql,
            &params,
            self.call_ends,
        )
        .map_err(|e| e.to_string())?;
        serde_json::to_string(&rows).map_err(|e| e.to_string())
    }

    fn secret_get(&mut self, key: String) -> std::result::Result<Option<String>, String> {
        check_secret(&key, None)?;
        self.sandbox
            .services
            .secrets
            .load(&secret_entry(&self.plugin_id, &key))
            .map_err(|e| e.to_string())
    }

    fn secret_set(&mut self, key: String, value: String) -> std::result::Result<(), String> {
        check_secret(&key, Some(&value))?;
        self.sandbox
            .services
            .secrets
            .save(&secret_entry(&self.plugin_id, &key), &value)
            .map_err(|e| e.to_string())
    }

    fn secret_delete(&mut self, key: String) -> std::result::Result<(), String> {
        check_secret(&key, None)?;
        self.sandbox
            .services
            .secrets
            .delete(&secret_entry(&self.plugin_id, &key))
            .map_err(|e| e.to_string())
    }

    fn session_refresh(&mut self) -> std::result::Result<Option<String>, String> {
        let (login, web, store) = self.web_session()?;
        web.refresh(store, &login.window)
    }

    fn session_renew(&mut self) -> std::result::Result<Option<String>, String> {
        let (login, web, store) = self.web_session()?;
        let Some(url) = login
            .window
            .web_session
            .as_ref()
            .and_then(|page| page.renew_url.as_deref())
        else {
            return Ok(None);
        };
        web.renew(store, &login.window, url)
    }

    fn http_request(
        &mut self,
        request: host::Request,
    ) -> std::result::Result<host::Response, String> {
        let url = PluginUrl::check(&self.hosts, &request.url)?;
        let host = url
            .as_str()
            .parse::<ureq::http::Uri>()
            .ok()
            .and_then(|uri| uri.host().map(str::to_ascii_lowercase))
            .unwrap_or_default();
        let answer = self.send(request);
        self.traffic.entry(host).or_default().add(counted(&answer));
        answer
    }
}

impl HostState {
    fn send(&mut self, request: host::Request) -> std::result::Result<host::Response, String> {
        tracing::debug!(plugin = &*self.plugin_id, method = %request.method, url = %request.url, "plugin request");
        let mut builder = ureq::http::Request::builder()
            .method(request.method.as_str())
            .uri(request.url.as_str());
        for (name, value) in &request.headers {
            builder = builder.header(name.as_str(), value.as_str());
        }
        let invalid = |e: ureq::http::Error| format!("the request is not valid: {e}");
        let answer = match request.body {
            Some(body) => self.http.run(builder.body(body).map_err(invalid)?),
            None => self.http.run(builder.body(()).map_err(invalid)?),
        };
        let mut response = answer.map_err(|e| e.to_string())?;
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_string())))
            .collect();
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_RESPONSE_BYTES)
            .read_to_vec()
            .map_err(|e| match e {
                ureq::Error::BodyExceedsLimit(_) => format!(
                    "the answer is larger than {} MB",
                    MAX_RESPONSE_BYTES / (1024 * 1024)
                ),
                other => other.to_string(),
            })?;
        Ok(host::Response {
            status: response.status().as_u16(),
            headers,
            body,
        })
    }
}

/// One request as the activity log counts it: an error or an error status counts as failed.
fn counted(answer: &std::result::Result<host::Response, String>) -> Traffic {
    match answer {
        Ok(response) => Traffic {
            requests: 1,
            bytes: response.body.len() as u64,
            failed: u64::from(response.status >= 400),
        },
        Err(_) => Traffic {
            requests: 1,
            bytes: 0,
            failed: 1,
        },
    }
}

/// A web address a plugin handed to the host that its `permissions.http` rules cover: what the
/// host requests for it (HTTP calls) or fetches and shows (image addresses). Made only by
/// [`PluginUrl::check`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PluginUrl(String);

impl PluginUrl {
    pub fn check(rules: &[HostRule], url: &str) -> std::result::Result<Self, String> {
        check_url(rules, url)?;
        Ok(Self(url.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

/// Whether the plugin may request this URL: https (or http where declared) on a declared host.
fn check_url(rules: &[HostRule], url: &str) -> std::result::Result<(), String> {
    let uri: ureq::http::Uri = url
        .parse()
        .map_err(|_| format!("\"{url}\" is not a valid address"))?;
    let (Some(scheme), Some(host)) = (uri.scheme_str(), uri.host()) else {
        return Err(format!("\"{url}\" is not a complete web address"));
    };
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return Err(format!(
            "only https addresses can be requested, not {scheme}"
        ));
    }
    // `user@host` is refused: some clients read it differently.
    if uri.authority().is_some_and(|a| a.as_str().contains('@')) {
        return Err(format!("\"{url}\" names a user; that is not allowed"));
    }
    let port = uri.port_u16();
    if host_allowed(rules, scheme, host, port) {
        Ok(())
    } else if scheme.eq_ignore_ascii_case("http") && host_allowed(rules, "https", host, None) {
        Err(format!(
            "{host} may only be requested over https (the plugin does not declare http://{host})"
        ))
    } else {
        Err(format!(
            "the plugin has no permission to request {host} (it is not listed under \
             permissions.http in plugin.json)"
        ))
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "plugin requests: no redirects, every status passed on"
)]
fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(HTTP_TIMEOUT))
        .user_agent(concat!("Questkeep/", env!("CARGO_PKG_VERSION")))
        // The plugin gets every answer, also 404 and friends.
        .http_status_as_error(false)
        // A redirect may point at a host the plugin did not declare: the plugin gets the
        // redirect itself and has to ask again.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .build()
        .into()
}

/// The icon as it may be put into the page: plugins hand in markup, so anything that could run
/// code, restyle the app or load something is replaced by [`GENERIC_ICON`]. A first pass: the UI
/// sanitizes it again (`SafeSvg`) before it goes into the page.
pub fn sanitize_icon(svg: &str) -> &str {
    let trimmed = svg.trim();
    let lower = trimmed.to_ascii_lowercase();
    let harmless = lower.starts_with("<svg")
        && ![
            "<script",
            "onload=",
            "javascript:",
            "<foreignobject",
            "<style",
            "<image",
            "<iframe",
            "<object",
            "<embed",
        ]
        .iter()
        .any(|bad| lower.contains(bad))
        && !has_event_handler(&lower);
    if harmless { trimmed } else { GENERIC_ICON }
}

/// Whether the (lowercase) markup has an event handler attribute: `onclick=`, `onerror =`, ...
fn has_event_handler(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    lower.match_indices("on").any(|(at, _)| {
        let starts_word = at == 0
            || bytes[at - 1].is_ascii_whitespace()
            || matches!(bytes[at - 1], b'"' | b'\x27' | b'/');
        let rest = &lower[at + 2..];
        let name = rest.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        starts_word && name.len() < rest.len() && name.trim_start().starts_with('=')
    })
}

struct Live {
    store: Store<HostState>,
    bindings: bindings::Provider,
}

#[derive(Default)]
struct Slot {
    live: Option<Live>,
    /// The plugin was unloaded: no new instance is made.
    closed: bool,
}

/// A store implemented by a plugin's WASM component.
pub struct WasmProvider {
    runtime: Arc<Runtime>,
    component: Component,
    sandbox: Sandbox,
    id: String,
    name: String,
    icon: String,
    /// The deprecated `shop_url` of older plugins, offered as a "Buy from" entry.
    shop_url: Option<String>,
    /// The last `describe` answer.
    described: RwLock<ProviderDescriptor>,
    /// The last settings handed to `configure`, replayed into a fresh instance.
    config: Mutex<Option<serde_json::Value>>,
    slot: Mutex<Slot>,
}

impl WasmProvider {
    /// Compiles the component, starts it and asks what it is.
    ///
    /// `compiled` keeps the machine code of this plugin between runs (see
    /// [`compiled::compile`]).
    pub(crate) fn load(
        runtime: Arc<Runtime>,
        wasm: &Path,
        compiled: &CompiledCache,
        sandbox: Sandbox,
    ) -> Result<Self> {
        // Each store of a plugin has its own id, and so its own website session.
        let sandbox = Sandbox {
            store_id: StoreId::default(),
            ..sandbox
        };
        let file = wasm
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        // Read into memory: the installed file stays free to be replaced or deleted.
        let bytes = std::fs::read(wasm).map_err(|e| PluginError::io(wasm, e))?;
        let started = std::time::Instant::now();
        let component = compiled::compile(&runtime.engine, &bytes, &file, compiled).map_err(|err| {
            tracing::warn!(plugin = %sandbox.plugin_id, error = ?err, "invalid store component");
            PluginError::Load(format!(
                "{file} is not a store plugin for this version of Questkeep (it must be a \
                 WebAssembly component built for wasm32-wasip2): {}.",
                err.root_cause()
            ))
        })?;
        let compiled_in = started.elapsed();
        let busy = runtime.busy();
        let mut live = instantiate(&runtime, &component, &sandbox).map_err(|err| {
            tracing::warn!(plugin = %sandbox.plugin_id, error = ?err, "store did not start");
            PluginError::Load(format!(
                "{file} could not be started: {}.",
                err.root_cause()
            ))
        })?;
        let started_in = started.elapsed();
        live.store
            .set_epoch_deadline(Runtime::ticks(runtime.limits.quick));
        let described = describe(&mut live).map_err(|err| {
            PluginError::Load(format!(
                "{file} did not describe its store: {}.",
                err.root_cause()
            ))
        })?;
        tracing::debug!(
            plugin = %sandbox.plugin_id,
            compile_ms = compiled_in.as_millis() as u64,
            instantiate_ms = (started_in - compiled_in).as_millis() as u64,
            describe_ms = (started.elapsed() - started_in).as_millis() as u64,
            "loaded {file}"
        );

        let plugin = &sandbox.plugin_id;
        let _ = sandbox.store_id.set(described.id.clone());
        let own_id = described.id == *plugin
            || described
                .id
                .strip_prefix(plugin.as_str())
                .is_some_and(|rest| rest.starts_with('-'));
        if !own_id || !is_valid_id(&described.id) {
            return Err(PluginError::Load(format!(
                "The store id \"{}\" does not belong to the plugin: it must be \"{plugin}\" or \
                 start with \"{plugin}-\".",
                described.id
            )));
        }
        if described.name.trim().is_empty() {
            return Err(PluginError::Load(format!(
                "The store \"{}\" has no name.",
                described.id
            )));
        }
        drop(busy);
        Ok(Self {
            id: described.id.clone(),
            name: described.name.trim().to_string(),
            icon: sanitize_icon(&described.icon_svg).to_string(),
            shop_url: described
                .shop_url
                .clone()
                .filter(|url| url.starts_with("https://")),
            described: RwLock::new(described),
            config: Mutex::new(None),
            slot: Mutex::new(Slot {
                live: Some(live),
                closed: false,
            }),
            runtime,
            component,
            sandbox,
        })
    }

    /// Stops the store for good (its plugin was unloaded): the instance is dropped and later
    /// calls fail.
    pub(crate) fn close(&self) {
        let mut slot = self.slot();
        slot.closed = true;
        slot.live = None;
    }

    fn slot(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn described(&self) -> std::sync::RwLockReadGuard<'_, ProviderDescriptor> {
        self.described
            .read()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `work` in the instance (a new one when the last call broke it) with a deadline.
    fn run<T>(
        &self,
        deadline: Duration,
        work: impl FnOnce(&mut Live) -> wasmtime::Result<T>,
    ) -> std::result::Result<T, ProviderError> {
        let mut slot = self.slot();
        // The clock runs while this call does (starting a fresh instance included).
        let _busy = self.runtime.busy();
        if slot.closed {
            return Err(ProviderError::NotFound(format!(
                "The {} plugin is not loaded any more.",
                self.name
            )));
        }
        if slot.live.is_none() {
            let mut live = instantiate(&self.runtime, &self.component, &self.sandbox)
                .map_err(|err| self.failure(&err, self.runtime.limits.quick))?;
            // The new instance knows nothing of the settings the old one was given.
            let config = self
                .config
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let Some(config) = config {
                live.store
                    .set_epoch_deadline(Runtime::ticks(self.runtime.limits.quick));
                live.store.data_mut().call_ends = Instant::now() + self.runtime.limits.quick;
                let args = encode(&CallArgs::config(&config))?;
                match live
                    .bindings
                    .call_call(&mut live.store, Method::Configure.name(), &args)
                {
                    Ok(_) => {}
                    Err(err) => return Err(self.failure(&err, self.runtime.limits.quick)),
                }
            }
            tracing::info!(provider = %self.id, "started a fresh plugin instance");
            slot.live = Some(live);
        }
        let Some(live) = slot.live.as_mut() else {
            return Err(ProviderError::Unsupported);
        };
        live.store.set_epoch_deadline(Runtime::ticks(deadline));
        live.store.data_mut().call_ends = Instant::now() + deadline;
        let result = work(live);
        self.report_traffic(std::mem::take(&mut live.store.data_mut().traffic));
        match result {
            Ok(value) => Ok(value),
            Err(err) => {
                // Whatever state the instance is in now, it is not trusted again.
                slot.live = None;
                Err(self.failure(&err, deadline))
            }
        }
    }

    /// Hands a call's requests to the activity log, which sums them per run (a sync, a fetch
    /// job, a command) and host.
    fn report_traffic(&self, traffic: BTreeMap<String, Traffic>) {
        for (host, counts) in traffic {
            questkeep_store_api::traffic::note(&self.sandbox.plugin_id, &host, counts);
        }
    }

    fn failure(&self, err: &wasmtime::Error, deadline: Duration) -> ProviderError {
        let timed_out = err.downcast_ref::<wasmtime::Trap>() == Some(&wasmtime::Trap::Interrupt);
        tracing::warn!(provider = %self.id, timed_out, error = ?err, "plugin call failed");
        ProviderError::Parse(if timed_out {
            format!(
                "The {} plugin did not answer within {} seconds and was stopped.",
                self.name,
                deadline.as_secs().max(1)
            )
        } else {
            format!(
                "The {} plugin stopped with an error: {}.",
                self.name,
                err.root_cause()
            )
        })
    }

    fn call<T: DeserializeOwned>(
        &self,
        method: Method,
        args: &CallArgs,
    ) -> std::result::Result<T, ProviderError> {
        let args = encode(args)?;
        let deadline = if is_slow(method) {
            self.runtime.limits.slow
        } else {
            self.runtime.limits.quick
        };
        let answer = self
            .run(deadline, |live| {
                live.bindings
                    .call_call(&mut live.store, method.name(), &args)
            })?
            .map_err(|err| self.provider_error(err))?;
        serde_json::from_str(&answer).map_err(|err| {
            tracing::warn!(provider = %self.id, method = method.name(), %err, "unreadable plugin answer");
            ProviderError::Parse(format!(
                "The {} plugin gave an answer Questkeep does not understand ({}).",
                self.name,
                method.name()
            ))
        })
    }

    /// For the methods that cannot report errors: the default answer, and a log line.
    fn call_or_default<T: DeserializeOwned + Default>(&self, method: Method, args: &CallArgs) -> T {
        self.call(method, args).unwrap_or_else(|err| {
            if !matches!(err, ProviderError::Unsupported) {
                tracing::warn!(provider = %self.id, method = method.name(), %err, "plugin call failed");
            }
            T::default()
        })
    }

    fn provider_error(&self, err: bindings::ProviderError) -> ProviderError {
        match err {
            bindings::ProviderError::NotFound(m) => ProviderError::NotFound(m),
            bindings::ProviderError::Io(m) => ProviderError::Io {
                path: format!("a file of the {} plugin", self.name),
                source: std::io::Error::other(m),
            },
            bindings::ProviderError::Parse(m) => ProviderError::Parse(m),
            bindings::ProviderError::Unsupported => ProviderError::Unsupported,
            bindings::ProviderError::NotConfigured(m) => ProviderError::NotConfigured(m),
            bindings::ProviderError::Network(m) => ProviderError::Network(m),
        }
    }

    /// Asks the plugin again what it is (after `configure`); the fixed parts stay.
    fn refresh(&self) {
        let fresh = self.run(self.runtime.limits.quick, describe);
        match fresh {
            Ok(fresh) if fresh.id == self.id => {
                *self
                    .described
                    .write()
                    .unwrap_or_else(PoisonError::into_inner) = fresh;
            }
            Ok(fresh) => {
                tracing::warn!(provider = %self.id, now = %fresh.id, "a plugin store changed its id; ignored");
            }
            Err(err) => tracing::warn!(provider = %self.id, %err, "could not describe the store"),
        }
    }

    /// A play action of a store call, its file paths translated.
    fn action(&self, method: Method, args: &CallArgs) -> Option<PlayAction> {
        let action: Option<PlayAction> = self.call_or_default(method, args);
        action.map(|a| self.sandbox.translate_action(a))
    }

    fn images(&self, method: Method, source_game_id: &str) -> Vec<ImageCandidate> {
        self.call_or_default::<Vec<wire::ImageCandidate>>(method, &CallArgs::game(source_game_id))
            .into_iter()
            .filter_map(|candidate| match candidate {
                wire::ImageCandidate::Url(url) => {
                    self.image_url(url, method.name()).map(ImageCandidate::Url)
                }
                wire::ImageCandidate::File(path) => {
                    let host = self.sandbox.host_path(&path);
                    if host.is_none() {
                        tracing::warn!(provider = %self.id, path, "image outside the plugin's folders");
                    }
                    host.map(ImageCandidate::File)
                }
            })
            .collect()
    }

    /// An image address of the plugin, kept only when its `permissions.http` rules cover it:
    /// Questkeep fetches and shows these, so an undeclared host would be a way for data to leave
    /// the PC around the declared ones.
    fn image_url(&self, url: String, what: &str) -> Option<String> {
        match PluginUrl::check(&self.sandbox.hosts, &url) {
            Ok(url) => Some(url.into_string()),
            Err(err) => {
                tracing::warn!(provider = %self.id, what, %err, "dropped an image address of a plugin");
                None
            }
        }
    }
}

fn encode(args: &CallArgs) -> std::result::Result<String, ProviderError> {
    serde_json::to_string(args).map_err(|e| ProviderError::Parse(e.to_string()))
}

fn instantiate(
    runtime: &Runtime,
    component: &Component,
    sandbox: &Sandbox,
) -> wasmtime::Result<Live> {
    instantiate_with(runtime, component, sandbox, PluginLimiter::new())
}

fn instantiate_with(
    runtime: &Runtime,
    component: &Component,
    sandbox: &Sandbox,
    limits: PluginLimiter,
) -> wasmtime::Result<Live> {
    let state = HostState {
        wasi: sandbox.wasi().map_err(wasmtime::Error::msg)?,
        table: ResourceTable::new(),
        limits,
        plugin_id: sandbox.plugin_id.as_str().into(),
        hosts: sandbox.hosts.clone().into(),
        http: http_agent(),
        sandbox: Arc::new(sandbox.clone()),
        traffic: BTreeMap::new(),
        call_ends: Instant::now() + runtime.limits.quick,
    };
    let mut store = Store::new(&runtime.engine, state);
    store.limiter(|state| &mut state.limits);
    store.set_epoch_deadline(Runtime::ticks(runtime.limits.quick));
    let bindings = bindings::Provider::instantiate(&mut store, component, &runtime.linker)?;
    Ok(Live { store, bindings })
}

fn describe(live: &mut Live) -> wasmtime::Result<ProviderDescriptor> {
    let json = live.bindings.call_describe(&mut live.store)?;
    serde_json::from_str(&json)
        .map_err(|e| wasmtime::Error::msg(format!("the description is not valid ({e})")))
}

impl LibraryProvider for WasmProvider {
    fn id(&self) -> &str {
        &self.id
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn icon_svg(&self) -> &str {
        &self.icon
    }

    fn plugin_id(&self) -> Option<&str> {
        Some(&self.sandbox.plugin_id)
    }

    fn can_scan(&self) -> bool {
        self.described().can_scan
    }

    fn scan_installed(&self) -> std::result::Result<Vec<ImportedGame>, ProviderError> {
        let games: Vec<ImportedGame> = self.call(Method::ScanInstalled, &CallArgs::none())?;
        Ok(games
            .into_iter()
            .map(|g| self.sandbox.translate_game(g))
            .collect())
    }

    fn can_scan_owned(&self) -> bool {
        self.described().can_scan_owned
    }

    fn scan_owned(
        &self,
        config: &serde_json::Value,
    ) -> std::result::Result<Vec<ImportedGame>, ProviderError> {
        let games: Vec<ImportedGame> = self.call(Method::ScanOwned, &CallArgs::config(config))?;
        Ok(games
            .into_iter()
            .map(|g| self.sandbox.translate_game(g))
            .collect())
    }

    fn install_action(&self, source_game_id: &str) -> Option<PlayAction> {
        self.action(Method::InstallAction, &CallArgs::game(source_game_id))
    }

    fn can_uninstall(&self) -> bool {
        self.described().can_uninstall
    }

    fn uninstall_action(&self, source_game_id: &str) -> Option<PlayAction> {
        self.action(Method::UninstallAction, &CallArgs::game(source_game_id))
    }

    fn has_launcher_pages(&self) -> bool {
        self.described().has_launcher_pages
    }

    fn launcher_page(&self, source_game_id: &str) -> Option<PlayAction> {
        self.action(Method::LauncherPage, &CallArgs::game(source_game_id))
    }

    fn scan_categories(
        &self,
        config: &serde_json::Value,
    ) -> std::result::Result<Option<HashMap<String, Vec<String>>>, ProviderError> {
        self.call(Method::ScanCategories, &CallArgs::config(config))
    }

    fn can_write_categories(&self) -> bool {
        self.described().can_write_categories
    }

    fn write_categories(
        &self,
        config: &serde_json::Value,
        desired: &HashMap<String, Vec<String>>,
    ) -> std::result::Result<(), ProviderError> {
        let args = CallArgs {
            categories: desired.clone(),
            ..CallArgs::config(config)
        };
        self.call(Method::WriteCategories, &args)
    }

    fn metadata(
        &self,
        source_game_id: &str,
    ) -> std::result::Result<Option<GameMetadata>, ProviderError> {
        self.call(Method::Metadata, &CallArgs::game(source_game_id))
    }

    fn player_count(
        &self,
        source_game_id: &str,
    ) -> std::result::Result<Option<u32>, ProviderError> {
        self.call(Method::PlayerCount, &CallArgs::game(source_game_id))
    }

    fn news(&self, source_game_id: &str) -> std::result::Result<Option<GameNews>, ProviderError> {
        let news: Option<GameNews> = self.call(Method::News, &CallArgs::game(source_game_id))?;
        Ok(news.map(|mut news| {
            for item in &mut news.items {
                item.image = item
                    .image
                    .take()
                    .and_then(|url| self.image_url(url, "news"));
            }
            news
        }))
    }

    fn achievements(
        &self,
        config: &serde_json::Value,
        source_game_id: &str,
    ) -> std::result::Result<Option<Achievements>, ProviderError> {
        let args = CallArgs {
            game_id: source_game_id.to_string(),
            ..CallArgs::config(config)
        };
        let achievements: Option<Achievements> = self.call(Method::Achievements, &args)?;
        Ok(achievements.map(|mut achievements| {
            for achievement in &mut achievements.unlocked {
                achievement.icon = achievement
                    .icon
                    .take()
                    .and_then(|url| self.image_url(url, "achievements"));
            }
            achievements
        }))
    }

    fn configure(&self, config: &serde_json::Value) {
        *self.config.lock().unwrap_or_else(PoisonError::into_inner) = Some(config.clone());
        self.call_or_default::<()>(Method::Configure, &CallArgs::config(config));
        self.refresh();
    }

    fn cover_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        self.images(Method::CoverCandidates, source_game_id)
    }

    fn covers_are_low_quality(&self, source_game_id: &str) -> bool {
        self.call_or_default(Method::CoversAreLowQuality, &CallArgs::game(source_game_id))
    }

    fn background_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        self.images(Method::BackgroundCandidates, source_game_id)
    }

    fn icon_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        self.images(Method::IconCandidates, source_game_id)
    }

    fn launch_with_args(&self, source_game_id: &str, args: &str) -> Option<PlayAction> {
        let call = CallArgs {
            args: args.to_string(),
            ..CallArgs::game(source_game_id)
        };
        self.action(Method::LaunchWithArgs, &call)
    }

    fn launcher(&self) -> Option<PlayAction> {
        let action = self.described().launcher.clone()?;
        Some(self.sandbox.translate_action(action))
    }

    fn launcher_process(&self) -> Option<LauncherProcess> {
        let process = self.described().launcher_process.clone()?;
        self.sandbox.translate_launcher(process)
    }

    /// `permissions.launcher.uriSchemes`: what the manifest declares, nothing the plugin says
    /// at run time.
    fn uri_schemes(&self) -> Vec<String> {
        self.sandbox.uri_schemes.clone()
    }

    fn account(&self) -> Option<&dyn AccountAuth> {
        (self.sandbox.login.is_some() && self.described().has_account)
            .then_some(self as &dyn AccountAuth)
    }

    fn is_installed(&self) -> bool {
        self.described().installed
    }

    fn has_owned_source(&self, config: &serde_json::Value) -> bool {
        self.call_or_default(Method::HasOwnedSource, &CallArgs::config(config))
    }

    /// Plugin stores get option switches only: credentials would put secrets in their hands.
    fn settings(&self) -> StoreSettings {
        StoreSettings {
            options: self.described().settings.options.clone(),
            credentials: None,
            notice: self.described().settings.notice.clone(),
        }
    }

    /// The options of the last `describe`, after `configure` with `config` when that differs from
    /// what the store last got (its options may follow its settings). An older plugin's shop URL
    /// becomes its "Buy from" entry.
    fn add_game_options(&self, config: &serde_json::Value) -> Vec<AddGameOption> {
        let stale = self
            .config
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_none_or(|last| last != config);
        if stale {
            self.configure(config);
        }
        let mut options: Vec<AddGameOption> = self
            .described()
            .add_game_options
            .iter()
            .cloned()
            .filter_map(|option| {
                crate::access::gate_add_game_option(option, &self.sandbox.launcher_names)
            })
            .collect();
        if let Some(url) = &self.shop_url
            && !options.iter().any(|o| o.section == AddGameSection::Buy)
        {
            options.push(AddGameOption::buy("shop", self.name.clone()).opening_browser(url));
        }
        options
    }

    fn run_add_game_option(&self, option_id: &str) -> std::result::Result<(), ProviderError> {
        let args = CallArgs {
            option_id: option_id.to_string(),
            ..CallArgs::none()
        };
        self.call(Method::RunAddGameOption, &args)
    }
}

impl AccountAuth for WasmProvider {
    fn status(&self) -> AccountStatus {
        let info: AccountInfo = self.call_or_default(Method::AccountStatus, &CallArgs::none());
        AccountStatus {
            provider: self.id.clone(),
            name: self.name.clone(),
            signed_in: info.signed_in,
            display_name: info.display_name,
            supports_code_sign_in: info.supports_code_sign_in,
            code_url: info.code_url,
            code_hint: info.code_hint,
        }
    }

    fn login_url(&self) -> String {
        self.sandbox
            .login
            .as_ref()
            .map(|login| login.url.clone())
            .unwrap_or_default()
    }

    fn login_window(&self) -> LoginWindow {
        self.sandbox
            .login
            .as_ref()
            .map(|login| login.window.clone())
            .unwrap_or(LoginWindow {
                title: Default::default(),
                // No login permission: a window that can go nowhere.
                domains: vec!["invalid".into()].into(),
                rule: None,
                user_agent: None,
                script: None,
                web_session: None,
                capture: |_| None,
            })
    }

    fn sign_in_with_code(&self, input: &str) -> std::result::Result<(), AuthError> {
        let args = CallArgs {
            input: input.to_string(),
            ..CallArgs::none()
        };
        self.call::<()>(Method::SignInWithCode, &args)
            .map_err(|e| match e {
                ProviderError::Network(m) => AuthError::Network(m),
                other => AuthError::Rejected(other.to_string()),
            })
    }

    fn sign_out(&self) -> std::result::Result<(), AuthError> {
        self.call::<()>(Method::SignOut, &CallArgs::none())
            .map_err(|e| AuthError::Rejected(e.to_string()))?;
        let has_session = self
            .sandbox
            .login
            .as_ref()
            .is_some_and(|login| login.window.web_session.is_some());
        if let (true, Some(web)) = (has_session, self.sandbox.services.web.as_ref()) {
            web.clear(&self.id).map_err(AuthError::Storage)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harmless_icons_pass_and_others_become_the_generic_one() {
        let good = r#"<svg viewBox="0 0 24 24"><path d="M1 1h2" stroke="currentColor"/></svg>"#;
        assert_eq!(sanitize_icon(good), good);
        assert_eq!(sanitize_icon(&format!("  {good}\n")), good);
        // "on" inside harmless words and values is fine.
        let on = r#"<svg><path d="M1 1" stroke-linejoin="round" font="mono=1"/></svg>"#;
        assert_eq!(sanitize_icon(on), on);
        for bad in [
            "",
            "<p>hi</p>",
            "<?xml version=\"1.0\"?><svg/>",
            "<svg><script>alert(1)</script></svg>",
            "<svg><SCRIPT>alert(1)</SCRIPT></svg>",
            "<svg onload=\"alert(1)\"/>",
            "<svg OnLoad=alert(1)></svg>",
            "<svg><a href=\"javascript:alert(1)\">x</a></svg>",
            "<svg><a href=\"JavaScript:alert(1)\">x</a></svg>",
            "<svg><foreignObject><body/></foreignObject></svg>",
            "<svg><image onerror=\"alert(1)\" href=\"x\"/></svg>",
            "<svg><g onclick = 'x()'/></svg>",
            "<svg><style>.app{display:none}</style></svg>",
            "<svg><image href=\"https://evil.example/beacon\"/></svg>",
            "<svg><iframe srcdoc=\"x\"/></svg>",
        ] {
            assert_eq!(sanitize_icon(bad), GENERIC_ICON, "{bad}");
        }
        assert_eq!(sanitize_icon(GENERIC_ICON), GENERIC_ICON);
    }

    fn rules(entries: &[&str]) -> Vec<HostRule> {
        entries.iter().filter_map(|e| HostRule::parse(e)).collect()
    }

    #[test]
    fn requests_count_their_bytes_and_failures() {
        let answer = |status: u16, body: &[u8]| {
            Ok(host::Response {
                status,
                headers: Vec::new(),
                body: body.to_vec(),
            })
        };
        let mut total = Traffic::default();
        total.add(counted(&answer(200, b"hello")));
        total.add(counted(&answer(404, b"no")));
        total.add(counted(&Err("offline".into())));
        assert_eq!(
            total,
            Traffic {
                requests: 3,
                bytes: 7,
                failed: 2
            }
        );
    }

    #[test]
    fn requests_need_a_declared_host() {
        let rules = rules(&["api.example.com", "*.cdn.example.com", "http://localhost"]);
        assert!(check_url(&rules, "https://api.example.com/v1/games?x=1").is_ok());
        assert!(check_url(&rules, "https://API.example.com:8443/").is_ok());
        assert!(check_url(&rules, "https://img.cdn.example.com/a.png").is_ok());
        assert!(check_url(&rules, "http://localhost:8080/x").is_ok());
        let err = check_url(&rules, "http://api.example.com/").unwrap_err();
        assert!(err.contains("only be requested over https"), "{err}");
        let err = check_url(&rules, "https://evil.example.net/").unwrap_err();
        assert!(
            err.contains("no permission to request evil.example.net"),
            "{err}"
        );
        // The host is what counts, not what the address looks like.
        assert!(check_url(&rules, "https://api.example.com@evil.net/").is_err());
        assert!(check_url(&rules, "https://evil.net/?api.example.com").is_err());
        assert!(check_url(&rules, "https://evil.net/#@api.example.com").is_err());
        assert!(check_url(&rules, "https://api.example.com.evil.net/").is_err());
        assert!(check_url(&rules, "file:///C:/secret.txt").is_err());
        assert!(check_url(&rules, "ftp://api.example.com/").is_err());
        assert!(check_url(&rules, "/relative").is_err());
        assert!(check_url(&rules, "not a url").is_err());
        assert!(check_url(&[], "https://api.example.com/").is_err());
    }

    #[test]
    fn plain_http_rules_name_this_pc_or_the_local_network_and_may_pin_a_port() {
        let rules = rules(&[
            "http://127.0.0.1:8080",
            "http://192.168.1.20",
            "http://[::1]:9000",
        ]);
        assert_eq!(rules.len(), 3);
        assert!(check_url(&rules, "http://127.0.0.1:8080/api").is_ok());
        assert!(
            check_url(&rules, "http://127.0.0.1/api").is_err(),
            "other port"
        );
        assert!(check_url(&rules, "http://127.0.0.1:8081/api").is_err());
        assert!(check_url(&rules, "http://192.168.1.20/x").is_ok());
        assert!(check_url(&rules, "http://192.168.1.20:80/x").is_ok());
        assert!(check_url(&rules, "http://192.168.1.21/x").is_err());
        assert!(check_url(&rules, "http://[::1]:9000/x").is_ok());
        assert!(check_url(&rules, "http://[0:0:0:0:0:0:0:1]:9000/x").is_ok());
        assert!(check_url(&rules, "http://[::1]:9001/x").is_err());
        // An internet host is never a plain http rule.
        assert!(HostRule::parse("http://example.com").is_none());
        assert!(check_url(&[], "http://user@127.0.0.1:8080/").is_err());
    }

    #[test]
    fn image_addresses_of_plugins_must_be_on_declared_hosts() {
        let rules = rules(&["api.example.com", "*.cdn.example.com"]);
        let kept = |url: &str| PluginUrl::check(&rules, url).is_ok();
        assert!(kept("https://img.cdn.example.com/cover.png"));
        assert!(kept("https://api.example.com/icon.png"));
        assert!(!kept("https://evil.example/?d=secret"));
        assert!(!kept("http://img.cdn.example.com/cover.png"));
        assert!(!kept("http://192.168.1.1/router.png"));
        assert!(!kept("data:image/png;base64,AAAA"));
        assert!(!kept("file:///C:/secret.png"));
    }

    #[test]
    fn the_limiter_caps_memory_over_all_memories_and_table_size() {
        use wasmtime::ResourceLimiter;
        let mut limiter = PluginLimiter::new();
        let mb = 1024 * 1024;
        assert!(limiter.memory_growing(0, 200 * mb, None).unwrap());
        // A second memory counts against the same budget.
        assert!(!limiter.memory_growing(0, 100 * mb, None).unwrap());
        assert!(limiter.memory_growing(0, 50 * mb, None).unwrap());
        // A growth that fails is taken back.
        limiter
            .memory_grow_failed(wasmtime::Error::msg("no"))
            .unwrap();
        assert!(limiter.memory_growing(0, 56 * mb, None).unwrap());
        assert!(!limiter.memory_growing(56 * mb, 57 * mb, None).unwrap());
        assert!(!limiter.memory_growing(0, mb, Some(mb / 2)).unwrap());
        assert_eq!(limiter.usage.memories, 3);
        assert_eq!(limiter.usage.memory_bytes, 256 * mb);

        assert!(limiter.table_growing(0, 100, None).unwrap());
        assert!(
            limiter
                .table_growing(100, MAX_TABLE_ELEMENTS, None)
                .unwrap()
        );
        assert!(
            !limiter
                .table_growing(100, MAX_TABLE_ELEMENTS + 1, None)
                .unwrap()
        );
        assert_eq!(limiter.usage.tables, 1);
        assert_eq!(limiter.usage.table_elements, MAX_TABLE_ELEMENTS);
        assert_eq!(
            (limiter.memories(), limiter.tables(), limiter.instances()),
            (MAX_MEMORIES, MAX_TABLES, MAX_INSTANCES)
        );
    }

    /// What the published store plugins need (review M11): loads each `provider.wasm` from the
    /// plugin repositories next to this one, asks it to describe itself and prints the memories,
    /// tables, largest table, peak memory and the fewest core instances it starts with. Ignored:
    /// it needs those checkouts (`cargo test -p questkeep-plugins --lib measure_store_plugins
    /// -- --ignored --nocapture`; `QUESTKEEP_PLUGIN_REPOS` names their folder when it is not the
    /// one this repository is in). The `MAX_*` limits above stay far above what it prints.
    #[test]
    #[ignore = "needs the store plugin repositories next to this one"]
    #[expect(
        clippy::print_stdout,
        reason = "a measurement: its output is the result"
    )]
    fn measure_store_plugins() {
        let root = std::env::var_os("QUESTKEEP_PLUGIN_REPOS")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."));
        let runtime = Runtime::new(CallLimits::default()).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let mut measured = 0;
        for name in [
            "bsmanager",
            "curseforge",
            "modrinth",
            "prism",
            "recomplauncher",
        ] {
            let wasm = root.join(format!("questkeep-plugin-{name}/provider.wasm"));
            let Ok(bytes) = std::fs::read(&wasm) else {
                println!("{name}: no {}", wasm.display());
                continue;
            };
            let component = Component::new(&runtime.engine, &bytes).unwrap();
            let data = tmp.path().join(name);
            std::fs::create_dir_all(&data).unwrap();
            let sandbox = Sandbox {
                plugin_id: name.into(),
                plugin_dir: wasm.parent().unwrap().to_path_buf(),
                data_dir: data,
                ..Sandbox::default()
            };
            let _busy = runtime.busy();
            let instances = (1..=MAX_INSTANCES)
                .find(|&n| {
                    let mut limits = PluginLimiter::new();
                    limits.max_instances = n;
                    instantiate_with(&runtime, &component, &sandbox, limits).is_ok()
                })
                .expect("starts within MAX_INSTANCES");
            let mut live = instantiate(&runtime, &component, &sandbox).unwrap();
            describe(&mut live).unwrap();
            let usage = live.store.data().limits.usage;
            println!(
                "{name}: instances {instances}, memories {}, tables {}, largest table {}, \
                 memory {} KiB",
                usage.memories,
                usage.tables,
                usage.table_elements,
                usage.memory_bytes / 1024
            );
            assert!(usage.memories * 4 <= MAX_MEMORIES, "{name}");
            assert!(usage.tables * 4 <= MAX_TABLES, "{name}");
            assert!(usage.table_elements * 4 <= MAX_TABLE_ELEMENTS, "{name}");
            assert!(instances * 4 <= MAX_INSTANCES, "{name}");
            measured += 1;
        }
        assert!(
            measured > 0,
            "no store plugin found next to this repository"
        );
    }

    #[test]
    fn the_clock_runs_only_while_calls_are_under_way() {
        let runtime = Runtime::new(CallLimits::default()).unwrap();
        assert!(!runtime.is_ticking());
        let first = runtime.busy();
        let second = runtime.busy();
        assert!(runtime.is_ticking());
        drop(first);
        std::thread::sleep(TICK * (LINGER_TICKS + 5));
        assert!(runtime.is_ticking(), "a call is still under way");
        drop(second);
        let deadline = std::time::Instant::now() + TICK * (LINGER_TICKS + 30);
        while runtime.is_ticking() {
            assert!(
                std::time::Instant::now() < deadline,
                "the clock did not stop"
            );
            std::thread::sleep(TICK);
        }
        // A new call starts it again.
        let _again = runtime.busy();
        assert!(runtime.is_ticking());
    }

    #[test]
    fn guest_paths_map_into_the_mounts_only() {
        let sandbox = Sandbox {
            plugin_id: "p".into(),
            plugin_dir: PathBuf::from("/host/plugins/p"),
            data_dir: PathBuf::from("/host/plugin-data/p"),
            mounts: vec![
                Mount::for_tests("/games/store", "/store", false),
                Mount::for_tests("/games/deep", "/store/deep", false),
            ],
            hosts: Vec::new(),
            ..Sandbox::default()
        };
        let path = |guest: &str| sandbox.host_path(guest);
        assert_eq!(
            path("/plugin/img/a.png"),
            Some(PathBuf::from("/host/plugins/p/img/a.png"))
        );
        assert_eq!(path("/data"), Some(PathBuf::from("/host/plugin-data/p")));
        assert_eq!(
            path("/store/x/./y.jpg"),
            Some(PathBuf::from("/games/store/x/y.jpg"))
        );
        assert_eq!(
            path("/store/deep/z.jpg"),
            Some(PathBuf::from("/games/deep/z.jpg"))
        );
        assert_eq!(
            path("\\plugin\\a.png"),
            Some(PathBuf::from("/host/plugins/p/a.png"))
        );
        for outside in [
            "/plugin/../secret",
            "/plugins/x",
            "/etc/passwd",
            "plugin/a.png",
            "C:/Windows/x.png",
            "/storeroom/a",
            "",
        ] {
            assert_eq!(path(outside), None, "{outside}");
        }
    }

    fn folder_sandbox() -> Sandbox {
        Sandbox {
            plugin_id: "p".into(),
            plugin_dir: PathBuf::from("/host/plugins/p"),
            data_dir: PathBuf::from("/host/plugin-data/p"),
            mounts: vec![
                Mount::for_tests("/games/instances", "/instances", false),
                Mount::for_tests("/games/more", "/instances/more", false),
            ],
            hosts: Vec::new(),
            ..Sandbox::default()
        }
    }

    #[test]
    fn paths_below_a_folder_mount_become_real_paths() {
        let sandbox = folder_sandbox();
        let host = |guest: &str| PathBuf::from(sandbox.translate(guest));
        assert_eq!(
            host("/instances/My Instance/Beat Saber.exe"),
            PathBuf::from("/games/instances/My Instance/Beat Saber.exe")
        );
        // The mount itself, with trailing slashes and dots, and the longest mount wins.
        assert_eq!(host("/instances"), PathBuf::from("/games/instances"));
        assert_eq!(host("/instances/"), PathBuf::from("/games/instances"));
        assert_eq!(
            host("/instances//a/./b/"),
            PathBuf::from("/games/instances/a/b")
        );
        assert_eq!(host("/instances/more/x"), PathBuf::from("/games/more/x"));
        assert_eq!(
            host("\\instances\\a\\b.exe"),
            PathBuf::from("/games/instances/a/b.exe")
        );
    }

    #[test]
    fn other_paths_stay_as_they_are() {
        let sandbox = folder_sandbox();
        for same in [
            // Escapes out of the mount are not resolved, not even partly.
            "/instances/../x",
            "/instances/a/../../x",
            "/instances/..",
            // Not below a mount: the name has to match whole parts, and case.
            "/instancesx/a.exe",
            "/Instances/a.exe",
            "/INSTANCES",
            "/other/a.exe",
            "C:/Games/a.exe",
            "D:\\Games\\a.exe",
            "relative/a.exe",
            "",
            // The plugin's own folders never become launchable: it writes /data.
            "/data/evil.exe",
            "/plugin/a.exe",
        ] {
            assert_eq!(sandbox.translate(same), same);
        }
        // Images may still come from the plugin's own folders.
        assert_eq!(
            sandbox.host_path("/data/a.png"),
            Some(PathBuf::from("/host/plugin-data/p/a.png"))
        );
    }

    #[test]
    fn play_actions_and_games_translate_their_file_paths() {
        let sandbox = folder_sandbox();
        let mut action = PlayAction::file("/instances/Game/Game.exe");
        action.working_dir = Some("/instances/Game".into());
        action.args = Some("/instances/not-a-path".into());
        action.tracking = TrackingMode::Directory;
        action.tracking_path = Some("/instances/Game".into());
        let done = sandbox.translate_action(action.clone());
        assert_eq!(
            PathBuf::from(&done.target),
            PathBuf::from("/games/instances/Game/Game.exe")
        );
        assert_eq!(
            PathBuf::from(done.working_dir.unwrap()),
            PathBuf::from("/games/instances/Game")
        );
        assert_eq!(
            PathBuf::from(done.tracking_path.unwrap()),
            PathBuf::from("/games/instances/Game")
        );
        assert_eq!(done.args.as_deref(), Some("/instances/not-a-path"));
        // A URI is not a path; a tracked name is not either.
        let mut uri = PlayAction::uri("/instances/x");
        uri.tracking = TrackingMode::Name;
        uri.tracking_path = Some("/instances/x".into());
        assert_eq!(sandbox.translate_action(uri.clone()), uri);
        // A folder named on the command line is a path, also for a URI launch.
        uri.tracking = TrackingMode::CommandLine;
        assert_eq!(
            sandbox
                .translate_action(uri)
                .tracking_path
                .map(PathBuf::from),
            Some(PathBuf::from("/games/instances/x"))
        );

        let mut game = ImportedGame::installed("1", "G");
        game.install_dir = Some("/instances/Game".into());
        game.play_action = Some(PlayAction::file("/instances/Game/Game.exe"));
        let game = sandbox.translate_game(game);
        assert_eq!(
            PathBuf::from(game.install_dir.unwrap()),
            PathBuf::from("/games/instances/Game")
        );
        assert_eq!(
            PathBuf::from(game.play_action.unwrap().target),
            PathBuf::from("/games/instances/Game/Game.exe")
        );
    }

    #[test]
    fn slow_and_quick_methods() {
        assert!(is_slow(Method::ScanInstalled) && is_slow(Method::Metadata));
        assert!(!is_slow(Method::Configure) && !is_slow(Method::InstallAction));
        assert_eq!(Runtime::ticks(Duration::from_secs(10)), 102);
        assert!(Runtime::ticks(Duration::ZERO) >= 1);
    }
}
