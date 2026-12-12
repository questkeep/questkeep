//! Checks for the tests of store crates (the `testing` feature).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crate::LibraryProvider;
use crate::model::{ActionKind, AddGameTarget, LauncherClose, PlayAction};

/// The URIs a provider hands out for the games `ids`: their play actions from the installed scan,
/// install, uninstall, launcher pages, launches with arguments, the launcher and its close
/// command, and the Add game menu's store URIs (with the launcher and with the browser).
pub fn provider_uris(provider: &dyn LibraryProvider, ids: &[&str]) -> Vec<String> {
    let mut actions: Vec<PlayAction> = Vec::new();
    if let Ok(games) = provider.scan_installed() {
        actions.extend(games.into_iter().filter_map(|g| g.play_action));
    }
    for id in ids {
        actions.extend(provider.install_action(id));
        actions.extend(provider.uninstall_action(id));
        actions.extend(provider.launcher_page(id));
        actions.extend(provider.launch_with_args(id, "-x"));
    }
    actions.extend(provider.launcher());
    if let Some(process) = provider.launcher_process()
        && let LauncherClose::Command(action) = process.close
    {
        actions.push(action);
    }
    let mut uris: Vec<String> = actions
        .into_iter()
        .filter(|a| a.kind == ActionKind::Uri)
        .map(|a| a.target)
        .collect();
    let mut in_browser = serde_json::Map::new();
    in_browser.insert(crate::shop::OPEN_IN_BROWSER.into(), true.into());
    for config in [serde_json::Value::Null, in_browser.into()] {
        for option in provider.add_game_options(&config) {
            if let AddGameTarget::Uri { uri } = option.opens {
                uris.push(uri);
            }
        }
    }
    uris
}

/// Asserts that every URI in `uris` uses one of the provider's
/// [`uri_schemes`](LibraryProvider::uri_schemes) (or https), and that the list is lowercase
/// without colons. Returns how many URIs were checked.
pub fn assert_uri_schemes(provider: &dyn LibraryProvider, uris: &[String]) -> usize {
    let schemes = provider.uri_schemes();
    for scheme in &schemes {
        assert!(
            !scheme.is_empty() && !scheme.contains(':') && *scheme == scheme.to_ascii_lowercase(),
            "{}: scheme {scheme:?} must be lowercase without the colon",
            provider.id()
        );
    }
    for uri in uris {
        let scheme = crate::uri_scheme(uri)
            .unwrap_or_else(|| panic!("{}: {uri:?} has no scheme", provider.id()));
        assert!(
            scheme == "https" || schemes.contains(&scheme),
            "{}: {uri:?} uses {scheme:?}, which is not in its uri_schemes {schemes:?}",
            provider.id()
        );
    }
    uris.len()
}
