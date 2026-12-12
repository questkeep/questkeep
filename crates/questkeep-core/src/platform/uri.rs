//! The one gate for URIs handed to the system: which links an action may open (see
//! `docs/CONVENTIONS.md`, rule 1, and review finding M1). The system handler also opens plain
//! paths, UNC shares, `file:` and search links, so every URI is checked here before it reaches
//! it, whoever asks.

use std::io;

use questkeep_store_api::uri_scheme;

/// Schemes that are never opened, whatever a store lists: they open or run files, run script, or
/// open local or remote search results and troubleshooters.
const NEVER: &[&str] = &[
    "file",
    "javascript",
    "vbscript",
    "data",
    "search-ms",
    "search",
    "ms-msdt",
    "ms-appinstaller",
    "ms-officecmd",
];

/// Who an action comes from, which decides the URIs it may open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UriPolicy {
    /// Web pages only (`https`, and `http` for manuals): Questkeep's own links, manuals.
    Web,
    /// A store's play, install, uninstall, launcher and tool actions: its
    /// [`uri_schemes`](questkeep_store_api::LibraryProvider::uri_schemes) and `https`.
    Store {
        /// The store's name, for messages.
        name: String,
        schemes: Vec<String>,
    },
    /// What the user typed themselves (a manual game's launch, a link profile, a tool): any
    /// scheme except the dangerous ones and the system's `ms-` pages.
    User,
}

impl UriPolicy {
    /// The policy for actions of `provider`.
    pub fn store(provider: &dyn questkeep_store_api::LibraryProvider) -> Self {
        Self::Store {
            name: provider.name().to_string(),
            schemes: provider.uri_schemes(),
        }
    }
}

/// Checks `uri` against `policy`. The error is a readable reason ("file: links are never
/// opened ..."), for "Could not open '<uri>': <reason>".
pub fn check_uri(uri: &str, policy: &UriPolicy) -> Result<(), String> {
    let uri = uri.trim();
    if uri.is_empty() {
        return Err("the link is empty".into());
    }
    if uri.chars().any(char::is_control) {
        return Err("the link contains control characters".into());
    }
    if uri.starts_with("\\\\") || uri.starts_with("//") {
        return Err("network paths are never opened as links".into());
    }
    let Some(scheme) = uri_scheme(uri) else {
        let drive = uri.as_bytes().get(1) == Some(&b':') && uri.as_bytes()[0].is_ascii_alphabetic();
        return Err(if drive || uri.contains('\\') || uri.starts_with('/') {
            "it is a file path, not a link; file paths are never opened as links".into()
        } else {
            "it has no scheme (like https:), so it is not a link".into()
        });
    };
    if NEVER.contains(&scheme.as_str()) {
        return Err(format!(
            "{scheme}: links are never opened, because they can open or run files"
        ));
    }
    if scheme == "shell" && !is_apps_folder_entry(uri) {
        return Err(
            "only shell:AppsFolder\\<app> entries are opened, no other shell: locations".into(),
        );
    }
    match policy {
        UriPolicy::Web => {
            if scheme == "https" || scheme == "http" {
                Ok(())
            } else {
                Err(format!(
                    "only web addresses are opened here, not {scheme}: links"
                ))
            }
        }
        UriPolicy::Store { name, schemes } => {
            if scheme == "https" || schemes.iter().any(|s| s.eq_ignore_ascii_case(&scheme)) {
                Ok(())
            } else {
                let mut allowed: Vec<String> = schemes.iter().map(|s| format!("{s}:")).collect();
                allowed.push("https:".into());
                Err(format!(
                    "{name} may only open {} links, not {scheme}:",
                    allowed.join(", ")
                ))
            }
        }
        UriPolicy::User => {
            if scheme.starts_with("ms-") {
                Err(format!(
                    "{scheme}: links open Windows pages and are only opened for stores that need them"
                ))
            } else {
                Ok(())
            }
        }
    }
}

/// Whether `uri` is `shell:AppsFolder\<package family>!<app id>`: a Store app's start entry, the
/// only `shell:` location that is opened.
fn is_apps_folder_entry(uri: &str) -> bool {
    const PREFIX: &str = "shell:appsfolder\\";
    let Some(head) = uri.get(..PREFIX.len()) else {
        return false;
    };
    if !head.eq_ignore_ascii_case(PREFIX) {
        return false;
    }
    let Some((family, app)) = uri[PREFIX.len()..].split_once('!') else {
        return false;
    };
    let plain = |part: &str, max: usize| {
        !part.is_empty()
            && part.len() <= max
            && !part.starts_with('.')
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    };
    // `<name>_<13-character publisher id>`.
    let publisher_ok = family.rsplit_once('_').is_some_and(|(name, publisher)| {
        !name.is_empty()
            && publisher.len() == 13
            && publisher.bytes().all(|b| b.is_ascii_alphanumeric())
    });
    plain(family, 120) && publisher_ok && plain(app, 120)
}

/// Opens `uri` with the system's registered handler after checking it against `policy`. A
/// refused URI is logged and fails with [`io::ErrorKind::PermissionDenied`] and a readable reason.
pub fn open_uri(uri: &str, policy: &UriPolicy) -> io::Result<()> {
    if let Err(reason) = check_uri(uri, policy) {
        tracing::warn!(uri, %reason, ?policy, "refused to open a link");
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, reason));
    }
    open_checked(uri.trim())
}

#[cfg(not(test))]
fn open_checked(uri: &str) -> io::Result<()> {
    let mut command = super::uri_command(uri);
    super::hide_console(&mut command);
    // Not waited on: the handler may keep running (it can be the store client itself).
    command.spawn().map(|_| ())
}

/// Tests never open anything on the PC: the URIs that would have been opened are recorded.
#[cfg(test)]
fn open_checked(uri: &str) -> io::Result<()> {
    opened()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(uri.to_string());
    Ok(())
}

/// The URIs tests opened, in order.
#[cfg(test)]
pub(crate) fn opened() -> &'static std::sync::Mutex<Vec<String>> {
    static OPENED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    &OPENED
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(schemes: &[&str]) -> UriPolicy {
        UriPolicy::Store {
            name: "Test Store".into(),
            schemes: schemes.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn refused(uri: &str, policy: &UriPolicy) -> String {
        check_uri(uri, policy).expect_err(uri)
    }

    #[test]
    fn dangerous_kinds_are_refused_for_everyone() {
        let everything = store(&[
            "file",
            "javascript",
            "vbscript",
            "data",
            "search-ms",
            "search",
            "ms-msdt",
            "shell",
        ]);
        for policy in [UriPolicy::Web, UriPolicy::User, everything] {
            for uri in [
                "file:///C:/Windows/System32/calc.exe",
                "FILE://host/share/x.exe",
                "javascript:alert(1)",
                "vbscript:msgbox(1)",
                "data:text/html,<script>x</script>",
                "search-ms:query=x&crumb=location:\\\\evil\\share",
                "ms-msdt:/id PCWDiagnostic",
            ] {
                assert!(refused(uri, &policy).contains("never opened"), "{uri}");
            }
            for uri in ["C:\\Games\\x.exe", "c:/x.bat", "D:x"] {
                assert!(refused(uri, &policy).contains("file path"), "{uri}");
            }
            for uri in ["\\\\host\\share\\x.exe", "//host/share/x.exe"] {
                assert!(refused(uri, &policy).contains("network paths"), "{uri}");
            }
            for uri in ["x.exe", "notepad", "Games\\x.exe", "/usr/bin/x"] {
                check_uri(uri, &policy).expect_err(uri);
            }
            for uri in [
                "",
                "   ",
                "steam://run/1\n& calc",
                "https://a.example/\u{0}",
            ] {
                check_uri(uri, &policy).expect_err(uri);
            }
        }
    }

    #[test]
    fn shell_opens_only_apps_folder_entries() {
        let xbox = store(&["shell", "ms-windows-store", "ms-settings"]);
        for good in [
            r"shell:AppsFolder\Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App",
            r"SHELL:appsfolder\Contoso.Racer_8wekyb3d8bbwe!Game",
        ] {
            assert_eq!(check_uri(good, &xbox), Ok(()), "{good}");
            assert_eq!(check_uri(good, &UriPolicy::User), Ok(()), "{good}");
        }
        for bad in [
            "shell:startup",
            "shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
            r"shell:AppsFolder\Microsoft.GamingApp_8wekyb3d8bbwe",
            r"shell:AppsFolder\NoPublisher!App",
            r"shell:AppsFolder\x_8wekyb3d8bbwe!App\..\..\Windows",
            r"shell:AppsFolder\x_8wekyb3d8bbwe!App x",
            r"shell:AppsFolder\{6D809377-6AF0-444B-8957-A3773F02200E}\x.exe",
            r"shell:AppsFolder\_8wekyb3d8bbwe!App",
            r"shell:AppsFolder\",
            "shell:Common Startup",
        ] {
            assert!(refused(bad, &xbox).contains("AppsFolder"), "{bad}");
            assert!(
                refused(bad, &UriPolicy::User).contains("AppsFolder"),
                "{bad}"
            );
        }
        // A store that doesn't list shell can't open even a valid entry.
        let steam = store(&["steam"]);
        assert!(
            refused(r"shell:AppsFolder\Contoso.Racer_8wekyb3d8bbwe!Game", &steam)
                .contains("Test Store may only open steam:, https: links")
        );
    }

    #[test]
    fn stores_open_their_own_schemes_and_https() {
        let steam = store(&["steam"]);
        assert_eq!(check_uri("steam://rungameid/440", &steam), Ok(()));
        assert_eq!(check_uri(" STEAM://install/440 ", &steam), Ok(()));
        assert_eq!(
            check_uri("https://store.steampowered.com/app/1", &steam),
            Ok(())
        );
        for other in [
            "http://store.steampowered.com",
            "uplay://launch/1",
            "ms-settings:appsfeatures",
            "ms-windows-store://pdp/?PFN=x",
            "mailto:x@example.com",
        ] {
            assert!(refused(other, &steam).contains("may only open"), "{other}");
        }
        let xbox = store(&["shell", "ms-windows-store", "ms-settings"]);
        assert_eq!(check_uri("ms-settings:appsfeatures", &xbox), Ok(()));
        assert_eq!(
            check_uri(
                "ms-windows-store://pdp/?PFN=Contoso.Racer_8wekyb3d8bbwe",
                &xbox
            ),
            Ok(())
        );
        // A store that lists nothing (a removed plugin, the manual store) gets https only.
        let none = store(&[]);
        assert_eq!(check_uri("https://example.com", &none), Ok(()));
        assert!(refused("curseforge://launch", &none).contains("may only open https: links"));
    }

    #[test]
    fn the_users_own_links_skip_windows_pages() {
        for good in [
            "steam://rungameid/440",
            "heroic://launch/legendary/Sugar",
            "https://example.com",
            "http://example.com",
            "discord://-/channels/1",
        ] {
            assert_eq!(check_uri(good, &UriPolicy::User), Ok(()), "{good}");
        }
        for bad in [
            "ms-settings:appsfeatures",
            "ms-windows-store://pdp/?PFN=x",
            "MS-CXH://x",
        ] {
            assert!(
                refused(bad, &UriPolicy::User).contains("Windows pages"),
                "{bad}"
            );
        }
    }

    #[test]
    fn web_links_are_http_and_https_only() {
        assert_eq!(
            check_uri("https://example.com/manual.pdf", &UriPolicy::Web),
            Ok(())
        );
        assert_eq!(check_uri("http://example.com", &UriPolicy::Web), Ok(()));
        for bad in ["steam://run/1", "mailto:x@example.com", "ms-settings:x"] {
            assert!(
                refused(bad, &UriPolicy::Web).contains("web addresses"),
                "{bad}"
            );
        }
    }

    #[test]
    fn refused_links_are_not_opened_and_say_why() {
        let err = open_uri("file:///C:/x.exe", &UriPolicy::User).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        assert!(err.to_string().contains("file: links are never opened"));
        assert!(
            !opened()
                .lock()
                .unwrap()
                .iter()
                .any(|u| u.starts_with("file:"))
        );
        open_uri(" https://example.com/opened-by-test ", &UriPolicy::Web).unwrap();
        assert!(
            opened()
                .lock()
                .unwrap()
                .contains(&"https://example.com/opened-by-test".to_string())
        );
    }
}
