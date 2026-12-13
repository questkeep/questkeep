//! Steam account sign-in through the Steam store website, the way Playnite's Steam library does
//! it: Steam has no sign-in for other applications, but every store page of a signed-in user
//! carries a short-lived Web API token (`webapi_token` in the `application_config` element), which
//! `IPlayerService/GetOwnedGames` accepts in place of an API key.
//!
//! The app keeps the store session in its own browser profile ([`WebSession`]): the login window
//! signs in there, and before a scan a hidden window loads a store page with that session (Steam
//! renews the session's cookies itself) and reports the page's token through a capture address
//! (`CAPTURE_PREFIX?steamid=...&token=...&name=...`, or `?signedout=1`). The core only stores the
//! SteamID and the persona name; the token lives in memory until it expires.

// Logic derived from Playnite (MIT), see THIRD_PARTY_NOTICES.md

use std::borrow::Cow;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;

use super::STEAM_SOURCE;
use questkeep_store_api::ProviderError;
use questkeep_store_api::auth::{
    AccountAuth, AccountStatus, AuthError, Clock, LoginWindow, REFRESH_MARGIN_SECS, TokenCookie,
    TokenStore, WebAccount, WebAccountSpec, WebCapture, WebSession, WebSessionPage, capture_whole,
    lit, query_param, system_clock, url_decode,
};

/// The page the login window opens; Steam returns to the store front page after signing in.
pub const LOGIN_URL: &str = "https://store.steampowered.com/login/?redir=explore%2F";
/// The page the hidden window loads to renew the token: Steam hands the web API token out there
/// as JSON to a signed-in session.
pub const SESSION_URL: &str = "https://steamcommunity.com/chat/clientjstoken";
/// Navigations to this address carry what the store page reported; the window never loads it.
pub const CAPTURE_PREFIX: &str = "https://questkeep.invalid/steam-session";

/// The in-app login window on the Steam website. `session.js` runs on every Steam window but only
/// acts on store pages: it reports the signed-in user's Web API token from the
/// `application_config` element. In the hidden window it also reports a signed-out session,
/// after a moment, because Steam may still be renewing the session through a redirect.
pub const LOGIN_WINDOW: LoginWindow = LoginWindow {
    title: lit("Sign in to Steam"),
    domains: Cow::Borrowed(&[]),
    rule: None,
    user_agent: None,
    script: None,
    web_session: Some(WebSessionPage {
        store_name: lit("The Steam store"),
        url: lit(SESSION_URL),
        script: lit(include_str!("session.js")),
        renew_url: None,
        token_cookie: Some(TokenCookie {
            url: lit("https://steamcommunity.com/"),
            name: lit("steamLoginSecure"),
            build: capture_from_cookie,
        }),
    }),
    capture: |url| capture_whole(url, CAPTURE_PREFIX),
};
/// Steam keeps the web API token in the HttpOnly `steamLoginSecure` cookie
/// (`<steam id>||<token>`, percent-encoded). The page only reports that it is signed in
/// (`?cookie=1&name=...`); the shell reads the cookie and this makes the capture address.
fn capture_from_cookie(capture: &str, value: &str) -> Option<String> {
    let rest = capture.strip_prefix(CAPTURE_PREFIX)?.strip_prefix('?')?;
    query_param(rest, "cookie")?;
    let decoded = url_decode(value);
    let (steam_id, token) = decoded.split_once("||")?;
    let name = rest
        .split('&')
        .find_map(|pair| pair.strip_prefix("name="))
        .unwrap_or("");
    Some(format!(
        "{CAPTURE_PREFIX}?steamid={steam_id}&token={token}&name={name}"
    ))
}

/// Assumed lifetime of a token whose expiry cannot be read.
const DEFAULT_LIFETIME_SECS: i64 = 3600;

/// How the shared web account knows Steam: the SteamID is kept with the account, so scans of
/// installed games know whose library it is without opening the store page.
pub const ACCOUNT_SPEC: WebAccountSpec = WebAccountSpec {
    provider: STEAM_SOURCE,
    name: "Steam",
    login_url: LOGIN_URL,
    capture_prefix: CAPTURE_PREFIX,
    window: LOGIN_WINDOW,
};

/// The capture value kept with the account, and its stored name.
const KEEP: &[(&str, &str)] = &[("steamid", "steamId")];

fn is_steam_id(id: &str) -> bool {
    id.len() == 17 && id.bytes().all(|b| b.is_ascii_digit())
}

/// Tokens are JWTs: three dot-separated URL-safe base64 parts.
fn is_plausible_token(token: &str) -> bool {
    (16..=4096).contains(&token.len())
        && token.split('.').count() == 3
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// A signed-in capture carries a SteamID and a Web API token.
fn is_signed_in_capture(capture: &WebCapture) -> bool {
    capture.get("steamid").is_some_and(is_steam_id)
        && capture.get("token").is_some_and(is_plausible_token)
}

/// The `exp` claim of a JWT, without checking the signature (Steam checks it).
pub fn token_expiry(token: &str) -> Option<i64> {
    let payload = token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let claims: Value = serde_json::from_slice(&bytes).ok()?;
    claims.get("exp")?.as_i64()
}

/// The Steam account: a [`WebAccount`] that keeps the SteamID and hands out the page's token
/// until it expires.
pub struct SteamAccount {
    inner: WebAccount,
}

impl std::fmt::Debug for SteamAccount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SteamAccount").finish_non_exhaustive()
    }
}

impl SteamAccount {
    /// `web` is the app's store session; without it (tests, no app) the token cannot be renewed.
    pub fn new(tokens: Arc<dyn TokenStore>, web: Option<Arc<dyn WebSession>>) -> Self {
        Self::with(tokens, web, system_clock())
    }

    pub fn with(
        tokens: Arc<dyn TokenStore>,
        web: Option<Arc<dyn WebSession>>,
        clock: Clock,
    ) -> Self {
        let inner = WebAccount::with(ACCOUNT_SPEC, tokens, web, clock)
            .keeping(KEEP)
            .checking(is_signed_in_capture);
        Self { inner }
    }

    /// SteamID of the signed-in account, without asking the network.
    pub fn steam_id(&self) -> Option<String> {
        self.inner.kept("steamId").filter(|id| is_steam_id(id))
    }

    pub fn is_signed_in(&self) -> bool {
        self.inner.is_signed_in()
    }

    /// SteamID and a Web API token of the signed-in account. `renew` asks the store session for
    /// a new token even when the current one has not expired (after Steam rejected it).
    pub fn web_token(&self, renew: bool) -> Result<(String, String), ProviderError> {
        let capture = self.inner.capture_with(|capture, taken_at, now| {
            let expires_at = capture
                .get("token")
                .and_then(token_expiry)
                .unwrap_or(taken_at + DEFAULT_LIFETIME_SECS);
            !renew && expires_at - now > REFRESH_MARGIN_SECS
        })?;
        match (capture.get("steamid"), capture.get("token")) {
            (Some(steam_id), Some(token)) => Ok((steam_id.into(), token.into())),
            _ => Err(ProviderError::Parse(
                "Steam did not report a signed-in account.".into(),
            )),
        }
    }
}

impl AccountAuth for SteamAccount {
    fn status(&self) -> AccountStatus {
        self.inner.status()
    }

    fn login_url(&self) -> String {
        self.inner.login_url()
    }

    fn login_window(&self) -> LoginWindow {
        self.inner.login_window()
    }

    /// `input` is the capture address the login window caught.
    fn sign_in_with_code(&self, input: &str) -> Result<(), AuthError> {
        self.inner.sign_in_with_code(input)
    }

    fn sign_out(&self) -> Result<(), AuthError> {
        self.inner.sign_out()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_cookie_becomes_a_capture() {
        let page = format!("{CAPTURE_PREFIX}?cookie=1&name=Marc%20S");
        let built =
            super::capture_from_cookie(&page, "76561198000000001%7C%7Caaaaaaaa.bbbbbbbb.cccccccc")
                .unwrap();
        assert_eq!(
            built,
            format!(
                "{CAPTURE_PREFIX}?steamid=76561198000000001&token=aaaaaaaa.bbbbbbbb.cccccccc&name=Marc%20S"
            )
        );
        let capture = parse(&built).unwrap().unwrap();
        assert_eq!(capture.get("steamid"), Some("76561198000000001"));
        assert_eq!(capture.get("name"), Some("Marc S"));
        // Not a cookie capture, or no cookie value: left alone.
        assert_eq!(
            super::capture_from_cookie(
                &format!("{CAPTURE_PREFIX}?signedout=1"),
                "1%7C%7Caaaaaaaa.bbbbbbbb.cccccccc"
            ),
            None
        );
        assert_eq!(super::capture_from_cookie(&page, "garbage"), None);
    }

    use std::sync::Mutex;
    use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

    use super::*;
    use questkeep_store_api::auth::parse_web_capture;

    /// A capture address read the way the account reads it.
    fn parse(url: &str) -> Result<Option<WebCapture>, AuthError> {
        match parse_web_capture(CAPTURE_PREFIX, url)? {
            Some(c) if !is_signed_in_capture(&c) => {
                Err(AuthError::Rejected("not signed in".into()))
            }
            other => Ok(other),
        }
    }
    use questkeep_store_api::auth::MemoryTokenStore;

    const STEAM_ID: &str = "76561197960287930";

    /// A JWT-shaped token expiring at `exp`.
    fn token(exp: i64) -> String {
        let payload = URL_SAFE_NO_PAD.encode(format!(r#"{{"sub":"{STEAM_ID}","exp":{exp}}}"#));
        format!("eyJhbGciOiJFZERTQSJ9.{payload}.c2lnbmF0dXJl")
    }

    fn capture(token: &str, name: &str) -> String {
        format!(
            "{CAPTURE_PREFIX}?steamid={STEAM_ID}&token={token}&name={}",
            questkeep_store_api::auth::url_encode(name)
        )
    }

    struct FakeWeb {
        next: Mutex<Vec<Result<Option<String>, String>>>,
        refreshes: AtomicUsize,
        clears: AtomicUsize,
    }

    impl FakeWeb {
        fn new(answers: Vec<Result<Option<String>, String>>) -> Arc<Self> {
            Arc::new(Self {
                next: Mutex::new(answers),
                refreshes: AtomicUsize::new(0),
                clears: AtomicUsize::new(0),
            })
        }
    }

    impl WebSession for FakeWeb {
        fn refresh(&self, provider: &str, _: &LoginWindow) -> Result<Option<String>, String> {
            assert_eq!(provider, "steam");
            self.refreshes.fetch_add(1, Ordering::SeqCst);
            self.next.lock().unwrap().remove(0)
        }
        fn clear(&self, _provider: &str) -> Result<(), String> {
            self.clears.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    fn account(web: Arc<FakeWeb>) -> (SteamAccount, Arc<AtomicI64>, Arc<MemoryTokenStore>) {
        let now = Arc::new(AtomicI64::new(1_000));
        let clock_now = now.clone();
        let store = Arc::new(MemoryTokenStore::new());
        let account = SteamAccount::with(
            store.clone(),
            Some(web),
            Arc::new(move || clock_now.load(Ordering::SeqCst)),
        );
        (account, now, store)
    }

    #[test]
    fn parses_captures() {
        let session = parse(&capture(&token(5_000), "Gabe N")).unwrap().unwrap();
        assert_eq!(session.get("steamid"), Some(STEAM_ID));
        assert_eq!(session.get("token"), Some(token(5_000).as_str()));
        assert!(!format!("{session:?}").contains(&token(5_000)));
        assert_eq!(
            parse(&format!("{CAPTURE_PREFIX}?signedout=1")).unwrap(),
            None
        );
        for bad in [
            format!("{CAPTURE_PREFIX}?steamid=123&token={}", token(1)),
            format!("{CAPTURE_PREFIX}?steamid={STEAM_ID}&token=not-a-jwt"),
            format!("{CAPTURE_PREFIX}x?steamid={STEAM_ID}&token={}", token(1)),
            format!("https://evil.test/?steamid={STEAM_ID}&token={}", token(1)),
        ] {
            assert!(parse(&bad).is_err(), "{bad}");
        }
        assert_eq!(token_expiry(&token(5_000)), Some(5_000));
        assert_eq!(token_expiry("a.b.c"), None);
    }

    #[test]
    fn signs_in_from_the_login_window_and_reuses_the_token() {
        let web = FakeWeb::new(vec![]);
        let (account, _, store) = account(web.clone());
        assert!(!account.status().signed_in);
        account
            .sign_in_with_code(&capture(&token(5_000), "Gabe"))
            .unwrap();
        let status = account.status();
        assert!(status.signed_in && !status.supports_code_sign_in);
        assert_eq!(status.display_name.as_deref(), Some("Gabe"));
        // Only who is signed in is stored, never the token.
        let stored = store.load("steam").unwrap().unwrap();
        assert!(stored.contains(STEAM_ID) && !stored.contains(&token(5_000)));

        assert_eq!(
            account.web_token(false).unwrap(),
            (STEAM_ID.into(), token(5_000))
        );
        assert_eq!(web.refreshes.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn renews_expired_tokens_and_forgets_signed_out_sessions() {
        let web = FakeWeb::new(vec![
            Ok(Some(capture(&token(9_000), "Gabe"))),
            Err("Steam did not answer.".into()),
            Ok(Some(format!("{CAPTURE_PREFIX}?signedout=1"))),
        ]);
        let (account, now, store) = account(web.clone());
        account
            .sign_in_with_code(&capture(&token(2_000), "Gabe"))
            .unwrap();
        now.store(1_990, Ordering::SeqCst);
        assert_eq!(account.web_token(false).unwrap().1, token(9_000));
        // Transient failures keep the account.
        assert!(matches!(
            account.web_token(true),
            Err(ProviderError::Network(_))
        ));
        assert!(account.is_signed_in());
        // A signed-out session signs the account out.
        assert!(matches!(
            account.web_token(true),
            Err(ProviderError::NotConfigured(_))
        ));
        assert!(!account.is_signed_in());
        assert!(store.load("steam").unwrap().is_none());
        assert_eq!(web.refreshes.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn sign_out_clears_the_browser_session() {
        let web = FakeWeb::new(vec![]);
        let (account, _, _) = account(web.clone());
        account
            .sign_in_with_code(&capture(&token(5_000), ""))
            .unwrap();
        account.sign_out().unwrap();
        assert!(!account.status().signed_in);
        assert_eq!(web.clears.load(Ordering::SeqCst), 1);
        assert!(matches!(
            account.web_token(false),
            Err(ProviderError::NotConfigured(_))
        ));
    }

    #[test]
    fn login_window_hands_the_capture_over_whole() {
        use questkeep_store_api::auth::Navigation;
        let url = "https://questkeep.invalid/steam-session?steamid=76561197960287930&token=a.b.c";
        assert_eq!(
            LOGIN_WINDOW.navigation(url),
            Navigation::Capture(url.into())
        );
        assert_eq!(
            LOGIN_WINDOW.navigation("https://questkeep.invalid/steam-sessionx?steamid=1"),
            Navigation::Block
        );
        assert_eq!(
            LOGIN_WINDOW.navigation("https://store.steampowered.com/login/?redir=explore%2F"),
            Navigation::Allow
        );
        let page = LOGIN_WINDOW.web_session.unwrap();
        assert!(page.script(true).contains("var reportSignedOut = true;"));
        assert!(page.script(false).contains("var reportSignedOut = false;"));
        assert!(page.script.contains(CAPTURE_PREFIX));
    }
}
