//! Isolated, ephemeral campus webviews. Credentials stay in the native cookie store;
//! remote pages have no launcher capabilities. The only password path is the
//! explicit "fill login" menu action, which runs only on school login pages.
use crate::network::{self, AccessMode};
use base64::Engine as _;
use cookie_store::{CookieDomain, CookieExpiration};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{
    menu::{Menu, MenuItem, Submenu},
    webview::{Cookie, NewWindowResponse, PageLoadEvent},
    AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_opener::OpenerExt;
use url::Url;

const PREFIX: &str = "campus-web-";
/// Window labels carry a generation suffix, but every window of one account
/// belongs to the same campus browsing session. Renewing the main session
/// bumps the generation while the existing window keeps playing; lookups must
/// therefore match the account prefix, not the exact label.
pub(crate) fn account_window_prefix(account_id: &str) -> String {
    format!("{PREFIX}{account_id}-")
}
/// Interval for keeping an idle LMS / WebVPN browser window alive during long
/// video playback.
const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(600);
/// Cooldown between automatic login-page recovery attempts in one campus
/// window, preventing redirect loops when MFA, captcha, or no saved password
/// prevents unattended sign-in.
const RECOVER_COOLDOWN: Duration = Duration::from_secs(60);
/// Avoid probing the session on every window focus click, while still running
/// an immediate check when the user returns after a long sleep.
const FOCUS_KEEP_ALIVE_COOLDOWN: Duration = Duration::from_secs(60);

pub type RecoveryHandler = Arc<dyn Fn(AppHandle, String, Url, Option<Url>) + Send + Sync>;
/// Called after a non-login LMS page finished loading, so the caller can save
/// the webview's own cookies back into the account book.
pub type ContentHandler = Arc<dyn Fn(AppHandle, String) + Send + Sync>;
/// Called on every keep-alive tick for an open campus window. The command layer
/// uses it to probe/renew the saved LMS session with Rust requests, which also
/// works while the window shows the RMS replay player on another origin.
pub type KeepAliveHandler = Arc<dyn Fn(AppHandle, String) + Send + Sync>;

pub struct Session {
    pub account_id: String,
    pub generation: u64,
    pub display_name: String,
    pub mode: AccessMode,
    pub cookies: String,
    /// Additional service cookie jars (e.g. `sites["lms"]`) overlaid on top of
    /// `cookies` so fresher SSO/site cookies win over the initial snapshot.
    pub extra_cookies: Vec<String>,
    /// Optional hook invoked when a loaded page lands on CAS / WebVPN login,
    /// allowing the caller to refresh credentials and re-seed cookies.
    pub on_login_page: Option<RecoveryHandler>,
    /// Optional hook invoked after an LMS page finished loading normally.
    pub on_content_page: Option<ContentHandler>,
    /// Optional hook invoked on every keep-alive tick.
    pub on_keep_alive: Option<KeepAliveHandler>,
}

fn campus_domain(host: &str) -> bool {
    host == "xjtu.edu.cn" || host.ends_with(".xjtu.edu.cn")
}

pub(crate) fn logical_campus_url(url: &Url) -> Url {
    if url.host_str() == Some("webvpn.xjtu.edu.cn") {
        xjtu_login_core::logical_url(url).unwrap_or_else(|_| url.clone())
    } else {
        url.clone()
    }
}

/// True when `url` (directly or through WebVPN) targets 思源学堂 or its replay /
/// media / Keycloak hosts, or a CAS login redirecting back to them.
pub fn is_lms_url(url: &Url) -> bool {
    let logical = logical_campus_url(url);
    if matches!(
        logical.host_str(),
        Some(
            "lms.xjtu.edu.cn"
                | "rms-v5.xjtu.edu.cn"
                | "media.xjtu.edu.cn"
                | "review-class.xjtu.edu.cn"
                | "identity1.xjtu.edu.cn"
        )
    ) {
        return true;
    }
    if logical.host_str() == Some("login.xjtu.edu.cn") {
        return logical.query_pairs().any(|(k, v)| {
            k == "service" && (v.contains("lms.xjtu.edu.cn") || v.contains("identity1.xjtu.edu.cn"))
        });
    }
    false
}

/// True when a finished navigation landed on the CAS or WebVPN login screen
/// instead of silently completing SSO.
pub fn is_login_page(url: &Url) -> bool {
    if url.host_str() == Some("webvpn.xjtu.edu.cn") {
        let path = url.path();
        if path == "/login" || path.starts_with("/users/sign_in") {
            return true;
        }
    }
    let logical = logical_campus_url(url);
    // The LMS sign-in chain passes through this Keycloak broker; a page loaded
    // here is an authentication screen, not LMS content.
    if logical.host_str() == Some("identity1.xjtu.edu.cn") {
        return true;
    }
    logical.host_str() == Some("login.xjtu.edu.cn") && logical.path().starts_with("/cas/login")
}

/// Metadata carried by an RMS replay player URL. The LMS `player-url` token
/// (and the RMS session exchanged from it) lives for 24 hours; the RMS page
/// exchanges it only once at load, so a replay left open longer starts failing
/// with a load error until the page is reopened with a fresh URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReplayTokenInfo {
    pub expires_at: i64,
    pub activity: Option<u64>,
}

/// Decode the expiry and lesson activity from an RMS `lesson-activity` embed
/// URL. The URL is supplied by the LMS (or derived from it), so this is only
/// used to decide when to renew, not for authentication.
pub(crate) fn replay_token_info(url: &Url) -> Option<ReplayTokenInfo> {
    let logical = logical_campus_url(url);
    if logical.host_str() != Some("rms-v5.xjtu.edu.cn")
        || !logical.path().starts_with("/embed/lms/lesson-activity/")
    {
        return None;
    }
    let token = logical
        .query_pairs()
        .find(|(key, _)| key == "token")
        .map(|(_, value)| value)?;
    let payload = decode_jwt_payload(&token)?;
    let expires_at = payload.get("exp").and_then(serde_json::Value::as_i64)?;
    let activity = logical
        .query_pairs()
        .find(|(key, _)| key == "activity_id")
        .and_then(|(_, value)| value.parse::<u64>().ok())
        .or_else(|| {
            payload
                .get("track_capture")
                .and_then(|capture| capture.get("lesson_activity_id"))
                .and_then(serde_json::Value::as_u64)
        });
    Some(ReplayTokenInfo {
        expires_at,
        activity,
    })
}

fn decode_jwt_payload(token: &str) -> Option<serde_json::Value> {
    let payload = token.split('.').nth(1)?.trim_end_matches('=');
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Evaluated by the keep-alive to inspect the current campus page. Its result
/// is a JSON object and never contains cookies; a replay token can appear in
/// `scheduled`/`frames` and must not be logged.
pub(crate) const REPLAY_PAGE_STATE_SCRIPT: &str = r#"
(function(){
  try {
    function failedText(text) {
      if (typeof text !== 'string') return false;
      var lower = text.toLowerCase();
      return text.indexOf('加载失败') >= 0
        || text.indexOf('加载出错') >= 0
        || text.indexOf('无法播放此内容') >= 0
        || lower.indexOf('failed to load') >= 0
        || lower.indexOf('load failed') >= 0
        || lower.indexOf('error loading') >= 0
        || lower.indexOf('unable to play') >= 0
        || lower.indexOf('no auth token') >= 0;
    }
    var frames = [];
    var failedFrames = [];
    var list = document.querySelectorAll('iframe');
    for (var i = 0; i < list.length; i++) {
      var src = list[i].getAttribute('src') || '';
      if (!src) continue;
      var href = src;
      try { href = new URL(src, window.location.href).href; } catch (e) {}
      frames.push({ src: src, href: href });
      // A WebVPN-proxied LMS page and its iframe share an origin, so the
      // player error text is readable. Direct RMS iframes are cross-origin and
      // are handled by the token-expiry timer instead.
      try {
        var doc = list[i].contentDocument;
        if (doc && doc.body && failedText(doc.body.innerText || '')) {
          failedFrames.push(src);
        }
      } catch (e) {}
    }
    var video = document.querySelector('video');
    var topFailed = false;
    if (window.location.pathname.indexOf('/embed/lms/') >= 0 && document.body) {
      topFailed = failedText(document.body.innerText || '');
    }
    return {
      href: window.location.href,
      frames: frames,
      failedFrames: failedFrames,
      failed: topFailed,
      playing: !!(video && !video.paused && !video.ended && video.readyState > 2),
      currentTime: video && isFinite(video.currentTime) ? video.currentTime : 0,
      hidden: document.visibilityState === 'hidden',
      focused: (function(){ try { return typeof document.hasFocus === 'function' ? document.hasFocus() : true; } catch (e) { return true; } })(),
      scheduled: typeof window.__xjtuLauncherReplayScheduled === 'string' ? window.__xjtuLauncherReplayScheduled : '',
      alive: window.__xjtuLauncherReplayAlive === true
    };
  } catch (e) {
    return { href: '', frames: [], failedFrames: [], failed: false, playing: false, currentTime: 0, hidden: false, focused: true, scheduled: '', alive: false };
  }
})()
"#;

/// Install a one-shot refresh for a replay window or its iframe. The fresh
/// URL is fetched by Rust; this script only waits for a safe moment and swaps
/// it in. A top-level player, and a same-origin LMS iframe, carry the current
/// playback time over with `started_at`; a cross-origin direct RMS iframe
/// falls back to the position already in its URL.
const REPLAY_REFRESH_TEMPLATE: &str = r#"
(function(cfg){
  try {
    if (window.location.href !== cfg.observed) return "stale";
    function currentVideo() { return document.querySelector('video'); }
    function isPlaying() {
      var video = currentVideo();
      return !!(video && !video.paused && !video.ended && video.readyState > 2);
    }
    function isHidden() { return document.visibilityState === 'hidden'; }
    function isFocused() {
      try { return typeof document.hasFocus === 'function' ? document.hasFocus() : true; } catch (e) { return true; }
    }
    function findFrame() {
      if (!cfg.frame) return null;
      var list = document.querySelectorAll('iframe');
      for (var i = 0; i < list.length; i++) {
        if ((list[i].getAttribute('src') || '') === cfg.frame) return list[i];
      }
      return null;
    }
    if (cfg.frame && !findFrame()) return "missing";
    var generation = (window.__xjtuLauncherReplayGeneration || 0) + 1;
    window.__xjtuLauncherReplayGeneration = generation;
    window.__xjtuLauncherReplayScheduled = cfg.fresh;
    window.__xjtuLauncherReplayAlive = true;
    function stop() {
      window.__xjtuLauncherReplayAlive = false;
      if (window.__xjtuLauncherReplayGeneration === generation) {
        window.__xjtuLauncherReplayScheduled = '';
      }
    }
    function go() {
      if (window.__xjtuLauncherReplayGeneration !== generation) return true;
      if (window.location.href !== cfg.observed) { stop(); return true; }
      var force = cfg.force === true || Date.now() >= cfg.expiresAt * 1000;
      if (!force) {
        if (cfg.frame) {
          // A same-origin WebVPN iframe exposes its player state; direct RMS
          // iframes stay cross-origin and wait for expiry unless backgrounded.
          var earlyFrame = findFrame();
          var earlyPlaying = false;
          try {
            var earlyDoc = earlyFrame && earlyFrame.contentDocument;
            var earlyVideo = earlyDoc && earlyDoc.querySelector('video');
            earlyPlaying = !!(earlyVideo && !earlyVideo.paused && !earlyVideo.ended && earlyVideo.readyState > 2);
          } catch (e) {}
          if (earlyPlaying) return false;
          if (isFocused() && !isHidden()) return false;
        } else {
          var video = currentVideo();
          if (video) {
            // Never interrupt playback just because the window lost focus.
            if (isPlaying()) return false;
            if (isFocused() && !isHidden()) return false;
          }
          // No video element while the token is near expiry: the player has
          // already failed to load, so refresh it now to recover.
        }
      }
      if (cfg.frame) {
        var frame = findFrame();
        if (!frame) { stop(); return true; }
        var frameTarget = new URL(cfg.fresh);
        try {
          var frameDoc = frame.contentDocument;
          var frameVideo = frameDoc && frameDoc.querySelector('video');
          if (frameVideo && isFinite(frameVideo.currentTime) && frameVideo.currentTime > 1) {
            frameTarget.searchParams.set('started_at', String(Math.floor(frameVideo.currentTime)));
          }
        } catch (e) {}
        stop();
        frame.src = frameTarget.href;
      } else {
        var video = currentVideo();
        var target = new URL(cfg.fresh);
        if (video && isFinite(video.currentTime) && video.currentTime > 1) {
          target.searchParams.set('started_at', String(Math.floor(video.currentTime)));
        }
        stop();
        window.location.replace(target.href);
      }
      return true;
    }
    if (go()) return "navigating";
    var tries = 0;
    var timer = window.setInterval(function(){
      tries++;
      if (go() || tries > 240) {
        window.clearInterval(timer);
        stop();
      }
    }, 15000);
    return "scheduled";
  } catch (e) {
    try { window.__xjtuLauncherReplayAlive = false; } catch (ignored) {}
    return "error";
  }
})(__LAUNCHER_REPLAY_CONFIG__)
"#;

/// Build the safe refresh script for a top-level replay window or an LMS
/// iframe. `config` is JSON with `observed`, `fresh`, `expiresAt` and `frame`.
pub(crate) fn replay_refresh_script(config: &serde_json::Value) -> Option<String> {
    let config = serde_json::to_string(config).ok()?;
    Some(REPLAY_REFRESH_TEMPLATE.replacen("__LAUNCHER_REPLAY_CONFIG__", &config, 1))
}

/// Login pages the explicit "fill account and password" action may write to.
/// The LMS sign-in chain passes through the Keycloak broker on `identity1`.
pub(crate) fn fillable_login_page(url: &Url) -> bool {
    is_login_page(url)
}

/// Fills the visible username/password fields and the Vue model used by the
/// XJTU CAS page. It only dispatches input events; it never submits.
const FILL_LOGIN_SCRIPT: &str = r#"
(function(args){
  var u = args[0], p = args[1];
  var visible = function(el){ return !!(el.offsetWidth || el.offsetHeight || el.getClientRects().length); };
  var put = function(el, value){
    var descriptor = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value');
    if (descriptor && descriptor.set) descriptor.set.call(el, value); else el.value = value;
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  };
  var inputs = Array.prototype.slice.call(document.querySelectorAll('input')).filter(visible);
  var pw = inputs.filter(function(el){ return el.type === 'password'; })[0] || null;
  var name = null, best = 0;
  if (pw) {
    inputs.forEach(function(el){
      if (el === pw || el.type === 'password') return;
      if (el.type === 'hidden' || el.type === 'checkbox' || el.type === 'radio' || el.type === 'submit' || el.type === 'button') return;
      var hint = ((el.name || '') + ' ' + (el.id || '') + ' ' + (el.getAttribute('autocomplete') || '') + ' ' + (el.placeholder || '')).toLowerCase();
      var score = 0;
      if (/user|account|login|学号|用户名|账号|手机号/.test(hint)) score += 4;
      if (el.type === 'email' || el.type === 'tel') score += 1;
      if ((el.compareDocumentPosition(pw) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0) score += 2;
      if (score > best) { best = score; name = el; }
    });
  }
  var filled = 0;
  if (name) { put(name, u); filled += 1; }
  if (pw) { put(pw, p); if (pw.focus) pw.focus(); filled += 1; }
  // The XJTU CAS form posts the Vue model fields; update them too so custom
  // components and the submit handler see the filled values.
  try {
    var vm = window.vm;
    if (vm && typeof vm === 'object') {
      if ('passwordLoginUsername' in vm) { vm.passwordLoginUsername = u; filled += 1; }
      if ('passwordLoginPassword' in vm) { vm.passwordLoginPassword = p; filled += 1; }
    }
  } catch (ignored) {}
  return filled;
})(__LAUNCHER_LOGIN_ARGS__)
"#;

pub(crate) fn login_fill_script(username: &str, password: &str) -> Option<String> {
    let args = serde_json::to_string(&[username, password]).ok()?;
    Some(FILL_LOGIN_SCRIPT.replacen("__LAUNCHER_LOGIN_ARGS__", &args, 1))
}

/// Add a snapshot of the webview's own (including HttpOnly) cookies to the
/// saved LMS site jar. The next window can then start with the login the user
/// just completed in the webview, just like a normal persistent browser profile.
pub(crate) fn merge_webview_cookies(
    existing: Option<&str>,
    cookies: &[Cookie<'static>],
) -> Option<String> {
    let mut store = existing
        .and_then(|saved| cookie_store::serde::json::load(saved.as_bytes()).ok())
        .unwrap_or_default();
    let mut changed = false;
    for cookie in cookies {
        let Some(domain) = cookie.domain() else {
            continue;
        };
        let host = domain.trim_start_matches('.');
        if !campus_domain(host) {
            continue;
        }
        let Ok(url) = Url::parse(&format!("https://{host}/")) else {
            continue;
        };
        changed |= store.insert_raw(cookie, &url).is_ok();
    }
    if !changed {
        return None;
    }
    let mut bytes = Vec::new();
    cookie_store::serde::json::save_incl_expired_and_nonpersistent(&store, &mut bytes).ok()?;
    let merged = String::from_utf8(bytes).ok()?;
    if let Some(previous) = existing {
        if cookie_state(previous) == cookie_state(&merged) {
            return None;
        }
    }
    Some(merged)
}

/// Order-independent representation of a cookie jar, used to skip a redundant
/// account-book write (and the lms revision bump that comes with it).
fn cookie_state(snapshot: &str) -> Option<Vec<String>> {
    let store = cookie_store::serde::json::load(snapshot.as_bytes()).ok()?;
    let mut items: Vec<String> = store
        .iter_any()
        .map(|cookie| format!("{cookie:?}"))
        .collect();
    items.sort();
    Some(items)
}

fn collect_cookies(
    snapshot: &str,
    merged: &mut BTreeMap<(String, String, String), Cookie<'static>>,
) -> Result<(), String> {
    let store = cookie_store::serde::json::load(snapshot.as_bytes())
        .map_err(|_| "校园会话无法读取，请重新登录")?;
    for stored in store.iter_unexpired() {
        let host = match &stored.domain {
            CookieDomain::HostOnly(host) | CookieDomain::Suffix(host) if campus_domain(host) => {
                host
            }
            _ => continue,
        };
        // Preserve Secure, HttpOnly and SameSite from the original Set-Cookie.
        let mut cookie: Cookie<'static> = std::ops::Deref::deref(stored).clone().into_owned();
        cookie.set_domain(host.clone());
        cookie.set_path(stored.path.to_string());
        // Never reset a relative Max-Age when restoring an older session.
        cookie.set_max_age(None);
        match stored.expires {
            CookieExpiration::AtUtc(expires) => cookie.set_expires(expires),
            CookieExpiration::SessionEnd => cookie.unset_expires(),
        }
        let key = (
            host.to_ascii_lowercase(),
            stored.path.to_string(),
            cookie.name().to_string(),
        );
        // The same cookie may exist in both the main account snapshot and a
        // site jar copied at another time. Keep the one with the later expiry:
        // renewing a TGC / SSO cookie extends it, so a stale jar cannot roll
        // back a fresh login just because it is applied later.
        let replace = match merged.get(&key) {
            Some(current) => cookie_expires_later(&cookie, current),
            None => true,
        };
        if replace {
            merged.insert(key, cookie);
        }
    }
    Ok(())
}

fn cookie_expires_later(candidate: &Cookie<'static>, current: &Cookie<'static>) -> bool {
    match (candidate.expires_datetime(), current.expires_datetime()) {
        (Some(candidate), Some(current)) => candidate >= current,
        (Some(_), None) => true,
        (None, Some(_)) => false,
        // Session cookies carry no timestamp; let the later source win.
        (None, None) => true,
    }
}

#[cfg(test)]
fn session_cookies(snapshot: &str) -> Result<Vec<Cookie<'static>>, String> {
    merge_session_cookies(snapshot, &[])
}

fn merge_session_cookies(base: &str, extras: &[String]) -> Result<Vec<Cookie<'static>>, String> {
    let mut merged = BTreeMap::new();
    collect_cookies(base, &mut merged)?;
    for extra in extras {
        if extra.trim().is_empty() {
            continue;
        }
        // Best-effort overlay: a corrupted secondary jar must not block
        // opening the window with the valid primary session.
        let _ = collect_cookies(extra, &mut merged);
    }
    Ok(merged.into_values().collect())
}

fn apply_cookies(window: &WebviewWindow, cookies: Vec<Cookie<'static>>) -> Result<(), String> {
    for cookie in cookies {
        window
            .set_cookie(cookie)
            .map_err(|_| "无法恢复校园网页登录状态")?;
    }
    Ok(())
}

/// Pushes refreshed cookies into any open campus window belonging to `account_id`
/// without disrupting active playback.
pub fn sync_account_cookies(app: &AppHandle, account_id: &str, base: &str, extras: &[String]) {
    let Ok(cookies) = merge_session_cookies(base, extras) else {
        return;
    };
    let prefix = account_window_prefix(account_id);
    for window in app
        .webview_windows()
        .into_values()
        .filter(|w| w.label().starts_with(&prefix))
    {
        let _ = apply_cookies(&window, cookies.clone());
    }
}

/// Injects fresh cookies into a specific campus window and navigates it to
/// `target`. Used by background login-page recovery.
pub fn reseed_and_navigate(
    app: &AppHandle,
    label: &str,
    base: &str,
    extras: &[String],
    target: Url,
    mode: AccessMode,
) -> Result<(), String> {
    let target = network::browser_address(&target, mode)?;
    let cookies = merge_session_cookies(base, extras)?;
    let Some(window) = app.get_webview_window(label) else {
        return Ok(());
    };
    apply_cookies(&window, cookies)?;
    window.navigate(target).map_err(|_| "无法打开校园页面")?;
    Ok(())
}

fn menu_items(app: &AppHandle) -> tauri::Result<Submenu<tauri::Wry>> {
    Submenu::with_items(
        app,
        "校园网页",
        true,
        &[
            &MenuItem::with_id(
                app,
                "campus.autofill",
                "一键填入账号密码",
                true,
                Some("CmdOrCtrl+Shift+F"),
            )?,
            &MenuItem::with_id(app, "campus.back", "后退", true, Some("CmdOrCtrl+["))?,
            &MenuItem::with_id(app, "campus.forward", "前进", true, Some("CmdOrCtrl+]"))?,
            &MenuItem::with_id(app, "campus.reload", "刷新", true, Some("CmdOrCtrl+R"))?,
            &MenuItem::with_id(
                app,
                "campus.external",
                "在系统浏览器中打开",
                true,
                None::<&str>,
            )?,
        ],
    )
}

pub fn install_menu(app: &AppHandle) -> tauri::Result<()> {
    // macOS menus belong to the app. Windows gets a menu only on the campus window.
    #[cfg(target_os = "macos")]
    {
        let menu = app.menu().map(Ok).unwrap_or_else(|| Menu::default(app))?;
        menu.append(&menu_items(app)?)?;
        app.set_menu(menu)?;
    }
    let _ = app;
    Ok(())
}

pub fn menu_event(app: &AppHandle, id: &str) {
    if !id.starts_with("campus.") {
        return;
    }
    let Some(window) = focused_window(app) else {
        return;
    };
    match id {
        "campus.back" => {
            let _ = window.eval("history.back()");
        }
        "campus.forward" => {
            let _ = window.eval("history.forward()");
        }
        "campus.reload" => {
            let _ = window.eval("location.reload()");
        }
        "campus.external" => {
            if let Ok(url) = window.url() {
                if network::campus_web_url(&url) {
                    let _ = app.opener().open_url(url.as_str(), None::<&str>);
                }
            }
        }
        _ => {}
    }
}

/// The focused campus window, if any. Shared by the menu actions.
pub fn focused_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.webview_windows()
        .into_values()
        .find(|w| w.label().starts_with(PREFIX) && w.is_focused().unwrap_or(false))
}

pub fn close_all(app: &AppHandle) -> Result<(), String> {
    for window in app
        .webview_windows()
        .into_values()
        .filter(|w| w.label().starts_with(PREFIX))
    {
        window
            .destroy()
            .map_err(|_| "校园网页未能关闭，请关闭后再切换账号")?;
    }
    Ok(())
}

fn open_external(app: &AppHandle, url: &Url) {
    if crate::plugins::validate_url(url.as_str()).is_ok() {
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
}

// Queue navigation outside WebKit/WebView2's navigation delegate to avoid re-entry.
fn navigate_later(app: AppHandle, label: String, url: Url, live: Arc<AtomicBool>) {
    tauri::async_runtime::spawn(async move {
        if live.load(Ordering::SeqCst) {
            if let Some(window) = app.get_webview_window(&label) {
                let _ = window.navigate(url);
            }
        }
    });
}

fn keep_alive_script(current: &Url, mode: AccessMode) -> Option<String> {
    if is_login_page(current) {
        return None;
    }
    let logical = logical_campus_url(current);
    if logical.host_str() == Some("lms.xjtu.edu.cn") {
        let ping = network::browser_address(
            &Url::parse("https://lms.xjtu.edu.cn/api/profile").ok()?,
            mode,
        )
        .ok()?;
        let encoded = serde_json::to_string(ping.as_str()).ok()?;
        return Some(format!(
            "fetch({encoded}, {{ credentials: 'include', headers: {{ 'X-Requested-With': 'XMLHttpRequest' }} }}).catch(() => {{}})"
        ));
    }
    if mode == AccessMode::Webvpn && current.host_str() == Some("webvpn.xjtu.edu.cn") {
        return Some("fetch('/', { credentials: 'include' }).catch(() => {})".to_string());
    }
    None
}

fn spawn_keep_alive(
    app: AppHandle,
    label: String,
    mode: AccessMode,
    live: Arc<AtomicBool>,
    handler: Option<KeepAliveHandler>,
    gate: Arc<Mutex<Instant>>,
) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(KEEP_ALIVE_INTERVAL).await;
            if !live.load(Ordering::SeqCst) {
                break;
            }
            if let Ok(mut last) = gate.lock() {
                *last = Instant::now();
            }
            let Some(window) = app.get_webview_window(&label) else {
                break;
            };
            if let Ok(url) = window.url() {
                if let Some(script) = keep_alive_script(&url, mode) {
                    let _ = window.eval(&script);
                }
            }
            if let Some(handler) = handler.as_ref() {
                handler(app.clone(), label.clone());
            }
        }
    });
}

/// Must run from an async command/worker, never a synchronous UI callback.
pub fn open(app: &AppHandle, session: Session, target: Url) -> Result<WebviewWindow, String> {
    uuid::Uuid::parse_str(&session.account_id).map_err(|_| "校园账号标识无效")?;
    let target = network::browser_address(&target, session.mode)?;
    let cookies = merge_session_cookies(&session.cookies, &session.extra_cookies)?;
    let prefix = account_window_prefix(&session.account_id);
    // A main-session renewal bumps the account generation but keeps the open
    // campus window (its cookies are synchronised into it). Look up the window
    // by account, not by today's generation, or the next open would create a
    // second window beside the one still playing.
    if let Some(window) = app
        .webview_windows()
        .into_values()
        .find(|window| window.label().starts_with(&prefix))
    {
        apply_cookies(&window, cookies)?;
        window.navigate(target).map_err(|_| "无法打开校园页面")?;
        window.show().map_err(|_| "无法显示校园窗口")?;
        window.set_focus().map_err(|_| "无法激活校园窗口")?;
        return Ok(window);
    }
    let label = format!("{prefix}{}", session.generation);
    let live = Arc::new(AtomicBool::new(true));
    let ready = Arc::new(AtomicBool::new(false));
    let last_content_url = Arc::new(Mutex::new(Some(target.clone())));
    let last_recover_at = Arc::new(Mutex::new(None::<Instant>));
    // A fresh WebView2 profile per window prevents two accounts sharing InPrivate state.
    // WKWebView uses its own nonpersistent store via incognito on macOS 12+.
    let profile = Arc::new(
        tempfile::Builder::new()
            .prefix("xjtu-campus-web-")
            .tempdir()
            .map_err(|_| "无法创建独立校园浏览会话")?,
    );
    let title = format!("校园网页 · {}", session.display_name);
    let nav_app = app.clone();
    let nav_label = label.clone();
    let nav_live = live.clone();
    let nav_ready = ready.clone();
    let mode = session.mode;
    let popup_app = app.clone();
    let popup_label = label.clone();
    let popup_live = live.clone();
    let load_app = app.clone();
    let load_label = label.clone();
    let load_live = live.clone();
    let load_ready = ready.clone();
    let load_last_url = last_content_url.clone();
    let load_last_recover = last_recover_at.clone();
    let on_login_page = session.on_login_page.clone();
    let on_content_page = session.on_content_page.clone();
    let on_keep_alive = session.on_keep_alive.clone();
    let focus_keep_alive = on_keep_alive.clone();
    let focus_app = app.clone();
    let focus_label = label.clone();
    let focus_live = live.clone();
    let keep_alive_gate = Arc::new(Mutex::new(Instant::now()));
    let focus_gate = keep_alive_gate.clone();
    let builder = WebviewWindowBuilder::new(
        app,
        &label,
        WebviewUrl::External(Url::parse("about:blank").unwrap()),
    )
    .title(&title)
    .inner_size(1180., 800.)
    .min_inner_size(800., 600.)
    .visible(false)
    .incognito(true)
    .data_directory(profile.path().to_owned())
    .user_agent(network::BROWSER_AGENT)
    .on_navigation(move |url| {
        if !nav_live.load(Ordering::SeqCst) {
            return false;
        }
        if url.as_str() == "about:blank" {
            return !nav_ready.load(Ordering::SeqCst);
        }
        if !nav_ready.load(Ordering::SeqCst) {
            return false;
        }
        if let Ok(mapped) = network::browser_address(url, mode) {
            if mapped == *url {
                true
            } else {
                navigate_later(nav_app.clone(), nav_label.clone(), mapped, nav_live.clone());
                false
            }
        } else {
            open_external(&nav_app, url);
            false
        }
    })
    .on_page_load(move |_window, payload| {
        if payload.event() != PageLoadEvent::Finished
            || !load_live.load(Ordering::SeqCst)
            || !load_ready.load(Ordering::SeqCst)
        {
            return;
        }
        let url = payload.url();
        if !is_login_page(url) {
            if network::campus_web_url(url) {
                if let Ok(mut guard) = load_last_url.lock() {
                    *guard = Some(url.clone());
                }
            }
            if is_lms_url(url) {
                if let Some(handler) = on_content_page.as_ref() {
                    handler(load_app.clone(), load_label.clone());
                }
            }
            return;
        }
        let Some(handler) = on_login_page.as_ref() else {
            return;
        };
        let should_recover = load_last_recover
            .lock()
            .map(|mut guard| {
                let now = Instant::now();
                if guard
                    .as_ref()
                    .is_some_and(|prev| now.duration_since(*prev) < RECOVER_COOLDOWN)
                {
                    false
                } else {
                    *guard = Some(now);
                    true
                }
            })
            .unwrap_or(false);
        if !should_recover {
            return;
        }
        let fallback = load_last_url.lock().ok().and_then(|guard| guard.clone());
        handler(load_app.clone(), load_label.clone(), url.clone(), fallback);
    })
    .on_new_window(move |url, _| {
        if popup_live.load(Ordering::SeqCst) {
            if let Ok(mapped) = network::browser_address(&url, mode) {
                navigate_later(
                    popup_app.clone(),
                    popup_label.clone(),
                    mapped,
                    popup_live.clone(),
                );
            } else {
                open_external(&popup_app, &url);
            }
        }
        NewWindowResponse::Deny
    })
    .on_document_title_changed(move |window, page_title| {
        let short: String = page_title
            .chars()
            .filter(|c| !c.is_control())
            .take(100)
            .collect();
        let _ = window.set_title(&if short.trim().is_empty() {
            title.clone()
        } else {
            format!("{short} — {title}")
        });
    });
    #[cfg(not(target_os = "macos"))]
    let builder = builder.menu(
        Menu::with_items(app, &[&menu_items(app).map_err(|_| "无法创建网页菜单")?])
            .map_err(|_| "无法创建网页菜单")?,
    );
    let window = builder.build().map_err(|_| "无法创建校园网页窗口")?;
    let closed = live.clone();
    window.on_window_event(move |event| {
        let _keep_profile_alive = &profile;
        if matches!(event, WindowEvent::Destroyed) {
            closed.store(false, Ordering::SeqCst);
        }
        if matches!(event, WindowEvent::Focused(true)) && focus_live.load(Ordering::SeqCst) {
            if let Some(handler) = focus_keep_alive.as_ref() {
                let run = focus_gate
                    .lock()
                    .map(|mut last| {
                        let now = Instant::now();
                        if now.duration_since(*last) >= FOCUS_KEEP_ALIVE_COOLDOWN {
                            *last = now;
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);
                if run {
                    handler(focus_app.clone(), focus_label.clone());
                }
            }
        }
    });
    let result = (|| {
        // Native setters include HttpOnly cookies and complete before the first request.
        apply_cookies(&window, cookies)?;
        ready.store(true, Ordering::SeqCst);
        window.navigate(target).map_err(|_| "无法打开校园页面")?;
        window.show().map_err(|_| "无法显示校园窗口")?;
        window.set_focus().map_err(|_| "无法激活校园窗口")?;
        Ok(())
    })();
    if let Err(error) = result {
        live.store(false, Ordering::SeqCst);
        let _ = window.destroy();
        return Err(error);
    }
    spawn_keep_alive(
        app.clone(),
        label,
        mode,
        live,
        on_keep_alive,
        keep_alive_gate,
    );
    Ok(window)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot() -> String {
        let mut store = cookie_store::CookieStore::default();
        let school = Url::parse("https://login.xjtu.edu.cn/cas/login").unwrap();
        store
            .parse(
                "TGC=test-only; Secure; HttpOnly; SameSite=Lax; Path=/cas; Max-Age=600",
                &school,
            )
            .unwrap();
        store.parse("session=local; Secure", &school).unwrap();
        assert!(store.parse("expired=gone; Max-Age=0", &school).is_err());
        store
            .parse(
                "other=private; Secure",
                &Url::parse("https://example.com/").unwrap(),
            )
            .unwrap();
        let mut bytes = Vec::new();
        cookie_store::serde::json::save_incl_expired_and_nonpersistent(&store, &mut bytes).unwrap();
        String::from_utf8(bytes).unwrap()
    }
    #[test]
    fn restores_native_cookie_flags_scope_and_absolute_expiry() {
        let cookies = session_cookies(&snapshot()).unwrap();
        assert_eq!(cookies.len(), 2);
        let cookie = cookies.iter().find(|c| c.name() == "TGC").unwrap();
        assert_eq!(cookie.domain(), Some("login.xjtu.edu.cn"));
        assert_eq!(cookie.path(), Some("/cas"));
        assert_eq!(cookie.secure(), Some(true));
        assert_eq!(cookie.http_only(), Some(true));
        assert_eq!(
            cookie.same_site().map(|s| s.to_string()),
            Some("Lax".into())
        );
        assert!(cookie.max_age().is_none());
        assert!(cookie.expires_datetime().is_some());
        let session = cookies.iter().find(|c| c.name() == "session").unwrap();
        assert_eq!(session.path(), Some("/cas"));
        assert!(session.expires_datetime().is_none());
    }
    #[test]
    fn browser_routing_does_not_expand_backend_authentication_allowlist() {
        // identity1 is on the backend list for the LMS Keycloak hop; pick a
        // school host that stays browser-only.
        for host in ["syxt.xjtu.edu.cn", "web.xjtu.edu.cn"] {
            let url = Url::parse(&format!("https://{host}/path?a=1#section")).unwrap();
            assert_eq!(
                network::browser_address(&url, AccessMode::Direct).unwrap(),
                url
            );
            let vpn = network::browser_address(&url, AccessMode::Webvpn).unwrap();
            assert_eq!(vpn.host_str(), Some("webvpn.xjtu.edu.cn"));
            assert_eq!(vpn.query(), url.query());
            assert_eq!(vpn.fragment(), url.fragment());
            assert_eq!(
                network::browser_address(&vpn, AccessMode::Webvpn).unwrap(),
                vpn
            );
            assert!(!network::trusted(&url));
        }
        for invalid in [
            "https://xjtu.edu.cn.evil.test",
            "https://evilxjtu.edu.cn",
            "http://login.xjtu.edu.cn",
            "https://u:p@login.xjtu.edu.cn",
            "https://login.xjtu.edu.cn:8443",
            "file:///etc/passwd",
            "tauri://localhost",
        ] {
            assert!(
                network::browser_address(&Url::parse(invalid).unwrap(), AccessMode::Direct)
                    .is_err()
            );
        }
    }

    #[test]
    fn merge_session_cookies_overlays_fresher_lms_and_sso_cookies() {
        let mut extra_store = cookie_store::CookieStore::default();
        let cas = Url::parse("https://login.xjtu.edu.cn/cas/login").unwrap();
        extra_store
            .parse(
                "TGC=fresh-tgc; Secure; HttpOnly; SameSite=Lax; Path=/cas; Max-Age=1200",
                &cas,
            )
            .unwrap();
        let lms = Url::parse("https://lms.xjtu.edu.cn/").unwrap();
        extra_store
            .parse("session=lms-sid; Secure; HttpOnly; Path=/", &lms)
            .unwrap();
        let kc = Url::parse("https://identity1.xjtu.edu.cn/auth/").unwrap();
        extra_store
            .parse(
                "KEYCLOAK_IDENTITY=kc-val; Secure; HttpOnly; Path=/auth/",
                &kc,
            )
            .unwrap();
        let mut bytes = Vec::new();
        cookie_store::serde::json::save_incl_expired_and_nonpersistent(&extra_store, &mut bytes)
            .unwrap();
        let extra = String::from_utf8(bytes).unwrap();

        let merged = merge_session_cookies(&snapshot(), &[extra]).unwrap();
        let tgc = merged
            .iter()
            .find(|c| c.domain() == Some("login.xjtu.edu.cn") && c.name() == "TGC")
            .unwrap();
        assert_eq!(tgc.value(), "fresh-tgc");
        assert!(merged
            .iter()
            .any(|c| c.domain() == Some("login.xjtu.edu.cn") && c.name() == "session"));
        assert!(merged
            .iter()
            .any(|c| c.domain() == Some("lms.xjtu.edu.cn") && c.name() == "session"));
        assert!(merged.iter().any(
            |c| c.domain() == Some("identity1.xjtu.edu.cn") && c.name() == "KEYCLOAK_IDENTITY"
        ));

        // A stale site jar with an earlier expiry must not roll back the newer
        // TGC from the main account snapshot.
        let mut stale_store = cookie_store::CookieStore::default();
        stale_store
            .parse(
                "TGC=stale-tgc; Secure; HttpOnly; SameSite=Lax; Path=/cas; Max-Age=60",
                &cas,
            )
            .unwrap();
        let mut stale_bytes = Vec::new();
        cookie_store::serde::json::save_incl_expired_and_nonpersistent(
            &stale_store,
            &mut stale_bytes,
        )
        .unwrap();
        let stale = String::from_utf8(stale_bytes).unwrap();
        let merged = merge_session_cookies(&snapshot(), &[stale]).unwrap();
        let tgc = merged
            .iter()
            .find(|c| c.domain() == Some("login.xjtu.edu.cn") && c.name() == "TGC")
            .unwrap();
        assert_eq!(tgc.value(), "test-only");
    }

    #[test]
    fn detects_lms_and_login_pages_across_direct_and_webvpn() {
        let lms = Url::parse("https://lms.xjtu.edu.cn/course/42").unwrap();
        let rms = Url::parse("https://rms-v5.xjtu.edu.cn/player?token=abc").unwrap();
        let cas = Url::parse(
            "https://login.xjtu.edu.cn/cas/login?service=https%3A%2F%2Flms.xjtu.edu.cn%2F",
        )
        .unwrap();
        let vpn_lms = network::browser_address(&lms, AccessMode::Webvpn).unwrap();
        let vpn_cas = network::browser_address(&cas, AccessMode::Webvpn).unwrap();
        let vpn_login = Url::parse("https://webvpn.xjtu.edu.cn/login").unwrap();
        let keycloak = Url::parse(
            "https://identity1.xjtu.edu.cn/auth/realms/xjtu/protocol/cas/login?service=https%3A%2F%2Flms.xjtu.edu.cn%2Flogin",
        )
        .unwrap();

        assert!(is_lms_url(&lms));
        assert!(is_lms_url(&rms));
        assert!(is_lms_url(&cas));
        assert!(is_lms_url(&vpn_lms));
        assert!(is_lms_url(&vpn_cas));
        assert!(!is_lms_url(&vpn_login));

        assert!(!is_login_page(&lms));
        assert!(!is_login_page(&rms));
        assert!(is_login_page(&cas));
        assert!(is_login_page(&vpn_cas));
        assert!(is_login_page(&vpn_login));
        assert!(is_login_page(&keycloak));

        assert!(keep_alive_script(&lms, AccessMode::Direct)
            .unwrap()
            .contains("https://lms.xjtu.edu.cn/api/profile"));
        assert!(keep_alive_script(&vpn_lms, AccessMode::Webvpn)
            .unwrap()
            .contains("webvpn.xjtu.edu.cn"));
        assert!(keep_alive_script(&cas, AccessMode::Direct).is_none());
    }

    #[test]
    fn account_window_prefix_spans_generation_bumps_without_matching_other_accounts() {
        let old = format!("{}{}-3", PREFIX, "account-a");
        let renewed = format!("{}{}-4", PREFIX, "account-a");
        let prefix = account_window_prefix("account-a");
        assert!(old.starts_with(&prefix));
        assert!(renewed.starts_with(&prefix));
        assert!(!format!("{}{}-3", PREFIX, "account-ab").starts_with(&prefix));
        assert!(!format!("{PREFIX}account-b-3").starts_with(&prefix));
    }

    fn webview_cookie_fixture() -> Vec<Cookie<'static>> {
        let mut store = cookie_store::CookieStore::default();
        let lms = Url::parse("https://lms.xjtu.edu.cn/").unwrap();
        store
            .parse("session=from-webview; Path=/; Secure; HttpOnly", &lms)
            .unwrap();
        let cas = Url::parse("https://login.xjtu.edu.cn/cas/login").unwrap();
        store
            .parse(
                "TGC=fresh-from-webview; Domain=login.xjtu.edu.cn; Path=/cas; Secure; HttpOnly",
                &cas,
            )
            .unwrap();
        let mut bytes = Vec::new();
        cookie_store::serde::json::save_incl_expired_and_nonpersistent(&store, &mut bytes).unwrap();
        session_cookies(&String::from_utf8(bytes).unwrap()).unwrap()
    }

    #[test]
    fn webview_cookies_are_saved_for_the_next_window() {
        let merged = merge_webview_cookies(Some(&snapshot()), &webview_cookie_fixture()).unwrap();
        let cookies = session_cookies(&merged).unwrap();
        assert!(cookies.iter().any(|c| c.name() == "session"
            && c.domain() == Some("lms.xjtu.edu.cn")
            && c.value() == "from-webview"));
        assert!(cookies
            .iter()
            .any(|c| c.name() == "TGC" && c.value() == "fresh-from-webview"));
        // Cookies already in the saved jar but absent from this read stay usable.
        assert!(cookies
            .iter()
            .any(|c| c.name() == "session" && c.domain() == Some("login.xjtu.edu.cn")));
        assert!(merge_webview_cookies(None, &[]).is_none());
        // Reading back the same cookie state must not trigger another write.
        assert!(merge_webview_cookies(Some(&merged), &webview_cookie_fixture()).is_none());
    }

    #[test]
    fn fill_login_page_detection_and_script_never_submit() {
        let cas = Url::parse(
            "https://login.xjtu.edu.cn/cas/login?service=https%3A%2F%2Flms.xjtu.edu.cn%2F",
        )
        .unwrap();
        let keycloak = Url::parse(
            "https://identity1.xjtu.edu.cn/auth/realms/xjtu/protocol/openid-connect/auth",
        )
        .unwrap();
        let lms = Url::parse("https://lms.xjtu.edu.cn/course/42").unwrap();
        assert!(fillable_login_page(&cas));
        assert!(fillable_login_page(&keycloak));
        assert!(!fillable_login_page(&lms));

        let password = "a-quote\"-and-backslash-\\\n";
        let script = login_fill_script("student", password).unwrap();
        let args = serde_json::to_string(&["student", password]).unwrap();
        assert!(script.contains(&args));
        assert!(!script.contains(".submit("));
        assert!(!script.contains("form.submit"));
    }

    fn replay_token(expires_at: i64, activity: u64) -> String {
        let payload = serde_json::json!({
            "exp": expires_at,
            "track_capture": { "lesson_activity_id": activity }
        });
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(payload.to_string());
        format!("header.{payload}.signature")
    }

    #[test]
    fn replay_token_expiry_and_activity_work_directly_and_through_webvpn() {
        let token = replay_token(1_798_779_424, 2_010_644);
        let direct = Url::parse(&format!(
            "https://rms-v5.xjtu.edu.cn/embed/lms/lesson-activity/abc/detail?token={token}&lang=zh-CN"
        ))
        .unwrap();
        let info = replay_token_info(&direct).unwrap();
        assert_eq!(info.expires_at, 1_798_779_424);
        assert_eq!(info.activity, Some(2_010_644));

        let vpn = network::browser_address(&direct, AccessMode::Webvpn).unwrap();
        assert_eq!(vpn.host_str(), Some("webvpn.xjtu.edu.cn"));
        assert_eq!(replay_token_info(&vpn), Some(info));
        assert_eq!(
            logical_campus_url(&vpn).host_str(),
            Some("rms-v5.xjtu.edu.cn")
        );

        // Older links without activity_id fall back to the lesson id carried in
        // the signed token; an explicit query value wins.
        let no_activity = Url::parse(&format!(
            "https://rms-v5.xjtu.edu.cn/embed/lms/lesson-activity/abc/detail?token={token}"
        ))
        .unwrap();
        assert_eq!(
            replay_token_info(&no_activity).unwrap().activity,
            Some(2_010_644)
        );
        let override_activity = Url::parse(&format!(
            "https://rms-v5.xjtu.edu.cn/embed/lms/lesson-activity/abc/detail?token={token}&activity_id=1234"
        ))
        .unwrap();
        assert_eq!(
            replay_token_info(&override_activity).unwrap().activity,
            Some(1234)
        );

        assert!(replay_token_info(&Url::parse("https://lms.xjtu.edu.cn/").unwrap()).is_none());
        assert!(replay_token_info(
            &Url::parse(&format!(
                "https://rms-v5.xjtu.edu.cn/embed/lms/lesson-resource/abc/detail?token={token}"
            ))
            .unwrap()
        )
        .is_none());
        assert!(replay_token_info(
            &Url::parse("https://rms-v5.xjtu.edu.cn/embed/lms/lesson-activity/abc/detail").unwrap()
        )
        .is_none());
    }

    #[test]
    fn replay_refresh_script_keeps_json_safe_and_preserves_behaviour() {
        let config = serde_json::json!({
            "observed": "https://lms.xjtu.edu.cn/course/1/learning-activity#/2",
            "fresh": "https://rms-v5.xjtu.edu.cn/embed/lms/lesson-activity/abc/detail?token=fresh&lang=zh-CN",
            "expiresAt": 1_798_779_424i64,
            "frame": "https://rms-v5.xjtu.edu.cn/embed/lms/lesson-activity/abc/detail?token=old"
        });
        let script = replay_refresh_script(&config).unwrap();
        assert!(!script.contains("__LAUNCHER_REPLAY_CONFIG__"));
        assert!(script
            .contains("\"observed\":\"https://lms.xjtu.edu.cn/course/1/learning-activity#/2\""));
        assert!(script.contains("frame.src = frameTarget.href"));
        assert!(script.contains("started_at"));
        assert!(script.contains("__xjtuLauncherReplayAlive"));
        assert!(script.contains("Date.now() >= cfg.expiresAt * 1000"));
        assert!(script.contains("cfg.force === true"));
        // A top-level player must not be refreshed just because the window lost
        // focus while a video is still playing.
        assert!(script.contains("if (isPlaying()) return false;"));
        assert!(script.contains("contentDocument"));
        assert!(script.contains("frameTarget.href"));
        assert!(REPLAY_PAGE_STATE_SCRIPT.contains("failedFrames"));
        assert!(REPLAY_PAGE_STATE_SCRIPT.contains("加载失败"));
        assert!(REPLAY_PAGE_STATE_SCRIPT.contains("frames.push({ src: src, href: href })"));
        assert!(REPLAY_PAGE_STATE_SCRIPT.contains("failed to load"));
        assert!(REPLAY_PAGE_STATE_SCRIPT.contains("error loading"));
    }
}
