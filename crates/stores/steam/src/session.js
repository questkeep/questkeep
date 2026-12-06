(function () {
  var host = location.hostname;
  var reportSignedOut = REPORT_SIGNED_OUT;
  var target = "https://questkeep.invalid/steam-session";
  var tokenPage = "https://steamcommunity.com/chat/clientjstoken";
  function read(el, name) {
    try { return JSON.parse(el.getAttribute(name) || "null"); } catch (e) { return null; }
  }
  function signedOutLater() {
    if (!reportSignedOut) return;
    setTimeout(function () { location.href = target + "?signedout=1"; }, 5000);
  }
  // The store page no longer carries the web API token; it is in the HttpOnly steamLoginSecure
  // cookie of steamcommunity.com. Loading a community page also lets Steam renew a stale session.
  function onStore() {
    var el = document.getElementById("application_config");
    var user = el && read(el, "data-userinfo");
    if (user && user.logged_in && user.steamid) {
      location.href = tokenPage;
    } else {
      signedOutLater();
    }
  }
  function onTokenPage() {
    var data = null;
    try { data = JSON.parse(document.body.innerText); } catch (e) { data = null; }
    if (data && data.logged_in && data.steamid) {
      // The token itself is in an HttpOnly cookie: the app reads it from the profile.
      location.href = target + "?cookie=1&name=" + encodeURIComponent(data.account_name || "");
    } else {
      signedOutLater();
    }
  }
  function run() {
    if (host === "store.steampowered.com") onStore();
    else if (host === "steamcommunity.com" && location.pathname === "/chat/clientjstoken") onTokenPage();
  }
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", run);
  } else {
    run();
  }
})();
