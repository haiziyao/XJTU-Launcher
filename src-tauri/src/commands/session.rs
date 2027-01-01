//! Tauri commands for the session domain.
//!
//! Every renewal funnels through the shared [`LoginContext`](crate::context).
//! Credentials are read from the in-memory book, network logins run outside the
//! context write lock, and the refreshed session is written back through
//! `set_site`/`patch_account` with the generation captured before the login.
//! Read paths that discover an expired service session call [`renew`], which
//! holds a per-service flight so concurrent retries only log in once.

use super::accounts::account_changed;
use crate::*;
use serde::Serialize;
use tauri::WebviewWindow;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NetworkCheck {
    /// campus | vpn | manual | neutral
    pub(crate) tone: &'static str,
    pub(crate) message: String,
    /// Whether the account holds a direct CAS session for card/fitness.
    pub(crate) direct_session: bool,
}

pub(crate) enum SessionRefresh {
    Refreshed,
    NeedsManual,
}

/// A campus service with its own saved session that may expire independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Service {
    Main,
    Direct,
    Profile,
    Lms,
    Fitness,
    Venue,
    Library,
    Textbook,
    Coupon,
    Portal,
    Gste,
}

impl Service {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Service::Main => "main",
            Service::Direct => "direct",
            Service::Profile => "profile",
            Service::Lms => "lms",
            Service::Fitness => "fitness",
            Service::Venue => "venue",
            Service::Library => "library",
            Service::Textbook => "textbook",
            Service::Coupon => "coupon",
            Service::Portal => "portal",
            Service::Gste => "gste",
        }
    }
}

/// Classify a read-path error as an expired or missing session for `service`.
///
/// Only the specific expiry/missing-session phrases are matched, so a network
/// failure or a changed response format never triggers a password login.
pub(crate) fn is_login_error(service: Service, error: &str) -> bool {
    match service {
        Service::Main => {
            error.contains("校园会话已失效")
                || error.contains("请假服务登录已失效")
                || error.contains("教务登录态已失效")
                || error.contains("教务返回了登录页")
                || error.contains("研究生系统登录态已失效")
                || error.contains("考勤系统拒绝了请求")
        }
        Service::Direct => {
            error.contains("校园卡登录态已失效")
                || error.contains("校园卡登录已失效")
                || error.contains("校园卡登录未返回访问令牌")
                || error.contains("请先完成校园卡登录")
                || error.contains("请先完成直连登录")
                || error.contains("直连登录已失效")
        }
        Service::Profile => {
            error.contains("学籍登录已失效") || error.contains("请先完成学籍档案登录")
        }
        Service::Lms => error == school::lms::LOGIN_EXPIRED || error == school::lms::LOGIN_REQUIRED,
        Service::Fitness => error == school::sports::IDLE || error.contains("体测登录态已失效"),
        Service::Venue => error.contains("场馆登录") || error.contains("请先完成场馆系统登录"),
        Service::Library => school::library_booking::session_error(error),
        Service::Textbook => error.contains("教材中心登录"),
        Service::Coupon => {
            error == school::coupon::LOGIN_REQUIRED || error == school::coupon::LOGIN_EXPIRED
        }
        Service::Portal => {
            error == school::inbox::IDLE
                || error.contains("门户登录态")
                || error.contains("请先完成一网通办")
        }
        Service::Gste => {
            error == school::gste::LOGIN_EXPIRED || error.contains("研究生评教登录已失效")
        }
    }
}

/// Renew one service session.
///
/// `seen` is `ctx.revision(service.key())` captured before the failed request.
/// If another request already refreshed the service while this one waited for
/// the flight lock, the revision moved and this call returns without logging in
/// again.
pub(crate) async fn renew(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    service: Service,
    seen: Option<u64>,
) -> Result<(), String> {
    match service {
        Service::Main => match renew_main_session(app, state, seen, false, false).await? {
            SessionRefresh::Refreshed => Ok(()),
            // An unattended renewal cannot answer a captcha or MFA step; the
            // caller reports the original expired-session error.
            SessionRefresh::NeedsManual => Err("校园会话需要手动重新登录".into()),
        },
        Service::Direct => renew_direct_session(app, state, seen, true).await,
        Service::Profile => renew_profile_session(app, state, seen).await,
        Service::Lms => renew_lms_session(app, state, seen).await,
        Service::Fitness => renew_fitness_session(app, state, seen).await,
        Service::Venue => renew_venue_session(app, state, seen).await,
        Service::Library => renew_library_session(app, state, seen).await,
        Service::Textbook => renew_textbook_session(app, state, seen).await,
        Service::Coupon => renew_coupon_session(app, state, seen).await,
        Service::Portal => renew_portal_session(app, state, seen).await,
        Service::Gste => renew_gste_session(app, state, seen).await,
    }
}

/// True when another caller refreshed `service` while this one waited.
fn already_renewed(
    ctx: &crate::context::LoginContext,
    service: &'static str,
    seen: Option<u64>,
) -> bool {
    seen.is_some_and(|revision| ctx.revision(service) != revision)
}

/// Re-run the saved account's login with its stored password and replace the
/// main campus session. Used by the sidebar self-check and when a service
/// reports the saved session has expired; the password never leaves this
/// process.
///
/// The context account is the merge base: a CAS login carries no per-service
/// sessions and may omit the saved password and direct session, so the stored
/// ones are preserved. `upsert` also bumps the context generation, invalidating
/// in-flight requests that still hold the previous account snapshot.
pub(crate) async fn renew_main_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
    close_windows: bool,
    announce: bool,
) -> Result<SessionRefresh, String> {
    let ctx = state.login();
    let _flight = ctx.flight("main").await;
    if already_renewed(ctx, "main", seen) {
        return Ok(SessionRefresh::Refreshed);
    }
    let creds = ctx.credentials().await?;
    let password = creds.password.as_ref().ok_or("此账号未保存密码")?;
    let mut login =
        auth::Login::begin(creds.degree.clone(), crate::state::device_name(app).await?).await?;
    login
        .act(auth::Action::Credentials {
            username: creds.username.clone(),
            password: password.as_str().to_owned(),
            remember_password: true,
            captcha: String::new(),
            // An unattended renewal must not change the device-trust choice.
            trust_device: false,
        })
        .await?;
    // The campus CAS can return an intermediate confirmation page with no input;
    // submitting "continue" is what the login dialog's second click does.
    for _ in 0..2 {
        if login.completed.is_some() {
            break;
        }
        let view = login.view();
        if view.phase != auth::Phase::Credentials || !view.can_continue {
            break;
        }
        login
            .act(auth::Action::Continue {
                captcha: String::new(),
            })
            .await?;
    }
    let Some(account) = login.completed.take() else {
        // A captcha, MFA or identity step still needs the login dialog.
        return Ok(SessionRefresh::NeedsManual);
    };
    // The account may have been removed or switched while the login ran.
    if ctx.generation() != creds.generation {
        return Ok(SessionRefresh::NeedsManual);
    }
    ctx.renew_account(creds.generation, account).await?;
    ctx.note_refresh("main");
    if close_windows {
        campus_browser::close_all(app)?;
    } else if let Ok(snapshot) = ctx.snapshot().await {
        let extras = super::network::browser_extra_cookies(&snapshot.account);
        let app_clone = app.clone();
        let account_id = snapshot.account.id.clone();
        let base = snapshot.account.cookies.clone();
        let _ = tauri::async_runtime::spawn_blocking(move || {
            campus_browser::sync_account_cookies(&app_clone, &account_id, &base, &extras);
        })
        .await;
    }
    if announce {
        account_changed(app, "校园会话已刷新");
    }
    Ok(SessionRefresh::Refreshed)
}

/// Re-run the saved account's login with its stored password. Kept for the
/// sidebar self-check, which treats a captcha/MFA step as "needs manual".
/// Keeps existing campus windows open and syncs the refreshed cookies into them
/// so active video playback is not interrupted.
pub(crate) async fn refresh_saved_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
) -> Result<SessionRefresh, String> {
    renew_main_session(app, state, None, false, true).await
}

/// Signs in to a service in the account's current mode. In WebVPN mode the
/// portal session can expire on its own while each service cookie still looks
/// present; when the login bounces to the portal page, sign in to WebVPN again
/// and retry once. The refreshed portal jar is returned so the caller can keep
/// `account.cookies` current for the other services that share it.
async fn service_login_renewing_portal(
    service: &str,
    mode: network::AccessMode,
    portal: &str,
    username: &str,
    password: &str,
    visitor: &str,
) -> Result<(network::Transport, network::Page, Option<String>), String> {
    let seed = (mode == network::AccessMode::Webvpn).then_some(portal);
    let first = auth::service_login_landing(service, mode, seed, username, password, visitor).await;
    match first {
        Err(error) if error == auth::PORTAL_EXPIRED => {}
        other => {
            let (transport, page) = other?;
            return Ok((transport, page, None));
        }
    }
    let portal = auth::portal_login(username, password, visitor).await?;
    let (transport, page) =
        auth::service_login_landing(service, mode, Some(&portal), username, password, visitor)
            .await?;
    Ok((transport, page, Some(portal)))
}

/// One 网通办 keeps its own id token. Log in with the saved password, read the
/// JWT from the CAS ticket, and store only the token under `sites.portal`.
pub(crate) async fn renew_portal_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
) -> Result<(), String> {
    let ctx = state.login();
    let _flight = ctx.flight("portal").await;
    if already_renewed(ctx, "portal", seen) {
        return Ok(());
    }
    let creds = ctx.credentials().await?;
    let password = creds
        .password
        .as_ref()
        .ok_or("此账号未保存密码，无法自动登录一网通办")?;
    let visitor = device_visitor(app, &creds.username).await?;
    let seed = (creds.mode == network::AccessMode::Webvpn).then_some(creds.cookies.as_str());
    let (_, page) = auth::service_login_landing(
        auth::YWTB,
        creds.mode,
        seed,
        &creds.username,
        password.as_str(),
        &visitor,
    )
    .await?;
    let token =
        crate::school::inbox::token_from_ticket(&page.url).ok_or("一网通办登录未返回令牌")?;
    ctx.set_site(
        &creds.account_id,
        creds.generation,
        "portal",
        accounts::SiteSession {
            cookies: None,
            token: Some(token),
            system_type: Some("ywtb".into()),
        },
        None,
    )
    .await
}

#[tauri::command]
pub(crate) async fn refresh_portal_session(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    main_only(&window)?;
    renew_portal_session(&app, &state, None).await?;
    Ok(true)
}

/// Refresh the textbook (超星) session with the account's CAS cookie.
pub(crate) async fn renew_textbook_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
) -> Result<(), String> {
    let ctx = state.login();
    let _flight = ctx.flight("textbook").await;
    if already_renewed(ctx, "textbook", seen) {
        return Ok(());
    }
    let creds = ctx.credentials().await?;
    let Some(mut account) = ctx.account(&creds.account_id).await else {
        return Err("校园账号不存在".into());
    };
    let mut generation = creds.generation;
    let visitor = device_visitor(app, &creds.username).await?;
    let session = match crate::school::textbook::login(&account, &visitor).await {
        Ok(session) => session,
        Err(error) if error.contains("重新登录") || error.contains("会话同步") => {
            match renew_main_session(app, state, None, false, false).await? {
                SessionRefresh::Refreshed => {
                    let snapshot = ctx.snapshot().await?;
                    if snapshot.account.id != creds.account_id {
                        return Err("账号已切换，请重新打开".into());
                    }
                    account = snapshot.account;
                    generation = snapshot.generation;
                    crate::school::textbook::login(&account, &visitor).await?
                }
                SessionRefresh::NeedsManual => return Err(error),
            }
        }
        Err(error) => return Err(error),
    };
    ctx.set_site(&creds.account_id, generation, "textbook", session, None)
        .await
}

#[tauri::command]
pub(crate) async fn refresh_textbook_session(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    main_only(&window)?;
    renew_textbook_session(&app, &state, None).await?;
    Ok(true)
}

/// Refresh the 加餐券 (egc) session with the account's CAS cookie.
pub(crate) async fn renew_coupon_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
) -> Result<(), String> {
    let ctx = state.login();
    let _flight = ctx.flight("coupon").await;
    if already_renewed(ctx, "coupon", seen) {
        return Ok(());
    }
    let creds = ctx.credentials().await?;
    let Some(mut account) = ctx.account(&creds.account_id).await else {
        return Err("校园账号不存在".into());
    };
    let mut generation = creds.generation;
    let visitor = device_visitor(app, &creds.username).await?;
    let session = match crate::school::coupon::login(&account, &visitor).await {
        Ok(session) => session,
        Err(error) if error.contains("重新登录") => {
            match renew_main_session(app, state, None, false, false).await? {
                SessionRefresh::Refreshed => {
                    let snapshot = ctx.snapshot().await?;
                    if snapshot.account.id != creds.account_id {
                        return Err("账号已切换，请重新打开".into());
                    }
                    account = snapshot.account;
                    generation = snapshot.generation;
                    crate::school::coupon::login(&account, &visitor).await?
                }
                SessionRefresh::NeedsManual => return Err(error),
            }
        }
        Err(error) => return Err(error),
    };
    ctx.set_site(&creds.account_id, generation, "coupon", session, None)
        .await
}

#[tauri::command]
pub(crate) async fn refresh_coupon_session(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    main_only(&window)?;
    renew_coupon_session(&app, &state, None).await?;
    Ok(true)
}

/// Separate direct cookie jar for compatibility with LMS uploads and WebDAV.
pub(crate) async fn direct_lms_snapshot(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
) -> Result<String, String> {
    let ctx = state.login();
    let snapshot = ctx.snapshot().await?;
    let _flight = ctx.flight("lms-direct").await;
    ctx.ensure_current(&snapshot).await?;
    let account = &snapshot.account;
    let password = account
        .password
        .as_ref()
        .ok_or("此账号未保存密码，无法自动登录思源学堂")?;
    let (transport, _) = auth::service_login_landing(
        school::LMS_LOGIN,
        network::AccessMode::Direct,
        account.direct_cookies.as_deref(),
        &account.username,
        &password.0,
        &device_visitor(app, &account.username).await?,
    )
    .await?;
    ctx.ensure_current(&snapshot).await?;
    transport.snapshot()
}

/// Renew the LMS's own CAS cookie session with the saved password. The main
/// CAS session can still be valid when only the LMS one expired, so this is a
/// service login rather than a full account refresh.
pub(crate) async fn renew_lms_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
) -> Result<(), String> {
    let ctx = state.login();
    let _flight = ctx.flight("lms").await;
    if already_renewed(ctx, "lms", seen) {
        return Ok(());
    }
    let creds = ctx.credentials().await?;
    let password = creds
        .password
        .as_ref()
        .ok_or("此账号未保存密码，无法自动登录思源学堂")?;
    let visitor = device_visitor(app, &creds.username).await?;
    let (transport, _, refreshed) = service_login_renewing_portal(
        school::LMS_LOGIN,
        creds.mode,
        &creds.cookies,
        &creds.username,
        password.as_str(),
        &visitor,
    )
    .await?;
    let cookies = transport.snapshot()?;
    ctx.set_site(
        &creds.account_id,
        creds.generation,
        "lms",
        accounts::SiteSession {
            cookies: Some(cookies),
            token: None,
            system_type: None,
        },
        refreshed,
    )
    .await
}

#[tauri::command]
pub(crate) async fn refresh_lms_session(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    main_only(&window)?;
    renew_lms_session(&app, &state, None).await?;
    Ok(true)
}

/// Services such as the campus card refuse WebVPN sessions, so they get a CAS
/// session of their own. The app warms this up as soon as the account is ready;
/// the self-check and the first direct-only tool also call it as a fallback.
/// A captcha or phone step falls back to the "VPN 下不可用" label. `force`
/// bypasses the "already prepared" shortcut when a stored session has expired.
pub(crate) async fn renew_direct_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
    force: bool,
) -> Result<(), String> {
    let ctx = state.login();
    let _flight = ctx.flight("direct").await;
    if already_renewed(ctx, "direct", seen) {
        return Ok(());
    }
    let creds = ctx.credentials().await?;
    // Another call may have finished the same warm-up while this one waited.
    if !force && creds.direct_cookies.is_some() {
        return Ok(());
    }
    let password = creds
        .password
        .as_ref()
        .ok_or("此账号未保存密码，无法自动直连")?;
    let visitor = device_visitor(app, &creds.username).await?;
    let cookies = auth::direct_login(
        school::CARD_LOGIN,
        &creds.username,
        password.as_str(),
        &visitor,
    )
    .await?;
    ctx.patch_account(&creds.account_id, Some(creds.generation), |account| {
        account.direct_cookies = Some(cookies);
        Ok(())
    })
    .await?;
    ctx.note_refresh("direct");
    Ok(())
}

#[tauri::command]
pub(crate) async fn refresh_direct_session(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    force: bool,
) -> Result<bool, String> {
    main_only(&window)?;
    renew_direct_session(&app, &state, None, force).await?;
    Ok(true)
}

/// The fitness platform keeps its own H5 session, which the shared direct jar
/// cannot satisfy on its own. Log in through CAS, capture the launch tokens
/// from the callback fragment and exchange them for the legacy PHP session.
pub(crate) async fn renew_fitness_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
) -> Result<(), String> {
    let ctx = state.login();
    let _flight = ctx.flight("fitness").await;
    if already_renewed(ctx, "fitness", seen) {
        return Ok(());
    }
    let creds = ctx.credentials().await?;
    let password = creds
        .password
        .as_ref()
        .ok_or("此账号未保存密码，无法自动登录体测系统")?;
    let visitor = device_visitor(app, &creds.username).await?;
    let (transport, mut page) = auth::direct_login_landing(
        school::FITNESS_LOGIN,
        &creds.username,
        password.as_str(),
        &visitor,
    )
    .await?;
    // The callback carries the launch tokens in its URL fragment. If the first
    // pass stopped on an intermediate page, ask again now that CAS cookies are
    // in the jar.
    let mut launch = school::sports::Launch::parse(&page.url).ok();
    if launch.is_none() {
        let service = url::Url::parse(school::FITNESS_LOGIN).map_err(|_| "体测登录地址无效")?;
        page = transport
            .page(&service, network::AccessMode::Direct, "undergraduate")
            .await?;
        launch = school::sports::Launch::parse(&page.url).ok();
    }
    let launch = launch.ok_or_else(|| {
        format!(
            "体测系统未返回登录参数（停留在 {}），请稍后重试",
            page.url.host_str().unwrap_or("未知页面")
        )
    })?;
    school::sports::check_login(&transport.client, &launch).await?;
    let cookies = transport.snapshot()?;
    ctx.set_site(
        &creds.account_id,
        creds.generation,
        "fitness",
        accounts::SiteSession {
            cookies: Some(cookies),
            token: Some(launch.encode()),
            system_type: None,
        },
        None,
    )
    .await
}

#[tauri::command]
pub(crate) async fn refresh_fitness_session(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    main_only(&window)?;
    renew_fitness_session(&app, &state, None).await?;
    Ok(true)
}

/// The profile system keeps its own OAuth login and JWT, so it cannot reuse the
/// card session. A captcha or phone step reports an error instead of guessing.
pub(crate) async fn renew_profile_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
) -> Result<(), String> {
    let ctx = state.login();
    let _flight = ctx.flight("profile").await;
    if already_renewed(ctx, "profile", seen) {
        return Ok(());
    }
    let creds = ctx.credentials().await?;
    let password = creds
        .password
        .as_ref()
        .ok_or("此账号未保存密码，无法自动登录学籍档案")?;
    let visitor = device_visitor(app, &creds.username).await?;
    let (cookies, token, system_type) =
        auth::hello_login(&creds.username, password.as_str(), &visitor).await?;
    ctx.set_site(
        &creds.account_id,
        creds.generation,
        "profile",
        accounts::SiteSession {
            cookies: Some(cookies),
            token: Some(token),
            system_type: Some(system_type),
        },
        None,
    )
    .await
}

/// Unix seconds from a JWT `exp` claim, without verifying the signature.
pub(crate) fn jwt_exp(token: &str) -> Option<i64> {
    let payload = token.split('.').nth(1)?;
    use base64::Engine;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    value.get("exp").and_then(serde_json::Value::as_i64)
}

/// Treats a token as stale shortly before its actual `exp` so a slow request
/// cannot cross the boundary mid-flight.
pub(crate) fn jwt_expired(token: &str) -> bool {
    const MARGIN_SECS: i64 = 120;
    let Some(exp) = jwt_exp(token) else {
        return false;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    exp - MARGIN_SECS <= now
}

/// A 学籍档案 credential that is present and not about to expire.
///
/// Consumers must go through this instead of reading `sites["profile"].token`
/// directly: the stored JWT expires after a few hours, and treating presence as
/// validity is how the community login sent an expired token to ApiHub.
pub(crate) struct ProfileCredential {
    pub(crate) account_id: String,
    pub(crate) generation: u64,
    pub(crate) student_no: String,
    pub(crate) token: String,
}

pub(crate) async fn profile_credential(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
) -> Result<ProfileCredential, String> {
    let mut snapshot = state
        .login()
        .snapshot()
        .await
        .map_err(|_| "请先添加并登录校园账号".to_string())?;
    let stale = snapshot
        .account
        .sites
        .get("profile")
        .and_then(|site| site.token.as_deref())
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .is_none_or(jwt_expired);
    if stale {
        renew_profile_session(app, state, None).await?;
        snapshot = state
            .login()
            .snapshot()
            .await
            .map_err(|_| "请先添加并登录校园账号".to_string())?;
    }
    let token = snapshot
        .account
        .sites
        .get("profile")
        .and_then(|site| site.token.as_deref())
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .ok_or("当前校园账号没有学籍 token，请先打开学籍档案")?
        .to_string();
    if jwt_expired(&token) {
        return Err("学籍凭证已过期，自动续期后仍不可用，请先在账号设置重新登录校园账号".into());
    }
    let student_no = snapshot
        .account
        .student_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or("当前校园账号缺少学号，请重新登录校园账号")?
        .to_string();
    Ok(ProfileCredential {
        account_id: snapshot.account.id,
        generation: snapshot.generation,
        student_no,
        token,
    })
}

#[tauri::command]
pub(crate) async fn refresh_profile_session(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    main_only(&window)?;
    renew_profile_session(&app, &state, None).await?;
    Ok(true)
}

/// The library seat system is plain HTTP on the campus network; WebVPN reaches
/// it through the port-aware `http-8086` mapping, so both modes can log in.
pub(crate) async fn renew_library_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
) -> Result<(), String> {
    let ctx = state.login();
    let _flight = ctx.flight("library").await;
    if already_renewed(ctx, "library", seen) {
        return Ok(());
    }
    let creds = ctx.credentials().await?;
    let password = creds
        .password
        .as_ref()
        .ok_or("此账号未保存密码，无法自动登录图书馆")?;
    let visitor = device_visitor(app, &creds.username).await?;
    let seed = (creds.mode == network::AccessMode::Webvpn).then_some(creds.cookies.as_str());
    let cookies = auth::service_login(
        school::LIBRARY_LOGIN,
        creds.mode,
        seed,
        &creds.username,
        password.as_str(),
        &visitor,
    )
    .await?;
    ctx.set_site(
        &creds.account_id,
        creds.generation,
        "library",
        accounts::SiteSession {
            cookies: Some(cookies),
            token: None,
            system_type: None,
        },
        None,
    )
    .await
}

#[tauri::command]
pub(crate) async fn refresh_library_session(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    main_only(&window)?;
    renew_library_session(&app, &state, None).await?;
    Ok(true)
}

/// The venue system is public plain HTTP with its own OAuth login. Off campus
/// it is reached through the WebVPN `http-8080` mapping, so the account's mode
/// decides both the login and the query addressing.
pub(crate) async fn renew_venue_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
) -> Result<(), String> {
    let ctx = state.login();
    let _flight = ctx.flight("venue").await;
    if already_renewed(ctx, "venue", seen) {
        return Ok(());
    }
    let creds = ctx.credentials().await?;
    let password = creds
        .password
        .as_ref()
        .ok_or("此账号未保存密码，无法自动登录场馆系统")?;
    let visitor = device_visitor(app, &creds.username).await?;
    let (transport, mut page, refreshed) = service_login_renewing_portal(
        school::VENUE_LOGIN,
        creds.mode,
        &creds.cookies,
        &creds.username,
        password.as_str(),
        &visitor,
    )
    .await?;
    // The OAuth first pass sometimes stops on the org.xjtu.edu.cn intermediate
    // page before the venue issues its own session. Now that the CAS cookies
    // are in this jar, asking once more usually lands on the venue.
    if page.url.host_str() != Some("202.117.17.144") {
        let service = url::Url::parse(school::VENUE_LOGIN).map_err(|_| "场馆登录地址无效")?;
        transport
            .page(&service, creds.mode, "undergraduate")
            .await?;
    }
    // Always load the home page: it is where the venue confirms the OAuth
    // result and fills `userno`. A venue cookie can come from the anonymous
    // landing page, so the cookie jar alone cannot tell a login from a bounce.
    let home = url::Url::parse(school::VENUE_HOME).map_err(|_| "场馆首页地址无效")?;
    page = transport.page(&home, creds.mode, "undergraduate").await?;
    if page.url.host_str() != Some("202.117.17.144") || !school::venue_index_logged_in(&page.html) {
        // Never save a jar that looks logged in but cannot query the venue;
        // the next page load would repeat the same silent failure.
        return Err(format!(
            "场馆系统未完成登录（停留在 {}），请稍后重试",
            page.url.host_str().unwrap_or("未知页面")
        ));
    }
    let cookies = transport.snapshot()?;
    ctx.set_site(
        &creds.account_id,
        creds.generation,
        "venue",
        accounts::SiteSession {
            cookies: Some(cookies),
            token: None,
            system_type: None,
        },
        refreshed,
    )
    .await
}

#[tauri::command]
pub(crate) async fn refresh_venue_session(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    main_only(&window)?;
    renew_venue_session(&app, &state, None).await?;
    Ok(true)
}

/// 研究生评教 keeps a CAS cookie jar of its own. Reuse the adapter's login so
/// the degree/password rules stay in one place, then store the jar under
/// `sites.gste`.
pub(crate) async fn renew_gste_session(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
) -> Result<(), String> {
    let ctx = state.login();
    let _flight = ctx.flight("gste").await;
    if already_renewed(ctx, "gste", seen) {
        return Ok(());
    }
    let creds = ctx.credentials().await?;
    let account = ctx
        .account(&creds.account_id)
        .await
        .ok_or("校园账号不存在")?;
    let visitor = device_visitor(app, &creds.username).await?;
    let cookies = school::gste::login(&account, &visitor).await?;
    ctx.set_site(
        &creds.account_id,
        creds.generation,
        "gste",
        accounts::SiteSession {
            cookies: Some(cookies),
            token: None,
            system_type: None,
        },
        None,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expired_profile_tokens_are_detected_without_verifying_the_signature() {
        use base64::Engine;
        let token = |exp: i64| {
            let payload = serde_json::to_vec(&serde_json::json!({ "exp": exp })).unwrap();
            format!(
                "x.{}.y",
                base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(payload)
            )
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        assert!(jwt_expired(&token(now - 60)));
        // The two-minute safety margin treats a nearly expired token as stale.
        assert!(jwt_expired(&token(now + 60)));
        assert!(!jwt_expired(&token(now + 3600)));
        assert!(!jwt_expired("not-a-jwt"));
        assert!(!jwt_expired("x.???.y"));
        assert_eq!(jwt_exp(&token(1_795_523_892)), Some(1_795_523_892));
    }

    #[test]
    fn service_keys_are_unique() {
        let services = [
            Service::Main,
            Service::Direct,
            Service::Profile,
            Service::Lms,
            Service::Fitness,
            Service::Venue,
            Service::Library,
            Service::Textbook,
            Service::Coupon,
            Service::Portal,
            Service::Gste,
        ];
        let mut keys: Vec<_> = services.iter().map(|service| service.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), services.len());
    }

    #[test]
    fn only_expired_sessions_trigger_renewal() {
        assert!(is_login_error(Service::Lms, school::lms::LOGIN_EXPIRED));
        assert!(is_login_error(
            Service::Fitness,
            "体测登录态已失效，请重新登录校园账号"
        ));
        assert!(is_login_error(Service::Venue, "场馆登录已失效，请重新登录"));
        assert!(is_login_error(
            Service::Library,
            school::library_booking::SESSION_EXPIRED
        ));
        assert!(is_login_error(
            Service::Textbook,
            "教材中心登录已失效，请重新登录"
        ));
        assert!(is_login_error(
            Service::Coupon,
            school::coupon::LOGIN_EXPIRED
        ));
        assert!(is_login_error(Service::Portal, school::inbox::IDLE));
        assert!(is_login_error(
            Service::Profile,
            "学籍登录已失效，请刷新学籍档案后重试"
        ));
        assert!(is_login_error(
            Service::Main,
            "校园会话已失效，请重新登录校园账号"
        ));
        assert!(is_login_error(
            Service::Main,
            "研究生系统登录态已失效，请在校园账号中重新登录后再试"
        ));
    }

    #[test]
    fn parse_and_network_errors_never_renew() {
        assert!(!is_login_error(Service::Coupon, "加餐券列表格式已变化"));
        assert!(!is_login_error(
            Service::Coupon,
            "加餐券请求被拒绝：活动已结束"
        ));
        assert!(!is_login_error(Service::Lms, "课程列表格式已变化"));
        assert!(!is_login_error(
            Service::Venue,
            "场馆系统未完成登录（停留在 202.117.17.144），请稍后重试"
        ));
        assert!(!is_login_error(
            Service::Main,
            "无法连接考勤服务，请检查网络"
        ));
        assert!(!is_login_error(Service::Library, "图书馆座位已满"));
    }
}
