//! Tauri commands for the network domain.

use super::accounts::account_changed;
use super::school::run_lms_read_with_renew;
use super::session::{
    refresh_saved_session, renew_direct_session, renew_lms_session, renew_main_session,
    NetworkCheck, SessionRefresh,
};
use crate::*;
use std::sync::Arc;
use tauri::{Manager, WebviewWindow};
use url::Url;

/// Outcome of adapting the saved access route to the network the app is on.
enum Adopted {
    Switched,
    NeedsManual,
}

/// Keeps the saved route in step with the current network. Tried in order:
/// reuse the saved session on the new route (no login), then sign in again
/// with the saved password. Without a password and without a working session,
/// changing `mode` alone would break every campus request, so the caller asks
/// the user to log in again.
async fn adopt_access_mode(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    account: &crate::identity::accounts::Account,
    mode: network::AccessMode,
    generation: u64,
) -> Result<Adopted, String> {
    let session = vault::Session {
        degree: account.degree.clone(),
        token: account.token.clone(),
        mode,
        cookies: Some(account.cookies.clone()),
    };
    if campus::session_valid(&session).await {
        let patched = state
            .login()
            .patch_account(&account.id, Some(generation), |account| {
                account.mode = mode;
                Ok(())
            })
            .await;
        if let Err(error) = patched {
            // A main-session renewal can finish while the route is being
            // tested; it bumps the generation but keeps the same account and
            // already probed the network itself. Accept it when the stored
            // route now matches; otherwise the change is real, so report it.
            let snapshot = state.login().snapshot().await?;
            if snapshot.account.id == account.id && snapshot.account.mode == mode {
                return Ok(Adopted::Switched);
            }
            return Err(error);
        }
        return Ok(Adopted::Switched);
    }
    if account.password.is_none() {
        return Ok(Adopted::NeedsManual);
    }
    match renew_main_session(app, state, None, true, false).await? {
        SessionRefresh::Refreshed => Ok(Adopted::Switched),
        SessionRefresh::NeedsManual => Ok(Adopted::NeedsManual),
    }
}

#[tauri::command]
pub(crate) async fn check_network(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<NetworkCheck, String> {
    main_only(&window)?;
    let generation = state.login().generation();
    let path = accounts_path(&app)?;
    let (mut session, mut account) = match state.login().snapshot().await {
        Ok(snapshot) => {
            let account = snapshot.account;
            (
                Some(vault::Session {
                    degree: account.degree.clone(),
                    token: account.token.clone(),
                    mode: account.mode,
                    cookies: Some(account.cookies.clone()),
                }),
                Some(account),
            )
        }
        // A machine that never bound an account can still use the legacy
        // device session saved in the vault.
        Err(_) if !path.exists() => (vault::session()?, None),
        Err(_) => (None, None),
    };
    let Some(active) = session.as_ref() else {
        return Ok(NetworkCheck {
            tone: "neutral",
            message: "未绑定校园账号，无法检测校园网络".into(),
            direct_session: false,
        });
    };
    let mut direct_session = account
        .as_ref()
        .is_some_and(|account| account.direct_cookies.is_some());
    let direct = campus::reachable(active, network::AccessMode::Direct).await;
    let vpn = !direct && campus::reachable(active, network::AccessMode::Webvpn).await;
    if generation != state.login().generation() {
        return Err("账户状态已变化，请重新检查".into());
    }
    let desired = if direct {
        network::AccessMode::Direct
    } else if vpn {
        network::AccessMode::Webvpn
    } else {
        return Ok(NetworkCheck {
            tone: "neutral",
            message: "校园网和 vpn 均不可用".into(),
            direct_session,
        });
    };
    // The saved route can outlive the network it was chosen on: a WebVPN
    // account stays on WebVPN after the machine joins the campus network, and
    // a direct account fails once it leaves. Adopt the route that works now
    // instead of waiting for every service session to expire.
    let mut switched = false;
    if let Some(current) = account.as_ref() {
        if current.mode != desired {
            match adopt_access_mode(&app, &state, current, desired, generation).await? {
                Adopted::Switched => {
                    if let Ok(snapshot) = state.login().snapshot().await {
                        switched = snapshot.account.mode == desired;
                        direct_session = snapshot.account.direct_cookies.is_some();
                        session = Some(vault::Session {
                            degree: snapshot.account.degree.clone(),
                            token: snapshot.account.token.clone(),
                            mode: snapshot.account.mode,
                            cookies: Some(snapshot.account.cookies.clone()),
                        });
                        account = Some(snapshot.account);
                    }
                    if switched {
                        account_changed(
                            &app,
                            if direct {
                                "已切换到校园网直连"
                            } else {
                                "已切换到 VPN"
                            },
                        );
                    }
                }
                Adopted::NeedsManual => {
                    return Ok(NetworkCheck {
                        tone: "manual",
                        message: "网络环境已变化，请重新登录校园账号".into(),
                        direct_session,
                    });
                }
            }
        }
    }
    let Some(active) = session.as_ref() else {
        return Ok(NetworkCheck {
            tone: "neutral",
            message: "未绑定校园账号，无法检测校园网络".into(),
            direct_session,
        });
    };
    let (tone, mut message) = if direct {
        (
            "campus",
            if switched {
                "校园网环境下，已切换到直连".to_string()
            } else {
                "校园网环境下，网络可正常访问".to_string()
            },
        )
    } else {
        (
            "vpn",
            if switched {
                "检测到非校园网环境，已切换到 vpn".to_string()
            } else {
                "检测到非校园网环境，目前自动连接vpn".to_string()
            },
        )
    };
    // A bound account can outlive its VPN session; refresh it on the spot when
    // the saved password allows an unattended login. A session that cannot be
    // renewed turns the whole result red.
    let academic_ok = match &account {
        Some(account) => school::academic_available(account).await,
        None => true,
    };
    if !campus::session_valid(active).await || !academic_ok {
        match refresh_saved_session(&app, &state).await {
            Ok(SessionRefresh::Refreshed) => message.push_str("，校园会话已刷新"),
            Ok(SessionRefresh::NeedsManual) => {
                return Ok(NetworkCheck {
                    tone: "manual",
                    message: "校园会话已失效，请手动重新登录".into(),
                    direct_session,
                })
            }
            Err(error) => {
                return Ok(NetworkCheck {
                    tone: "manual",
                    message: format!("自动登录失败：{error}，请手动重新登录"),
                    direct_session,
                })
            }
        }
    }
    // Direct-only tools (card, fitness) need their own CAS session. Prepare it
    // here so opening one does not have to wait; failures leave the existing
    // "VPN 下不可用" label untouched.
    if let Some(account) = &account {
        if account.mode == network::AccessMode::Webvpn
            && account.direct_cookies.is_none()
            && account.password.is_some()
            && renew_direct_session(&app, &state, None, false)
                .await
                .is_ok()
        {
            direct_session = true;
        }
    }
    Ok(NetworkCheck {
        tone,
        message,
        direct_session,
    })
}
/// Public notice boards shown on the home page. No account or cookies are
/// involved; the closed channel list lives in `school::notices`.
#[tauri::command]
pub(crate) async fn campus_notices(
    window: WebviewWindow,
    channel: String,
    limit: u32,
) -> Result<serde_json::Value, String> {
    main_only(&window)?;
    school::notices::list(&channel, limit).await
}

#[tauri::command]
pub(crate) async fn open_external(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    url: String,
) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    main_only(&window)?;
    let url = plugins::validate_url(&url)?;
    if !network::campus_web_url(&url) {
        return app
            .opener()
            .open_url(url.as_str(), None::<&str>)
            .map_err(|_| "无法打开系统浏览器".into());
    }
    open_campus_url(&app, &state, url).await
}

/// Secondary cookie jars overlaid on top of `account.cookies` when seeding a
/// campus browser window. Later jars override older cookies for the same
/// `(domain, path, name)`, so fresher LMS / Keycloak / CAS / WebVPN cookies win.
pub(crate) fn browser_extra_cookies(account: &accounts::Account) -> Vec<String> {
    let mut extras = Vec::new();
    if account.mode == network::AccessMode::Webvpn {
        if let Some(vpn) = account
            .webvpn_cookies
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            extras.push(vpn.to_string());
        }
    }
    if let Some(lms) = account
        .sites
        .get("lms")
        .and_then(|site| site.cookies.as_deref())
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        extras.push(lms.to_string());
    }
    extras
}

/// Silently refreshes credentials and re-seeds the campus browser window when a
/// long-running session bounces back to the CAS or WebVPN login page.
async fn recover_campus_window(
    app: tauri::AppHandle,
    label: String,
    account_id: String,
    mode: network::AccessMode,
    login_url: url::Url,
    fallback_url: Option<url::Url>,
) {
    let state = app.state::<AppState>();
    let Ok(snapshot) = state.login().snapshot().await else {
        return;
    };
    if snapshot.account.id != account_id || snapshot.account.password.is_none() {
        return;
    }
    let lms_related = campus_browser::is_lms_url(&login_url)
        || fallback_url
            .as_ref()
            .is_some_and(campus_browser::is_lms_url);
    let renewed = if lms_related {
        match renew_lms_session(&app, &state, None).await {
            Ok(()) => true,
            Err(_) => matches!(
                renew_main_session(&app, &state, None, false, false).await,
                Ok(SessionRefresh::Refreshed)
            ),
        }
    } else {
        matches!(
            renew_main_session(&app, &state, None, false, false).await,
            Ok(SessionRefresh::Refreshed)
        )
    };
    if !renewed {
        return;
    }
    let Ok(fresh) = state.login().snapshot().await else {
        return;
    };
    if fresh.account.id != account_id || fresh.account.mode != mode {
        return;
    }
    let base = fresh.account.cookies.clone();
    let extras = browser_extra_cookies(&fresh.account);
    // For CAS `/cas/login?service=...`, reloading the CAS URL with a fresh TGC
    // lets CAS issue a new ticket immediately; for a bare WebVPN portal login,
    // return to the last content URL.
    let target = if login_url.host_str() == Some("webvpn.xjtu.edu.cn")
        && (login_url.path() == "/login" || login_url.path().starts_with("/users/sign_in"))
    {
        match fallback_url {
            Some(url) => url,
            None => return,
        }
    } else {
        login_url
    };
    let app_clone = app.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        campus_browser::reseed_and_navigate(&app_clone, &label, &base, &extras, target, mode)
    })
    .await;
}

/// Save the LMS login from the visible webview back into the account book
/// (encrypted at rest). Runs on a runtime worker: WebView2 cookie reads must
/// not happen on the UI thread.
async fn persist_webview_cookies(app: tauri::AppHandle, label: String) {
    let Some(window) = app.get_webview_window(&label) else {
        return;
    };
    let Ok(cookies) = window.cookies() else {
        return;
    };
    if cookies.is_empty() {
        return;
    }
    let state = app.state::<AppState>();
    let ctx = state.login();
    let Ok(snapshot) = ctx.snapshot().await else {
        return;
    };
    if !label.starts_with(&campus_browser::account_window_prefix(&snapshot.account.id)) {
        return;
    }
    let Some(merged) = campus_browser::merge_webview_cookies(snapshot.lms_cookies(), &cookies)
    else {
        return;
    };
    let mut site = snapshot
        .account
        .sites
        .get("lms")
        .cloned()
        .unwrap_or_default();
    site.cookies = Some(merged);
    let _ = ctx
        .set_site(&snapshot.account.id, snapshot.generation, "lms", site, None)
        .await;
}

const REPLAY_REFRESH_MARGIN_SECS: i64 = 30 * 60;

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0)
}

/// Evaluate a JS expression in a campus page and decode its JSON result.
/// The result is used only in memory; replay URLs/tokens are never logged.
async fn eval_json(window: &WebviewWindow, script: &str) -> Option<serde_json::Value> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let tx = std::sync::Mutex::new(Some(tx));
    window
        .eval_with_callback(script.to_string(), move |result| {
            if let Some(tx) = tx.lock().ok().and_then(|mut guard| guard.take()) {
                let _ = tx.send(result);
            }
        })
        .ok()?;
    let result = tokio::time::timeout(std::time::Duration::from_secs(5), rx)
        .await
        .ok()?
        .ok()?;
    serde_json::from_str(&result).ok()
}

fn carry_query_param(from: &Url, to: &mut Url, key: &str) {
    if to.query_pairs().any(|(existing, _)| existing == key) {
        return;
    }
    if let Some((_, value)) = from.query_pairs().find(|(existing, _)| existing == key) {
        to.query_pairs_mut().append_pair(key, value.as_ref());
    }
}

/// Renew an RMS replay before its 24-hour embed token (and the RMS session
/// exchanged from it) expires. Rust fetches a fresh LMS `player-url` and swaps
/// it into the open top-level player or LMS iframe, so the page reloads its
/// videos with fresh credentials instead of showing `加载失败`.
struct ReplayTarget<'a> {
    url: &'a Url,
    info: campus_browser::ReplayTokenInfo,
    frame: Option<&'a str>,
    force: bool,
}

async fn refresh_replay(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    window: &WebviewWindow,
    page: &serde_json::Value,
    account: &crate::identity::accounts::Account,
    target: ReplayTarget<'_>,
) {
    let ReplayTarget {
        url: old_url,
        info,
        frame,
        force,
    } = target;
    let now = unix_now();
    if !force && info.expires_at.saturating_sub(now) > REPLAY_REFRESH_MARGIN_SECS {
        return;
    }
    // A keep-alive tick already installed a refresh that is still waiting for
    // a safe moment; do not fetch yet another player URL.
    let pending = !force
        && page["alive"].as_bool().unwrap_or(false)
        && page["scheduled"]
            .as_str()
            .and_then(|value| Url::parse(value).ok())
            .and_then(|url| campus_browser::replay_token_info(&url))
            .is_some_and(|scheduled| {
                scheduled.expires_at > now + 300
                    && (info.activity.is_none() || scheduled.activity == info.activity)
            });
    if pending {
        return;
    }
    let Some(activity) = info.activity else {
        return;
    };
    let revision = state.login().revision("lms");
    let fresh = match run_lms_read_with_renew(app, state, Some(&account.id), |client| async move {
        client.open_replay(activity).await
    })
    .await
    {
        Ok(url) => url,
        Err(_) => return,
    };
    // If that request had to renew the LMS session, push the new cookies into
    // the open window so the refreshed page uses them too.
    if state.login().revision("lms") != revision {
        if let Ok(snapshot) = state.login().snapshot().await {
            if snapshot.account.id == account.id && snapshot.account.mode == account.mode {
                let base = snapshot.account.cookies.clone();
                let extras = browser_extra_cookies(&snapshot.account);
                let account_id = snapshot.account.id.clone();
                let app_clone = app.clone();
                let _ = tauri::async_runtime::spawn_blocking(move || {
                    campus_browser::sync_account_cookies(&app_clone, &account_id, &base, &extras);
                })
                .await;
            }
        }
    }
    let old_logical = campus_browser::logical_campus_url(old_url);
    let mut fresh_logical = fresh;
    // The LMS iframe includes `lang`; keep it so the refreshed page renders
    // with the same language. A `started_at` already present is carried too;
    // the top-level player instead reads the live time in the script. Admin
    // viewers also pass `always_by_admin_role`.
    carry_query_param(&old_logical, &mut fresh_logical, "lang");
    carry_query_param(&old_logical, &mut fresh_logical, "started_at");
    carry_query_param(&old_logical, &mut fresh_logical, "always_by_admin_role");
    let Some(fresh_info) = campus_browser::replay_token_info(&fresh_logical) else {
        return;
    };
    // Guard against a same-second request returning the token that is about
    // to expire (or one that is not newer).
    if fresh_info.expires_at <= info.expires_at + 60 {
        return;
    }
    // Keep the working route of the current page: an LMS iframe (or a replay
    // window) that was loaded directly must stay direct, while a WebVPN page
    // must keep its WebVPN wrapper (the LMS parent checks the iframe origin).
    let fresh_wire = if old_url.host_str() == Some("webvpn.xjtu.edu.cn") {
        match network::browser_address(&fresh_logical, network::AccessMode::Webvpn) {
            Ok(mapped) => mapped,
            Err(_) => return,
        }
    } else {
        fresh_logical
    };
    let observed = page["href"].as_str().unwrap_or_default();
    if observed.is_empty() {
        return;
    }
    let config = serde_json::json!({
        "observed": observed,
        "fresh": fresh_wire.as_str(),
        "expiresAt": info.expires_at,
        "frame": frame,
        "force": force,
    });
    if let Some(script) = campus_browser::replay_refresh_script(&config) {
        let _ = window.eval(script);
    }
}

/// Rust-side keep-alive: probe the saved LMS cookies on every tick even when
/// the window is showing the RMS player (another origin), then renew and push
/// the fresh cookies into the open window if the session has expired. It also
/// keeps an open replay alive by replacing its 24-hour RMS embed URL before it
/// expires, both for a top-level player and for the LMS lesson iframe.
async fn keep_lms_alive(app: tauri::AppHandle, label: String) {
    let Some(window) = app.get_webview_window(&label) else {
        return;
    };
    let Ok(url) = window.url() else {
        return;
    };
    if !campus_browser::is_lms_url(&url) || campus_browser::is_login_page(&url) {
        return;
    }
    let state = app.state::<AppState>();
    let Ok(snapshot) = state.login().snapshot().await else {
        return;
    };
    if !label.starts_with(&campus_browser::account_window_prefix(&snapshot.account.id)) {
        return;
    }
    let alive = snapshot.lms_cookies().is_some()
        && crate::school::lms::Client::session_alive(&snapshot.account).await;
    if !alive && snapshot.account.password.is_some() {
        if renew_lms_session(&app, &state, None).await.is_err() {
            return;
        }
        let Ok(fresh) = state.login().snapshot().await else {
            return;
        };
        if fresh.account.id != snapshot.account.id || fresh.account.mode != snapshot.account.mode {
            return;
        }
        let base = fresh.account.cookies.clone();
        let extras = browser_extra_cookies(&fresh.account);
        let account_id = fresh.account.id.clone();
        let app_clone = app.clone();
        let _ = tauri::async_runtime::spawn_blocking(move || {
            campus_browser::sync_account_cookies(&app_clone, &account_id, &base, &extras);
        })
        .await;
    }
    // Inspect the page for an RMS player (top-level or LMS iframe) and its
    // token expiry. Ordinary LMS pages simply have no replay URL to renew.
    let Some(page) = eval_json(&window, campus_browser::REPLAY_PAGE_STATE_SCRIPT).await else {
        return;
    };
    let Some(href) = page["href"].as_str() else {
        return;
    };
    let Ok(page_url) = Url::parse(href) else {
        return;
    };
    if !campus_browser::is_lms_url(&page_url) || campus_browser::is_login_page(&page_url) {
        return;
    }
    let Ok(current) = state.login().snapshot().await else {
        return;
    };
    if current.account.id != snapshot.account.id || current.account.mode != snapshot.account.mode {
        return;
    }
    let account = current.account;
    if let Some(info) = campus_browser::replay_token_info(&page_url) {
        refresh_replay(
            &app,
            &state,
            &window,
            &page,
            &account,
            ReplayTarget {
                url: &page_url,
                info,
                frame: None,
                force: page["failed"].as_bool().unwrap_or(false),
            },
        )
        .await;
        return;
    }
    if let Some(frames) = page["frames"].as_array() {
        for frame in frames {
            let Some(src) = frame["src"].as_str() else {
                continue;
            };
            let href = frame["href"].as_str().unwrap_or(src);
            let Ok(frame_url) = Url::parse(href) else {
                continue;
            };
            let Some(info) = campus_browser::replay_token_info(&frame_url) else {
                continue;
            };
            let failed = page["failedFrames"]
                .as_array()
                .map(|frames| frames.iter().any(|value| value.as_str() == Some(src)))
                .unwrap_or(false);
            refresh_replay(
                &app,
                &state,
                &window,
                &page,
                &account,
                ReplayTarget {
                    url: &frame_url,
                    info,
                    frame: Some(src),
                    force: failed,
                },
            )
            .await;
            break;
        }
    }
}

fn show_login_fill_notice(app: &tauri::AppHandle, message: &str) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
    app.dialog()
        .message(message)
        .title("一键填入账号密码")
        .kind(MessageDialogKind::Info)
        .show(|_| {});
}

/// Read the saved account credentials through the ONE login context and fill
/// the school login form on explicit user action. Never logs, never submits.
async fn fill_login_form(app: tauri::AppHandle, window: WebviewWindow) {
    let Ok(url) = window.url() else {
        return;
    };
    if !campus_browser::fillable_login_page(&url) {
        show_login_fill_notice(
            &app,
            "当前页面不是学校登录页，请先打开思源学堂登录页再使用。",
        );
        return;
    }
    let state = app.state::<AppState>();
    let Ok(credentials) = state.login().credentials().await else {
        return;
    };
    if !window
        .label()
        .starts_with(&campus_browser::account_window_prefix(
            &credentials.account_id,
        ))
    {
        return;
    }
    let Some(password) = credentials.password.as_deref() else {
        show_login_fill_notice(
            &app,
            "此账号没有保存密码。请先在账号页用密码登录并勾选「记住密码」，再使用一键填入。",
        );
        return;
    };
    if let Some(script) =
        campus_browser::login_fill_script(&credentials.username, password.as_str())
    {
        let _ = window.eval(script);
    }
}

/// Menu action: fill the focused campus login page with the saved account
/// credentials. Only the active account's own campus window is eligible.
pub(crate) fn fill_focused_login(app: &tauri::AppHandle) {
    let Some(window) = campus_browser::focused_window(app) else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        fill_login_form(app, window).await;
    });
}

/// Opens a school URL in the native campus window with the active account.
pub(crate) async fn open_campus_url(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    url: url::Url,
) -> Result<(), String> {
    let mut snapshot = state
        .login()
        .snapshot()
        .await
        .map_err(|_| "请先添加并登录校园账号".to_string())?;
    // Background LMS queries use Login Core and do not populate `sites["lms"]`.
    // Probe the saved LMS jar before opening an LMS/replay page: a missing or
    // expired session is renewed before the window loads, so the user does not
    // have to see the login page first (and a cookie jar refreshed by the
    // browser itself is kept). Without a saved password we still open the
    // window with whatever cookies exist.
    if campus_browser::is_lms_url(&url) && snapshot.account.password.is_some() {
        let alive = snapshot.lms_cookies().is_some()
            && crate::school::lms::Client::session_alive(&snapshot.account).await;
        if !alive && renew_lms_session(app, state, None).await.is_ok() {
            if let Ok(fresh) = state.login().snapshot().await {
                if fresh.account.id == snapshot.account.id {
                    snapshot = fresh;
                }
            }
        }
    }
    let account = snapshot.account;
    let extra_cookies = browser_extra_cookies(&account);
    let recover_account_id = account.id.clone();
    let recover_mode = account.mode;
    let on_login_page: campus_browser::RecoveryHandler =
        Arc::new(move |app, label, login_url, fallback_url| {
            let account_id = recover_account_id.clone();
            tauri::async_runtime::spawn(async move {
                recover_campus_window(
                    app,
                    label,
                    account_id,
                    recover_mode,
                    login_url,
                    fallback_url,
                )
                .await;
            });
        });
    let session = campus_browser::Session {
        account_id: account.id.clone(),
        generation: snapshot.generation,
        display_name: account
            .name
            .clone()
            .unwrap_or_else(|| account.username.clone()),
        mode: account.mode,
        cookies: account.cookies.clone(),
        extra_cookies,
        on_login_page: Some(on_login_page),
        on_content_page: Some(Arc::new(|app, label| {
            tauri::async_runtime::spawn(async move {
                persist_webview_cookies(app, label).await;
            });
        })),
        on_keep_alive: Some(Arc::new(|app, label| {
            tauri::async_runtime::spawn(async move {
                keep_lms_alive(app, label).await;
            });
        })),
    };
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        campus_browser::open(&app, session, url).map(|_| ())
    })
    .await
    .map_err(|_| "校园窗口初始化失败")?
}
