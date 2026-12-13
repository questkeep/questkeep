//! Battle.net provider, Windows only.
//!
//! The Battle.net agent keeps its installs in `%ProgramData%\Battle.net\Agent\product.db`, a
//! protobuf file: repeated field 1 is one install with the install id (`1`, e.g. `hs_beta`), the
//! product code (`2`, e.g. `hsb`), the settings (`3`, whose field 1 is the install folder) and the
//! cached state (`4`, whose field 1 holds `installed` and `playable`). An install that is still
//! downloading has `installed` = 0 and is skipped. Next to it, `aggregate.json` lists the
//! installed games the way the Battle.net app shows them: name, `battlenet://` launch URI, box
//! art and the executable used for the icon. The agent rewrites both files often, so reads are
//! retried briefly.
//!
//! Games start through `battlenet://game/<product code>` and uninstall through the "Blizzard
//! Uninstaller" command of the game's Windows "Apps" entry (`--uid=<install id>`).
//!
//! Owned games come from the Battle.net account website, the way Playnite's Battle.net library
//! reads them: the login window signs in on account.battle.net in a browser profile of its own
//! ([`WebAccount`]), and before a scan a hidden window opens the account page, whose script reads
//! `/api/games-and-subs` (and the BattleTag from `/api/details`) with that session and reports
//! them through [`CAPTURE_PREFIX`]. Each game account's `titleId` is the product's four-letter
//! code as a big-endian number (`WTCG` = 1465140039), which maps to the install's product code.
//! Classic games bought as CD keys (`/api/classic-games`) are not installed through Battle.net and
//! are left out.

/// The store's logo: a monochrome SVG drawn with `currentColor` (see THIRD_PARTY_NOTICES.md).
pub const ICON: &str = include_str!("../icon.svg");

// Logic derived from Playnite (MIT), see THIRD_PARTY_NOTICES.md

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use chrono::DateTime;
use serde::Deserialize;

use questkeep_store_api::auth::{
    AccountAuth, LoginWindow, WebAccount, WebAccountSpec, WebSessionPage, capture_whole, lit,
};
use questkeep_store_api::model::{ImportedGame, PlayAction};
use questkeep_store_api::protobuf::{Field, bytes_field, fields, string_field, varint_field};
use questkeep_store_api::shop::ShopPages;
use questkeep_store_api::{AddGameOption, ImageCandidate, LibraryProvider, ProviderError};

/// Codes are redeemed in the account overview ("Redeem a code").
const SHOP: ShopPages = ShopPages {
    redeem_url: Some("https://account.battle.net/"),
    ..ShopPages::web("https://shop.battle.net/")
};

pub const BATTLENET_SOURCE: &str = "battlenet";
/// Product codes of the agent and the Battle.net app itself.
const NOT_GAMES: [&str; 2] = ["agent", "bna"];
/// The page the login window opens; it signs in through Battle.net's own login and ends on the
/// account overview. The hidden window opens it too: it renews the session's cookies.
pub const LOGIN_URL: &str = "https://account.battle.net/oauth2/authorization/account-settings";
pub const SESSION_URL: &str = LOGIN_URL;
/// Navigations to this address carry what the account page reported; the window never loads it.
pub const CAPTURE_PREFIX: &str = "https://questkeep.invalid/battlenet-session";
/// A capture this recent is reused (the scan right after signing in).
const CAPTURE_REUSE_SECS: i64 = 120;
/// Product codes that differ from the lower-case title code.
const CODE_OVERRIDES: [(&str, &str); 3] = [("wtcg", "hsb"), ("fen", "fenris"), ("vipr", "viper")];

/// What the account sign-in needs to know about Battle.net.
pub const ACCOUNT_SPEC: WebAccountSpec = WebAccountSpec {
    provider: BATTLENET_SOURCE,
    name: "Battle.net",
    login_url: LOGIN_URL,
    capture_prefix: CAPTURE_PREFIX,
    // `session.js` runs on Battle.net pages. On the account site (after the login, or while the
    // session is still valid) it reads the owned games and the BattleTag with the page's own
    // session and reports them. On a login page the hidden window reports a signed-out session.
    window: LoginWindow {
        title: lit("Sign in to Battle.net"),
        domains: Cow::Borrowed(&[]),
        rule: None,
        user_agent: None,
        script: None,
        web_session: Some(WebSessionPage {
            store_name: lit("Battle.net"),
            url: lit(SESSION_URL),
            script: lit(include_str!("session.js")),
            renew_url: None,
            token_cookie: None,
        }),
        capture: |url| capture_whole(url, CAPTURE_PREFIX),
    },
};

/// The four-letter code packed into an account `titleId` (`1465140039` → `WTCG`).
pub fn title_code(title_id: i64) -> Option<String> {
    let bytes = u32::try_from(title_id).ok()?.to_be_bytes();
    let code: String = bytes
        .iter()
        .skip_while(|&&b| b == 0)
        .map(|&b| b as char)
        .collect();
    (!code.is_empty() && code.chars().all(|c| c.is_ascii_alphanumeric())).then_some(code)
}

/// The install product code (the game's id here) for a title code.
pub fn product_code(title_code: &str) -> String {
    let lower = title_code.to_ascii_lowercase();
    CODE_OVERRIDES
        .iter()
        .find(|(title, _)| *title == lower)
        .map_or(lower, |(_, code)| (*code).to_string())
}

/// One owned title as the account page reports it (`games` capture parameter).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OwnedTitle {
    title_id: i64,
    #[serde(default)]
    localized_game_name: Option<String>,
}

/// Owned games from the `games` capture parameter (the `gameAccounts` list of
/// `/api/games-and-subs`): one per product, ids as install product codes.
pub fn parse_owned(json: &str) -> Result<Vec<ImportedGame>, ProviderError> {
    let titles: Vec<OwnedTitle> = serde_json::from_str(json)
        .map_err(|e| ProviderError::Parse(format!("Battle.net games list: {e}")))?;
    let mut games: Vec<ImportedGame> = Vec::new();
    for title in titles {
        let Some(code) = title_code(title.title_id).map(|c| product_code(&c)) else {
            tracing::debug!(title = title.title_id, "unknown Battle.net title id");
            continue;
        };
        // Several game accounts (e.g. WoW regions) share one product.
        if games.iter().any(|g| g.source_game_id == code) {
            continue;
        }
        let name = title
            .localized_game_name
            .as_deref()
            .map(clean_name)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| code.clone());
        let mut game = ImportedGame::installed(code, name);
        game.installed = false;
        games.push(game);
    }
    Ok(games)
}

/// Strips trademark signs and surplus whitespace from a title.
fn clean_name(name: &str) -> String {
    name.replace(['\u{2122}', '\u{00ae}', '\u{00a9}'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// One install from `product.db`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductInstall {
    /// Install id, e.g. `hs_beta`; the uninstaller's `--uid`.
    pub uid: String,
    /// Product code, e.g. `hsb`; the game's id in Questkeep and in `battlenet://game/`.
    pub product_code: String,
    pub install_path: Option<String>,
    pub installed: bool,
}

/// The scheme of every URI Battle.net actions open.
const URI_SCHEME: &str = "battlenet";

/// `battlenet://game/<code>` for a product code made of `[a-z0-9_]` (the client takes them in
/// lowercase, as `aggregate.json` lists them); `None` for anything else.
fn game_uri(code: &str) -> Option<String> {
    let plain = !code.is_empty()
        && code
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    plain.then(|| format!("{URI_SCHEME}://game/{code}"))
}

/// One entry of `aggregate.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct AggregateGame {
    pub product_id: String,
    pub name: Option<String>,
    pub box_art_uri: Option<String>,
    /// The executable the Battle.net app takes the game's icon from.
    pub icon_path: Option<String>,
    /// Unix seconds; 0 when never played.
    pub last_played_timestamp: i64,
}

#[derive(Deserialize)]
struct Aggregate {
    #[serde(default)]
    installed: Vec<AggregateGame>,
}

/// Parses `product.db`. Installs without a product code are skipped.
pub fn parse_product_db(data: &[u8]) -> Result<Vec<ProductInstall>, ProviderError> {
    let top = fields(data)
        .ok_or_else(|| ProviderError::Parse("product.db is not a valid protobuf file".into()))?;
    Ok(top
        .iter()
        .filter_map(|(number, field)| match field {
            Field::Bytes(install) if *number == 1 => fields(install),
            _ => None,
        })
        .filter_map(|install| {
            let settings = bytes_field(&install, 3).and_then(fields);
            let base_state = bytes_field(&install, 4)
                .and_then(fields)
                .and_then(|state| bytes_field(&state, 1).and_then(fields));
            Some(ProductInstall {
                uid: string_field(&install, 1)?,
                product_code: string_field(&install, 2)?,
                install_path: settings.and_then(|s| string_field(&s, 1)),
                installed: base_state.and_then(|s| varint_field(&s, 1)) == Some(1),
            })
        })
        .collect())
}

pub fn parse_aggregate(text: &str) -> Result<Vec<AggregateGame>, ProviderError> {
    serde_json::from_str::<Aggregate>(text)
        .map(|a| a.installed)
        .map_err(|e| ProviderError::Parse(format!("aggregate.json: {e}")))
}

/// Reads a file the agent may be writing right now: while it is locked, a few tries 100 ms
/// apart. Any other error (a missing file above all) is returned at once.
fn read_busy(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut tries = 0;
    loop {
        match std::fs::read(path) {
            Err(e) if tries < 5 && is_locked(&e) => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
            other => return other,
        }
    }
}

/// Whether a read failed because another program holds the file (Windows sharing and lock
/// violations, which std reports as these kinds or only by their codes).
fn is_locked(e: &std::io::Error) -> bool {
    const ERROR_SHARING_VIOLATION: i32 = 32;
    const ERROR_LOCK_VIOLATION: i32 = 33;
    matches!(
        e.kind(),
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ResourceBusy
    ) || (cfg!(windows)
        && matches!(
            e.raw_os_error(),
            Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION)
        ))
}

/// `%ProgramData%\Battle.net\Agent`.
fn default_agent_dir() -> PathBuf {
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
        .join(r"Battle.net\Agent")
}

/// `Battle.net.exe` of the Battle.net app's own "Apps" entry (the one whose uninstall command
/// names `uid=battle.net`), when the file exists.
fn client_from_entries(
    entries: &[questkeep_store_api::platform::UninstallEntry],
) -> Option<PathBuf> {
    entries
        .iter()
        .filter(|e| {
            e.uninstall_string
                .as_deref()
                .is_some_and(|u| u.to_ascii_lowercase().contains("uid=battle.net"))
        })
        .filter_map(|e| e.install_location.as_deref())
        .map(|dir| PathBuf::from(dir.trim().trim_end_matches(['\\', '/'])).join("Battle.net.exe"))
        .find(|exe| exe.is_file())
}

/// Where uninstall commands come from.
enum Uninstallers {
    /// The Windows "Apps" list of this machine.
    System,
    /// Fixed `(install id, command)` pairs, for tests.
    #[cfg_attr(not(test), allow(dead_code))]
    Fixed(Vec<(String, String)>),
}

pub struct BattleNetProvider {
    /// The agent's data folder (`product.db`, `aggregate.json`); `None` off Windows.
    agent_dir: Option<PathBuf>,
    uninstallers: Uninstallers,
    account: Option<Arc<WebAccount>>,
}

impl BattleNetProvider {
    pub fn detect() -> Self {
        Self {
            agent_dir: cfg!(windows).then(default_agent_dir),
            uninstallers: Uninstallers::System,
            account: None,
        }
    }

    /// Adds the account sign-in, which lists owned games that are not installed.
    pub fn with_account(mut self, account: Arc<WebAccount>) -> Self {
        self.account = Some(account);
        self
    }

    /// Reads `product.db` and `aggregate.json` from `agent_dir` (tests and tools).
    pub fn with_agent_dir(agent_dir: PathBuf, uninstallers: Vec<(String, String)>) -> Self {
        Self {
            agent_dir: Some(agent_dir),
            uninstallers: Uninstallers::Fixed(uninstallers),
            account: None,
        }
    }

    fn installs(&self) -> Result<Vec<ProductInstall>, ProviderError> {
        let Some(dir) = &self.agent_dir else {
            return Err(ProviderError::NotFound(
                "Battle.net is not installed".into(),
            ));
        };
        let path = dir.join("product.db");
        let data = read_busy(&path).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => {
                ProviderError::NotFound("Battle.net is not installed".into())
            }
            _ => ProviderError::Io {
                path: path.display().to_string(),
                source: err,
            },
        })?;
        parse_product_db(&data)
    }

    /// `aggregate.json` by product code. Missing or broken only costs names and artwork.
    fn aggregate(&self) -> HashMap<String, AggregateGame> {
        let Some(dir) = &self.agent_dir else {
            return HashMap::new();
        };
        let parsed = read_busy(&dir.join("aggregate.json"))
            .map_err(|e| ProviderError::NotFound(e.to_string()))
            .and_then(|data| parse_aggregate(&String::from_utf8_lossy(&data)));
        match parsed {
            Ok(games) => games
                .into_iter()
                .map(|g| (g.product_id.to_lowercase(), g))
                .collect(),
            Err(err) => {
                tracing::debug!(%err, "no Battle.net aggregate.json");
                HashMap::new()
            }
        }
    }

    /// The uninstall command for an install id, from its Windows "Apps" entry.
    fn uninstall_command(&self, uid: &str) -> Option<String> {
        let needle = format!("--uid={uid}");
        let matches = |command: &str| {
            command
                .split_whitespace()
                .any(|arg| arg.trim_matches('"') == needle)
        };
        match &self.uninstallers {
            Uninstallers::Fixed(list) => list
                .iter()
                .find(|(id, _)| id == uid)
                .map(|(_, command)| command.clone()),
            Uninstallers::System => questkeep_store_api::platform::uninstall_entries()
                .into_iter()
                .filter_map(|e| e.uninstall_string)
                .find(|command| matches(command)),
        }
    }

    fn game_installs(&self) -> Result<Vec<ProductInstall>, ProviderError> {
        Ok(self
            .installs()?
            .into_iter()
            .filter(|i| i.installed && !NOT_GAMES.contains(&i.product_code.as_str()))
            .collect())
    }

    fn install(&self, product_code: &str) -> Option<ProductInstall> {
        self.game_installs()
            .ok()?
            .into_iter()
            .find(|i| i.product_code.eq_ignore_ascii_case(product_code))
    }
}

impl LibraryProvider for BattleNetProvider {
    fn id(&self) -> &str {
        BATTLENET_SOURCE
    }

    fn name(&self) -> &str {
        "Battle.net"
    }

    /// Battle.net ends web sessions on its own after a while (Playnite's Battle.net library has
    /// the same issue), so the owned games may need a fresh sign-in now and then.
    fn settings(&self) -> questkeep_store_api::settings::StoreSettings {
        questkeep_store_api::settings::StoreSettings {
            notice: Some(
                "Battle.net signs you out after a while. Sign in again when newly bought games are missing.".into(),
            ),
            ..Default::default()
        }
    }

    fn add_game_options(&self, config: &serde_json::Value) -> Vec<AddGameOption> {
        SHOP.entries(self.name(), self.is_installed(), config)
    }

    fn icon_svg(&self) -> &'static str {
        crate::ICON
    }

    fn can_scan(&self) -> bool {
        self.agent_dir.is_some()
    }

    fn scan_installed(&self) -> Result<Vec<ImportedGame>, ProviderError> {
        let aggregate = self.aggregate();
        let mut games: Vec<ImportedGame> = self
            .game_installs()?
            .into_iter()
            .filter_map(|install| {
                let code = install.product_code.to_lowercase();
                // Built from the checked code, never from aggregate.json's `launch_uri`.
                let Some(uri) = game_uri(&code) else {
                    tracing::warn!(
                        code = install.product_code,
                        "skipping a Battle.net game whose product code is not plain"
                    );
                    return None;
                };
                let info = aggregate.get(&code);
                let name = info
                    .and_then(|i| i.name.clone())
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| install.product_code.clone());
                Some(ImportedGame {
                    install_dir: install.install_path.map(|p| p.replace('/', "\\")),
                    play_action: Some(PlayAction::uri(uri)),
                    last_played: info
                        .map(|i| i.last_played_timestamp)
                        .filter(|&t| t > 0)
                        .and_then(|t| DateTime::from_timestamp(t, 0)),
                    ..ImportedGame::installed(code, name)
                })
            })
            .collect();
        games.sort_by_cached_key(|g| (g.name.to_lowercase(), g.source_game_id.clone()));
        Ok(games)
    }

    fn can_scan_owned(&self) -> bool {
        self.account.is_some()
    }

    fn scan_owned(&self, _config: &serde_json::Value) -> Result<Vec<ImportedGame>, ProviderError> {
        let Some(account) = &self.account else {
            return Err(ProviderError::Unsupported);
        };
        let capture = account.capture(CAPTURE_REUSE_SECS)?;
        let games = capture.get("games").ok_or_else(|| {
            ProviderError::Parse("The Battle.net account page did not list any games.".into())
        })?;
        parse_owned(games)
    }

    fn account(&self) -> Option<&dyn AccountAuth> {
        self.account.as_deref().map(|a| a as &dyn AccountAuth)
    }

    /// Starts the Battle.net app (Windows; found through its "Apps" entry).
    fn launcher(&self) -> Option<PlayAction> {
        if !matches!(self.uninstallers, Uninstallers::System) {
            return None;
        }
        let exe = client_from_entries(&questkeep_store_api::platform::uninstall_entries())?;
        Some(PlayAction::file(exe.to_string_lossy()))
    }

    /// The client as a running program and how to close it (only when it is installed).
    fn launcher_process(&self) -> Option<questkeep_store_api::model::LauncherProcess> {
        use questkeep_store_api::model::{ActionKind, LauncherClose, LauncherProcess};
        let launcher = self.launcher().filter(|a| a.kind == ActionKind::File)?;
        Some(LauncherProcess {
            process_names: vec!["Battle.net.exe".into()],
            close: {
                let mut action = launcher;
                action.args = Some("--exec=shutdown".into());
                LauncherClose::Command(action)
            },
        })
    }

    /// Opens the game's page in Battle.net, which offers the install.
    fn install_action(&self, source_game_id: &str) -> Option<PlayAction> {
        self.agent_dir.as_ref()?;
        game_uri(source_game_id).map(PlayAction::uri)
    }

    /// Only `battlenet://game/<code>`.
    fn uri_schemes(&self) -> Vec<String> {
        vec![URI_SCHEME.into()]
    }

    fn can_uninstall(&self) -> bool {
        self.agent_dir.is_some()
    }

    /// The Blizzard Uninstaller, which asks for confirmation.
    fn uninstall_action(&self, source_game_id: &str) -> Option<PlayAction> {
        let install = self.install(source_game_id)?;
        let (program, args) = questkeep_store_api::platform::split_command_line(
            &self.uninstall_command(&install.uid)?,
        )?;
        let mut action = PlayAction::file(program);
        action.args = Some(args).filter(|a| !a.is_empty());
        Some(action)
    }

    fn cover_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        self.aggregate()
            .remove(&source_game_id.to_lowercase())
            .and_then(|g| g.box_art_uri)
            .and_then(ImageCandidate::url)
            .into_iter()
            .collect()
    }

    /// The executable the Battle.net app takes the icon from.
    fn icon_candidates(&self, source_game_id: &str) -> Vec<ImageCandidate> {
        self.aggregate()
            .remove(&source_game_id.to_lowercase())
            .and_then(|g| g.icon_path)
            .map(|p| PathBuf::from(p.replace('/', "\\")))
            .filter(|p| p.is_file())
            .map(ImageCandidate::File)
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use questkeep_store_api::protobuf::write_varint;

    #[test]
    fn finds_the_client_from_its_apps_entry() {
        use questkeep_store_api::platform::UninstallEntry;
        let tmp = tempfile::tempdir().unwrap();
        let entry = |uninstall: &str| UninstallEntry {
            key: "Battle.net".into(),
            install_location: Some(tmp.path().to_string_lossy().into_owned()),
            uninstall_string: Some(uninstall.into()),
            ..UninstallEntry::default()
        };
        let own = entry(r#""C:\x\Battle.net-Setup.exe" --uid=battle.net --lang=enUS"#);
        let other = entry(r#""C:\x\Battle.net-Setup.exe" --uid=wow --lang=enUS"#);
        assert_eq!(client_from_entries(std::slice::from_ref(&own)), None);
        std::fs::write(tmp.path().join("Battle.net.exe"), "x").unwrap();
        assert_eq!(client_from_entries(&[other]), None);
        assert_eq!(
            client_from_entries(&[own]),
            Some(tmp.path().join("Battle.net.exe"))
        );
    }

    #[test]
    fn launcher_is_none_for_fixed_data() {
        let p = BattleNetProvider::with_agent_dir(PathBuf::from("agent"), Vec::new());
        assert!(p.launcher().is_none());
    }

    #[test]
    fn launcher_process_is_none_without_the_launcher() {
        assert!(
            BattleNetProvider::with_agent_dir(PathBuf::from("agent"), Vec::new())
                .launcher_process()
                .is_none()
        );
    }

    fn bytes(number: u64, data: &[u8], out: &mut Vec<u8>) {
        write_varint(number << 3 | 2, out);
        write_varint(data.len() as u64, out);
        out.extend_from_slice(data);
    }

    fn uint(number: u64, value: u64, out: &mut Vec<u8>) {
        write_varint(number << 3, out);
        write_varint(value, out);
    }

    /// One `product.db` install as the agent writes it (with unrelated fields around).
    fn install(uid: &str, code: &str, path: &str, installed: bool) -> Vec<u8> {
        let mut settings = Vec::new();
        bytes(1, path.as_bytes(), &mut settings);
        bytes(2, b"eu", &mut settings);
        uint(3, 0, &mut settings);
        let mut base = Vec::new();
        uint(1, u64::from(installed), &mut base);
        uint(2, u64::from(installed), &mut base);
        bytes(7, b"1.2.3", &mut base);
        let mut state = Vec::new();
        bytes(1, &base, &mut state);
        write_varint(2 << 3 | 1, &mut state);
        state.extend_from_slice(&[0; 8]);
        let mut out = Vec::new();
        bytes(1, uid.as_bytes(), &mut out);
        bytes(2, code.as_bytes(), &mut out);
        bytes(3, &settings, &mut out);
        bytes(4, &state, &mut out);
        uint(7, 0, &mut out);
        out
    }

    fn product_db() -> Vec<u8> {
        let mut db = Vec::new();
        for entry in [
            install("agent", "agent", "C:/ProgramData/Battle.net/Agent", true),
            install(
                "battle.net",
                "bna",
                "C:/Program Files (x86)/Battle.net",
                true,
            ),
            install("hs_beta", "hsb", "F:/Battle.net/Hearthstone", true),
            install("diablo3", "d3", "F:/Battle.net/Diablo III", false),
            install("wow", "wow", "F:/World of Warcraft", true),
        ] {
            bytes(1, &entry, &mut db);
        }
        bytes(3, b"\x0a\x05other", &mut db);
        db
    }

    const AGGREGATE: &str = r#"{"installed":[{
        "box_art_uri":"https://bnetxboxassets.akamaized.net/hsb/box-deDE.webp",
        "icon_index":0,"icon_path":"F:/Battle.net/Hearthstone/Hearthstone Beta Launcher.exe",
        "last_played_timestamp":1761380000,"launch_uri":"battlenet://game/hsb",
        "logo_art_uri":"https://bnetxboxassets.akamaized.net/hsb/logo-deDE.webp",
        "name":"Hearthstone","product_id":"hsb"}]}"#;

    #[test]
    fn parses_product_db_installs() {
        let installs = parse_product_db(&product_db()).unwrap();
        assert_eq!(installs.len(), 5);
        assert_eq!(
            installs[2],
            ProductInstall {
                uid: "hs_beta".into(),
                product_code: "hsb".into(),
                install_path: Some("F:/Battle.net/Hearthstone".into()),
                installed: true,
            }
        );
        assert!(!installs[3].installed, "still downloading");
        assert!(parse_product_db(b"\x0a\xff").is_err());
        assert!(parse_product_db(b"").unwrap().is_empty());
    }

    fn provider(with_aggregate: bool) -> (tempfile::TempDir, BattleNetProvider) {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("product.db"), product_db()).unwrap();
        if with_aggregate {
            std::fs::write(tmp.path().join("aggregate.json"), AGGREGATE).unwrap();
        }
        let provider = BattleNetProvider::with_agent_dir(
            tmp.path().to_path_buf(),
            vec![(
                "hs_beta".into(),
                r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=deDE --uid=hs_beta --displayname="Hearthstone""#.into(),
            )],
        );
        (tmp, provider)
    }

    #[test]
    fn scans_installed_games_with_aggregate_details() {
        let (_tmp, provider) = provider(true);
        let games = provider.scan_installed().unwrap();
        let ids: Vec<_> = games
            .iter()
            .map(|g| (g.source_game_id.as_str(), g.name.as_str()))
            .collect();
        assert_eq!(ids, [("hsb", "Hearthstone"), ("wow", "wow")]);
        let hs = &games[0];
        assert_eq!(
            hs.install_dir.as_deref(),
            Some(r"F:\Battle.net\Hearthstone")
        );
        assert_eq!(
            hs.play_action.as_ref().unwrap().target,
            "battlenet://game/hsb"
        );
        assert_eq!(hs.last_played.unwrap().timestamp(), 1_761_380_000);
        assert_eq!(
            games[1].play_action.as_ref().unwrap().target,
            "battlenet://game/wow"
        );
        assert_eq!(
            provider.cover_candidates("hsb"),
            [ImageCandidate::Url(
                "https://bnetxboxassets.akamaized.net/hsb/box-deDE.webp".into()
            )]
        );
        assert!(provider.cover_candidates("wow").is_empty());
    }

    #[test]
    fn works_without_aggregate() {
        let (_tmp, provider) = provider(false);
        let games = provider.scan_installed().unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].name, "hsb");
    }

    #[test]
    fn uninstalls_through_the_blizzard_uninstaller() {
        let (_tmp, provider) = provider(true);
        let action = provider.uninstall_action("hsb").unwrap();
        assert_eq!(
            action.target,
            r"C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe"
        );
        assert_eq!(
            action.args.as_deref(),
            Some(r#"--lang=deDE --uid=hs_beta --displayname="Hearthstone""#)
        );
        assert!(provider.uninstall_action("wow").is_none(), "no Apps entry");
        assert!(provider.uninstall_action("d3").is_none(), "not installed");
    }

    #[test]
    fn maps_account_titles_to_product_codes() {
        assert_eq!(title_code(1_465_140_039).as_deref(), Some("WTCG"));
        assert_eq!(title_code(5_730_135).as_deref(), Some("WoW"));
        assert_eq!(title_code(17_459).as_deref(), Some("D3"));
        assert_eq!(title_code(0), None);
        assert_eq!(title_code(-1), None);
        assert_eq!(title_code(0x0102_0304), None);
        assert_eq!(product_code("WTCG"), "hsb");
        assert_eq!(product_code("Fen"), "fenris");
        assert_eq!(product_code("Pro"), "pro");

        let games = parse_owned(
            r#"[{"titleId":1465140039,"localizedGameName":"Hearthstone®"},
                {"titleId":5730135,"localizedGameName":"World of Warcraft"},
                {"titleId":5730135,"localizedGameName":"World of Warcraft"},
                {"titleId":4613486},{"titleId":1}]"#,
        )
        .unwrap();
        let ids: Vec<_> = games
            .iter()
            .map(|g| (g.source_game_id.as_str(), g.name.as_str(), g.installed))
            .collect();
        assert_eq!(
            ids,
            [
                ("hsb", "Hearthstone", false),
                ("wow", "World of Warcraft", false),
                ("fenris", "fenris", false),
            ]
        );
        assert!(parse_owned("{}").is_err());
    }

    #[test]
    fn owned_scan_needs_an_account_and_installs_through_battlenet() {
        let (_tmp, provider) = provider(false);
        assert!(!provider.can_scan_owned());
        assert!(matches!(
            provider.scan_owned(&serde_json::Value::Null),
            Err(ProviderError::Unsupported)
        ));
        let provider = provider.with_account(Arc::new(WebAccount::new(
            ACCOUNT_SPEC,
            Arc::new(questkeep_store_api::auth::MemoryTokenStore::new()),
            None,
        )));
        assert!(provider.can_scan_owned());
        assert!(matches!(
            provider.scan_owned(&serde_json::Value::Null),
            Err(ProviderError::NotConfigured(_))
        ));
        provider
            .account()
            .unwrap()
            .sign_in_with_code(&format!(
                "{CAPTURE_PREFIX}?name=Ann%231234&games={}",
                questkeep_store_api::auth::url_encode(
                    r#"[{"titleId":1465140039,"localizedGameName":"Hearthstone"}]"#
                )
            ))
            .unwrap();
        assert_eq!(
            provider.account().unwrap().status().display_name.as_deref(),
            Some("Ann#1234")
        );
        let owned = provider.scan_owned(&serde_json::Value::Null).unwrap();
        assert_eq!(owned[0].source_game_id, "hsb");
        assert_eq!(
            provider.install_action("d3").unwrap().target,
            "battlenet://game/d3"
        );
        assert!(provider.install_action("d3/../x").is_none());
    }

    #[test]
    fn missing_agent_is_not_found() {
        let tmp = tempfile::tempdir().unwrap();
        let provider = BattleNetProvider::with_agent_dir(tmp.path().join("nope"), Vec::new());
        assert!(matches!(
            provider.scan_installed(),
            Err(ProviderError::NotFound(_))
        ));
    }

    #[test]
    fn login_window_hands_the_capture_over_whole() {
        use questkeep_store_api::auth::Navigation;
        let window = ACCOUNT_SPEC.window;
        let url = "https://questkeep.invalid/battlenet-session?name=Ann%231&games=%5B%5D";
        assert_eq!(window.navigation(url), Navigation::Capture(url.into()));
        assert_eq!(
            window.navigation("https://questkeep.invalid/ea-session?token=1"),
            Navigation::Block
        );
        assert_eq!(
            window.navigation("https://account.battle.net/overview"),
            Navigation::Allow
        );
        let page = window.web_session.unwrap();
        assert!(page.script(true).contains("var reportSignedOut = true;"));
        assert!(page.script.contains(CAPTURE_PREFIX));
    }

    #[test]
    fn uris_are_built_from_checked_codes_with_its_own_scheme() {
        use questkeep_store_api::testing::{assert_uri_schemes, provider_uris};
        let (tmp, provider) = provider(true);
        // A planted launch_uri in aggregate.json is never used.
        std::fs::write(
            tmp.path().join("aggregate.json"),
            AGGREGATE.replace("battlenet://game/hsb", "file:///C:/evil.exe"),
        )
        .unwrap();
        let games = provider.scan_installed().unwrap();
        assert_eq!(
            games[0].play_action.as_ref().unwrap().target,
            "battlenet://game/hsb"
        );
        let uris = provider_uris(&provider, &["hsb", "d3"]);
        assert!(assert_uri_schemes(&provider, &uris) >= 3, "{uris:?}");
        for code in ["", "d3/../x", "D3", "a b", "x:y"] {
            assert!(game_uri(code).is_none(), "{code}");
        }
        assert_eq!(
            game_uri("wow_classic").as_deref(),
            Some("battlenet://game/wow_classic")
        );
    }

    #[test]
    fn a_missing_file_is_not_retried() {
        let tmp = tempfile::tempdir().unwrap();
        let started = std::time::Instant::now();
        let err = read_busy(&tmp.path().join("product.db")).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
        assert!(started.elapsed() < Duration::from_millis(100));
        assert!(!is_locked(&err));
        assert_eq!(
            is_locked(&std::io::Error::from_raw_os_error(32)),
            cfg!(windows)
        );
        assert!(is_locked(&std::io::Error::from(
            std::io::ErrorKind::PermissionDenied
        )));
    }
}
