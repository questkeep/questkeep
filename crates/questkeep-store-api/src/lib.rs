//! The plugin interface of Questkeep stores. A store crate implements [`LibraryProvider`] and
//! describes itself through it: its games, how to start and install them, its account sign-in and
//! its settings. The app registers the stores it ships; the core only ever sees this interface.

pub mod auth;
pub mod platform;
pub mod protobuf;
mod provider;
pub mod shop;
pub mod sqlite;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod traffic;

pub use provider::*;
pub use questkeep_store_model::{model, settings};

/// An HTTP agent for store requests: a timeout and Questkeep's user agent.
#[expect(clippy::disallowed_methods, reason = "the shared store agent")]
pub fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .user_agent(concat!("Questkeep/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// One [`http_agent`] for the whole app, so requests reuse its connections. For store code that
/// needs no settings of its own.
pub fn shared_http_agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(http_agent)
}

/// A store's image URL as Questkeep may fetch it: `https://` as it is, `http://` and
/// protocol-relative `//host/...` upgraded to https (store CDNs serve both). Anything else (other
/// schemes, relative paths, addresses without a host or with control characters) is dropped.
/// Every image URL a store hands over goes through here.
pub fn image_url(url: &str) -> Option<String> {
    let url = url.trim();
    let rest = strip_prefix_ignore_case(url, "https://")
        .or_else(|| strip_prefix_ignore_case(url, "http://"))
        .or_else(|| url.strip_prefix("//"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || rest.chars().any(char::is_control) {
        return None;
    }
    Some(format!("https://{rest}"))
}

/// Whether `id` is a plain store id: `[A-Za-z0-9_-]` only, not empty and not starting with `-`
/// (so it can't pass for a command-line option). Ids that end up in a URI or on a command line
/// are checked with this.
pub fn is_plain_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The scheme of a URI, lowercase without the colon (`steam` for `steam://run/1`, `shell` for
/// `shell:AppsFolder\...`); `None` when it has none. One letter before the colon is a drive
/// (`C:\x`), not a scheme.
pub fn uri_scheme(uri: &str) -> Option<String> {
    let (scheme, _) = uri.split_once(':')?;
    let mut chars = scheme.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && scheme.len() > 1;
    valid.then(|| scheme.to_ascii_lowercase())
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

#[cfg(test)]
mod tests {
    use super::{image_url, is_plain_id, uri_scheme};

    #[test]
    fn uri_schemes_are_read_lowercase() {
        for (uri, scheme) in [
            ("steam://run/440", Some("steam")),
            (
                "com.epicgames.launcher://apps/x",
                Some("com.epicgames.launcher"),
            ),
            ("shell:AppsFolder\\Family!App", Some("shell")),
            ("ms-settings:appsfeatures", Some("ms-settings")),
            ("Lutris:rungame/x", Some("lutris")),
            ("C:\\Games\\x.exe", None),
            ("\\\\host\\share", None),
            ("no scheme", None),
            ("1x://y", None),
        ] {
            assert_eq!(uri_scheme(uri).as_deref(), scheme, "{uri}");
        }
    }

    #[test]
    fn plain_ids_are_letters_digits_dash_and_underscore() {
        for id in [
            "Sugar",
            "9d2d0eb64d5c44529cece33fe2a46482",
            "wow_classic",
            "a-b",
        ] {
            assert!(is_plain_id(id), "{id}");
        }
        for id in ["", "-x", "a b", "a;b", "a.b", "a/b", "a\"b", "ä", "a&calc"] {
            assert!(!is_plain_id(id), "{id}");
        }
    }

    #[test]
    fn image_urls_are_https_or_dropped() {
        for (url, expected) in [
            ("https://cdn.test/a.jpg", Some("https://cdn.test/a.jpg")),
            (" HTTPS://cdn.test/a.jpg ", Some("https://cdn.test/a.jpg")),
            ("http://cdn.test/a.jpg", Some("https://cdn.test/a.jpg")),
            (
                "HTTP://cdn.test/a.jpg?x=1",
                Some("https://cdn.test/a.jpg?x=1"),
            ),
            (
                "//images.gog.com/x.png",
                Some("https://images.gog.com/x.png"),
            ),
            ("ftp://cdn.test/a.jpg", None),
            ("file:///C:/x.jpg", None),
            ("javascript:alert(1)", None),
            ("/relative/path.jpg", None),
            ("https://", None),
            ("http:///x.jpg", None),
            ("https://cdn.test/a\n.jpg", None),
            ("", None),
        ] {
            assert_eq!(image_url(url).as_deref(), expected, "{url:?}");
        }
    }
}
