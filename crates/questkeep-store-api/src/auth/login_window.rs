//! What the in-app login window of a store account looks like and which navigation ends it. The
//! app owns the window (a separate webview without IPC access); the store only describes it, so
//! the app holds no store-specific code.
//!
//! The window's navigations are watched: when the store redirects to the page that carries the
//! one-time code, the navigation is cancelled and the code goes to
//! [`AccountAuth::sign_in_with_code`](super::AccountAuth::sign_in_with_code). Stores without a code
//! for other applications (Steam, Battle.net, EA) sign in through their website session instead
//! ([`WebSessionPage`]): a script on the store's pages reports what Questkeep needs by navigating
//! to a capture address below [`CAPTURE_PREFIX`].

use std::borrow::Cow;

/// A text of a store window: a literal for the built-in stores, owned for plugin stores (freed
/// with the plugin).
pub type Text = Cow<'static, str>;

/// For the built-in stores' `const` windows.
pub const fn lit(text: &'static str) -> Text {
    Cow::Borrowed(text)
}

/// Addresses page scripts navigate to in order to hand something over. Never loaded.
pub const CAPTURE_PREFIX: &str = "https://questkeep.invalid/";

/// The placeholder in [`WebSessionPage::script`] replaced by `true` in the hidden window.
const REPORT_SIGNED_OUT: &str = "REPORT_SIGNED_OUT";

#[derive(Debug, Clone)]
pub struct LoginWindow {
    /// Window title, e.g. `Sign in to GOG`.
    pub title: Text,
    /// Host names the window may visit (each also covers its subdomains). Empty: any https page,
    /// which is what the built-in stores use; plugins always list their domains.
    pub domains: Cow<'static, [Text]>,
    /// A capture rule on top of [`capture`](Self::capture): a navigation to an address starting
    /// with the rule's prefix hands over one of its query parameters. Plugins use it; the
    /// built-in stores write a `capture` function instead.
    pub rule: Option<CaptureRule>,
    /// The window's user agent; `None` keeps the webview's own.
    pub user_agent: Option<Text>,
    /// Runs on every page of the login window.
    pub script: Option<Text>,
    /// Set for stores signed in through their website session, which is kept in a persistent
    /// browser profile. Otherwise the window uses a private profile that ends with the sign-in.
    pub web_session: Option<WebSessionPage>,
    /// Recognizes the navigation that carries the result. `Some(value)` cancels the navigation
    /// and hands `value` over; an empty value only cancels it (the store sent no code).
    pub capture: fn(&str) -> Option<String>,
}

/// The navigation that ends a sign-in, as data: an address starting with `prefix` whose query
/// holds `param`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRule {
    pub prefix: Text,
    pub param: Text,
}

/// A store website session: the page that renews it and the script that reports it.
#[derive(Debug, Clone)]
pub struct WebSessionPage {
    /// The store in messages, e.g. `The Steam store` (`… did not answer in time`).
    pub store_name: Text,
    /// The page a hidden window loads to read the session.
    pub url: Text,
    /// Runs on every page of the store's windows. `var reportSignedOut = REPORT_SIGNED_OUT;`
    /// becomes `true` in the hidden window, which must also learn about a signed-out session.
    pub script: Text,
    /// A page that signs the remembered login in again when the session page reports a
    /// signed-out session (a store whose session cookie ends with the browser, while a longer
    /// "remember me" cookie stays). It ends in a capture of the login window, or the script
    /// reports a signed-out session on it.
    pub renew_url: Option<Text>,
    /// A session cookie the page cannot read (HttpOnly) that holds what the store hands over.
    pub token_cookie: Option<TokenCookie>,
}

/// A cookie the shell reads out of the store's profile once a page has reported a capture.
#[derive(Debug, Clone)]
pub struct TokenCookie {
    /// The address whose cookies are read.
    pub url: Text,
    /// The cookie's name.
    pub name: Text,
    /// Makes the final capture address from the page's capture (`capture`) and the cookie's
    /// value; `None` keeps the page's capture as it is (a capture that needs no cookie).
    pub build: fn(capture: &str, value: &str) -> Option<String>,
}

impl WebSessionPage {
    pub fn script(&self, report_signed_out: bool) -> String {
        self.script.replace(
            REPORT_SIGNED_OUT,
            if report_signed_out { "true" } else { "false" },
        )
    }
}

/// What to do with a navigation of a store window.
#[derive(Debug, PartialEq, Eq)]
pub enum Navigation {
    Allow,
    Block,
    /// Cancel it and hand the value over.
    Capture(String),
}

impl LoginWindow {
    /// Only https pages load; capture addresses never do.
    pub fn navigation(&self, url: &str) -> Navigation {
        let captured = self
            .rule
            .as_ref()
            .and_then(|rule| capture_param(url, url.starts_with(&*rule.prefix), &rule.param))
            .or_else(|| (self.capture)(url));
        if let Some(value) = captured {
            return if value.is_empty() {
                Navigation::Block
            } else {
                Navigation::Capture(value)
            };
        }
        if url.starts_with(CAPTURE_PREFIX) {
            Navigation::Block
        } else if url == "about:blank" || (url.starts_with("https://") && self.host_allowed(url)) {
            Navigation::Allow
        } else {
            Navigation::Block
        }
    }

    /// Whether the address is on one of the window's `domains` (any host when there are none).
    fn host_allowed(&self, url: &str) -> bool {
        if self.domains.is_empty() {
            return true;
        }
        let Some(host) = https_host(url) else {
            return false;
        };
        self.domains.iter().any(|domain| {
            let domain = domain.to_ascii_lowercase();
            host == domain
                || host
                    .strip_suffix(&domain)
                    .is_some_and(|prefix| prefix.ends_with('.'))
        })
    }
}

/// The lowercase host of an `https://` address; `None` for other addresses and for ones with
/// user info (`https://trusted.com@evil.net/`).
pub fn https_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = authority.split(':').next()?.to_ascii_lowercase();
    let host = host.trim_end_matches('.');
    (!host.is_empty()).then(|| host.to_string())
}

/// A capture address itself (not a look-alike that merely starts with it).
pub fn is_capture(url: &str, prefix: &str) -> bool {
    url.strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('?'))
}

/// For [`LoginWindow::capture`]: the whole address when it is the capture address `prefix`.
pub fn capture_whole(url: &str, prefix: &str) -> Option<String> {
    is_capture(url, prefix).then(|| url.to_string())
}

/// For [`LoginWindow::capture`]: the query parameter `name` when `matches` (empty when missing).
pub fn capture_param(url: &str, matches: bool, name: &str) -> Option<String> {
    matches.then(|| super::query_param(url, name).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(capture: fn(&str) -> Option<String>) -> LoginWindow {
        LoginWindow {
            title: lit("Sign in"),
            domains: Cow::Borrowed(&[]),
            rule: None,
            user_agent: None,
            script: None,
            web_session: None,
            capture,
        }
    }

    #[test]
    fn only_https_pages_load_and_capture_addresses_never_do() {
        let w = window(|_| None);
        for url in [
            "https://auth.gog.com/auth?client_id=1",
            "https://www.epicgames.com/id/api/redirect?clientId=1",
            "about:blank",
        ] {
            assert_eq!(w.navigation(url), Navigation::Allow, "{url}");
        }
        for url in [
            "http://auth.gog.com/auth",
            "file:///C:/secret.txt",
            "javascript:alert(1)",
            "data:text/html,hi",
            "questkeep://x",
            "ftp://x/y",
            "https://questkeep.invalid/steam-session?token=1",
        ] {
            assert_eq!(w.navigation(url), Navigation::Block, "{url}");
        }
    }

    #[test]
    fn a_window_with_domains_visits_only_those_and_their_subdomains() {
        let w = LoginWindow {
            domains: vec![lit("gog.com")].into(),
            ..window(|_| None)
        };
        for url in [
            "https://gog.com/",
            "https://auth.GOG.com/auth?x=1",
            "https://a.b.gog.com:8443/p#f",
            "about:blank",
        ] {
            assert_eq!(w.navigation(url), Navigation::Allow, "{url}");
        }
        for url in [
            "https://evil.net/",
            "https://notgog.com/",
            "https://gog.com.evil.net/",
            "https://gog.com@evil.net/",
            "https://evil.net/?next=https://gog.com/",
            "http://gog.com/",
        ] {
            assert_eq!(w.navigation(url), Navigation::Block, "{url}");
        }
    }

    #[test]
    fn a_capture_rule_hands_a_parameter_over() {
        let w = LoginWindow {
            domains: vec![lit("gog.com")].into(),
            rule: Some(CaptureRule {
                prefix: lit("https://embed.gog.com/ok"),
                param: lit("code"),
            }),
            ..window(|_| None)
        };
        assert_eq!(
            w.navigation("https://embed.gog.com/ok?code=abc"),
            Navigation::Capture("abc".into())
        );
        // No code: the navigation is only cancelled.
        assert_eq!(w.navigation("https://embed.gog.com/ok"), Navigation::Block);
        assert_eq!(
            w.navigation("https://embed.gog.com/other?code=abc"),
            Navigation::Allow
        );
    }

    #[test]
    fn captures_are_handed_over_and_empty_ones_only_cancel() {
        let w = window(|url| capture_param(url, url.starts_with("https://a.test/done"), "code"));
        assert_eq!(
            w.navigation("https://a.test/done?code=x1"),
            Navigation::Capture("x1".into())
        );
        assert_eq!(w.navigation("https://a.test/done"), Navigation::Block);
        let w = window(|url| capture_whole(url, "https://questkeep.invalid/s"));
        let url = "https://questkeep.invalid/s?a=1";
        assert_eq!(w.navigation(url), Navigation::Capture(url.into()));
        assert_eq!(
            w.navigation("https://questkeep.invalid/sx?a=1"),
            Navigation::Block
        );
    }

    #[test]
    fn session_scripts_report_signed_out_only_when_hidden() {
        let page = WebSessionPage {
            store_name: lit("Store"),
            url: lit("https://a.test/"),
            script: lit("var reportSignedOut = REPORT_SIGNED_OUT;"),
            renew_url: None,
            token_cookie: None,
        };
        assert_eq!(page.script(true), "var reportSignedOut = true;");
        assert_eq!(page.script(false), "var reportSignedOut = false;");
    }
}
