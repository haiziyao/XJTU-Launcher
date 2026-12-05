//! Tauri commands for the school domain.

use super::session;
use super::workbench::{load_sync, run_workbench, sync_state_path};
use crate::*;
use sha2::Digest;
use std::path::PathBuf;
use tauri::{Emitter, WebviewWindow};

#[tauri::command]
pub(crate) fn school_catalog(window: WebviewWindow) -> Result<Vec<school::Feature>, String> {
    main_only(&window)?;
    Ok(school::catalog())
}

/// Feature ids predate the split into 畅行校园 / 预约中心 / 个人画像, so they
/// do not equal the plugin ids. Map each query to the plugin that owns its
/// page; otherwise disabling a campus plugin would not stop its background
/// queries.
fn plugin_for_feature(feature: &str) -> &'static str {
    match feature {
        "card" | "fitness" | "profile" => "cn.xjtu.campus-profile",
        "library" | "venues" => "cn.xjtu.campus-reservations",
        "timetable" => "cn.xjtu.timetable",
        "textbook" => "cn.xjtu.campus",
        "coupons" => "cn.xjtu.campus-profile",
        _ => "cn.xjtu.campus",
    }
}

pub(crate) fn require_school_feature(app: &tauri::AppHandle, feature: &str) -> Result<(), String> {
    if config::load(&config_path(app)?)?
        .disabled_plugins
        .contains(&plugin_for_feature(feature).to_string())
    {
        return Err("请先启用此校园插件".into());
    }
    Ok(())
}

pub(crate) async fn school_account(
    _app: &tauri::AppHandle,
    state: &AppState,
) -> Result<(accounts::Account, u64), String> {
    let snapshot = state.login().snapshot().await?;
    Ok((snapshot.account, snapshot.generation))
}

pub(crate) async fn save_school_session(
    _app: &tauri::AppHandle,
    state: &AppState,
    account_id: &str,
    generation: u64,
    cookies: String,
) -> Result<(), String> {
    state
        .login()
        .patch_account(account_id, Some(generation), |account| {
            account.cookies = cookies;
            Ok(())
        })
        .await
}

/// Attendance rows carry no course name. Fill it from the timetable this
/// account last synced, so the page never has to guess one in the frontend.
fn with_attendance_courses(
    app: &tauri::AppHandle,
    account_id: &str,
    mut data: serde_json::Value,
) -> serde_json::Value {
    let Some(value) = cache::read_for(app, account_id, "timetable") else {
        return data;
    };
    let Ok(timetable) = serde_json::from_value::<crate::campus::Timetable>(value) else {
        return data;
    };
    school::label_courses(&mut data, &timetable);
    data
}

/// Calendar images live in the runtime cache, keyed by their published URL.
/// They are never packaged with the app: the cache directory is per install
/// and can be deleted at any time.
const CALENDAR_IMAGE_MAX: u64 = 12 * 1024 * 1024;

fn calendar_image_path(app: &tauri::AppHandle, url: &url::Url) -> Result<PathBuf, String> {
    if !crate::network::campus_web_url(url) {
        return Err("校历图片地址无效".into());
    }
    let path = url.path().to_ascii_lowercase();
    let extension = if path.ends_with(".png") {
        "png"
    } else if path.ends_with(".jpg") || path.ends_with(".jpeg") {
        "jpg"
    } else {
        return Err("校历图片格式不支持".into());
    };
    let name = hex::encode(sha2::Sha256::digest(url.as_str().as_bytes()));
    Ok(crate::storage::path(app, "cache")?
        .join("calendar")
        .join(format!("{name}.{extension}")))
}

async fn fetch_calendar_image(url: &url::Url) -> Result<Vec<u8>, String> {
    let transport =
        crate::network::Transport::with_timeout(None, std::time::Duration::from_secs(20))?;
    let response = transport
        .client
        .get(url.clone())
        .send()
        .await
        .map_err(|_| "无法下载校历图片，请检查网络".to_string())?;
    if !response.status().is_success() {
        return Err(format!("校历图片返回 HTTP {}", response.status().as_u16()));
    }
    if response
        .content_length()
        .is_some_and(|size| size > CALENDAR_IMAGE_MAX)
    {
        return Err("校历图片超过大小限制".into());
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|_| "校历图片下载不完整".to_string())?;
    if bytes.len() as u64 > CALENDAR_IMAGE_MAX {
        return Err("校历图片超过大小限制".into());
    }
    Ok(bytes.to_vec())
}

fn write_calendar_image(path: &PathBuf, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| "无法创建校历缓存目录".to_string())?;
    }
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, bytes).map_err(|_| "无法写入校历缓存".to_string())?;
    std::fs::rename(&temp, path).map_err(|_| "无法保存校历缓存".to_string())
}

/// Copies the published calendar images into the local cache in the
/// background, so opening a year does not wait for the network. Best effort:
/// a failed download is retried when the page asks for that image.
fn prefetch_calendar_images(app: tauri::AppHandle, data: &serde_json::Value) {
    let urls: Vec<String> = data
        .get("rows")
        .and_then(serde_json::Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.get("url").and_then(serde_json::Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if urls.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        for raw in urls {
            let Ok(url) = url::Url::parse(&raw) else {
                continue;
            };
            let Ok(path) = calendar_image_path(&app, &url) else {
                continue;
            };
            if path.is_file() {
                continue;
            }
            if let Ok(bytes) = fetch_calendar_image(&url).await {
                let _ = write_calendar_image(&path, &bytes);
            }
        }
    });
}

/// A calendar image as a data URL. Reads the local copy when present and
/// downloads it once otherwise; the page never loads it from the network.
#[tauri::command]
pub(crate) async fn calendar_image(
    app: tauri::AppHandle,
    window: WebviewWindow,
    url: String,
) -> Result<String, String> {
    main_only(&window)?;
    let url = url::Url::parse(&url).map_err(|_| "校历图片地址无效".to_string())?;
    let path = calendar_image_path(&app, &url)?;
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(_) => {
            let bytes = fetch_calendar_image(&url).await?;
            write_calendar_image(&path, &bytes)?;
            bytes
        }
    };
    let mime = if path.extension().is_some_and(|ext| ext == "png") {
        "png"
    } else {
        "jpeg"
    };
    use base64::Engine;
    Ok(format!(
        "data:image/{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// Which service's saved session a read depends on. Public queries (`None`)
/// never trigger a login renewal.
fn service_for_query(query: &school::Query) -> Option<session::Service> {
    use school::Query as Q;
    use session::Service as S;
    Some(match query {
        Q::Card | Q::CardTransactions { .. } => S::Direct,
        Q::Profile => S::Profile,
        Q::Fitness
        | Q::FitnessScore { .. }
        | Q::FitnessPlan
        | Q::FitnessSlots { .. }
        | Q::FitnessTips { .. }
        | Q::FitnessItem { .. }
        | Q::RunRules
        | Q::RunTerms
        | Q::RunTerm { .. }
        | Q::RunRecent
        | Q::RunDetail { .. }
        | Q::SportsCourse
        | Q::SportsCourseHomework { .. } => S::Fitness,
        Q::LmsCourses
        | Q::LmsActivities { .. }
        | Q::LmsActivity { .. }
        | Q::LmsSubmissions { .. }
        | Q::LmsOverview
        | Q::LmsTodos => S::Lms,
        Q::LibraryAreas { .. }
        | Q::LibrarySeats { .. }
        | Q::LibraryReservations
        | Q::LibraryBookingSeats { .. } => S::Library,
        Q::VenueList | Q::VenueSlots { .. } | Q::VenueOrders => S::Venue,
        Q::TextbookSearch { .. } => S::Textbook,
        Q::Coupons | Q::CouponDetail { .. } => S::Coupon,
        Q::PortalTodos { .. } | Q::PortalMessages { .. } => S::Portal,
        Q::Gste => S::Gste,
        Q::Grades { .. }
        | Q::Exams { .. }
        | Q::Terms
        | Q::Evaluations { .. }
        | Q::RoomOptions
        | Q::Rooms { .. }
        | Q::Courses { .. }
        | Q::AttendanceStreams { .. }
        | Q::AttendanceRecords { .. }
        | Q::LeaveWindow
        | Q::LeaveFlowPreview { .. }
        | Q::Leaves { .. } => S::Main,
        Q::Calendar
        | Q::NoticeChannels
        | Q::Notices { .. }
        | Q::NoticeDetail { .. }
        | Q::LibraryFloors
        | Q::Faculty { .. }
        | Q::YellowPage
        | Q::Bus { .. } => return None,
    })
}

/// Shared by the school_query command and the Agent's campus tools.
pub(crate) async fn run_school_query(
    app: &tauri::AppHandle,
    query: school::Query,
    cache_key: Option<&str>,
    force: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, query.feature())?;
    query.validate()?;
    let calendar = matches!(query, school::Query::Calendar);
    let state = app.state::<AppState>();
    let _service_guard = state.school_lock.lock().await;
    if matches!(
        query,
        school::Query::Calendar
            | school::Query::LibraryFloors
            | school::Query::NoticeChannels
            | school::Query::Notices { .. }
            | school::Query::NoticeDetail { .. }
            | school::Query::Faculty { .. }
            | school::Query::YellowPage
            | school::Query::Bus { .. }
    ) {
        let scope = cache::active_scope(app);
        if !force {
            if let (Some(key), Some(ttl)) = (cache_key, query.cache_ttl()) {
                if let Some(data) =
                    cache::read_fresh(app, &scope, key, std::time::Duration::from_secs(ttl))
                {
                    if calendar {
                        prefetch_calendar_images(app.clone(), &data);
                    }
                    return Ok(data);
                }
            }
        }
        let data = school::query(None, query).await.map(|(data, _)| data)?;
        if let Some(key) = cache_key {
            // Public data still goes under the current account so reads line up.
            cache::write_for(app, &scope, key, &data);
        }
        if calendar {
            prefetch_calendar_images(app.clone(), &data);
        }
        return Ok(data);
    }
    let (mut account, mut generation) = school_account(app, &state).await?;
    let account_id = account.id.clone();
    let attendance = matches!(query, school::Query::AttendanceRecords { .. });
    let grades = matches!(query, school::Query::Grades { .. });
    if !force {
        if let (Some(key), Some(ttl)) = (cache_key, query.cache_ttl()) {
            if let Some(data) =
                cache::read_fresh(app, &account_id, key, std::time::Duration::from_secs(ttl))
            {
                return Ok(if attendance {
                    with_attendance_courses(app, &account_id, data)
                } else {
                    data
                });
            }
        }
    }
    let service = service_for_query(&query);
    // Capture the revision before the request: if another page refreshes the
    // same service while this request waits, renew() can skip a second login.
    let seen = service.map(|service| state.login().revision(service.key()));
    let mut outcome = school::query(Some(account.clone()), query.clone()).await;
    if let Some(service) = service {
        if outcome
            .as_ref()
            .err()
            .is_some_and(|error| session::is_login_error(service, error))
        {
            // Reads may renew once. Write paths never call this code.
            session::renew(app, &state, service, seen).await?;
            let next = state.login().snapshot().await?;
            if next.account.id != account_id {
                return Err("校园账号已切换，请重新查询".into());
            }
            account = next.account;
            generation = next.generation;
            outcome = school::query(Some(account.clone()), query.clone()).await;
        }
    }
    let (data, cookies) = outcome?;
    let mut data = if attendance {
        with_attendance_courses(app, &account_id, data)
    } else {
        data
    };
    if grades {
        // 未评教时教务可能缺行；移动教务里有分数就补进同一张表。失败保持原样。
        supplement_grades(app, &account, &mut data).await;
    }
    if let Some(cookies) = cookies {
        save_school_session(app, &state, &account_id, generation, cookies).await?;
    }
    if let Some(key) = cache_key {
        // Under the account this query ran for, even if the active one changed.
        cache::write_for(app, &account_id, key, &data);
    }
    Ok(data)
}

/// Homework submission is the one Agent write path. `confirm = false` only
/// previews; files are uploaded and the submission posted only when true.
pub(crate) async fn run_lms_homework(
    app: &tauri::AppHandle,
    request: school::lms::Homework,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    run_lms_homework_checked(app, request, confirm, None).await
}

/// True for the two ways the LMS can lack a usable session: the saved cookie
/// expired, or no LMS site session was saved at all.
pub(crate) fn is_lms_login_error(error: &str) -> bool {
    error == school::lms::LOGIN_EXPIRED || error == school::lms::LOGIN_REQUIRED
}

/// Whether a read that failed should renew its session and retry.
///
/// `retried` is true after the one automatic retry, so a second identical
/// failure is reported instead of starting another login. This is the boundary
/// shared by the LMS, GSTE and school query read paths.
pub(crate) fn should_renew_read(service: session::Service, retried: bool, error: &str) -> bool {
    !retried && session::is_login_error(service, error)
}

async fn renew_lms_for_read(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    seen: Option<u64>,
) -> Result<(), String> {
    session::renew_lms_session(app, state, seen)
        .await
        .map_err(|error| format!("思源学堂会话已失效且自动续期失败：{error}"))
}

fn lms_retry_failed(error: String) -> String {
    if is_lms_login_error(&error) {
        "思源学堂会话已失效且自动续期失败，请稍后重试或在账号设置重新登录校园账号".into()
    } else {
        error
    }
}

/// Run one LMS read with the saved session. A missing or expired LMS session is
/// renewed once and the operation retried once; a second login failure is
/// reported instead of renewed again.
///
/// Only reads and user-triggered downloads use this. Writes that may already
/// have reached the school must never be retried.
pub(crate) async fn run_lms_read_with_renew<T, F, Fut>(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    expected_account: Option<&str>,
    task: F,
) -> Result<T, String>
where
    F: Fn(school::lms::Client) -> Fut,
    Fut: std::future::Future<Output = Result<T, String>>,
{
    let service = session::Service::Lms;
    // Capture the revision before the request: if another page refreshes the
    // LMS session while this request waits, renew() can skip a second login.
    let seen = Some(state.login().revision(service.key()));
    let (account, _) = school_account(app, state).await?;
    if expected_account.is_some_and(|expected| account.id != expected) {
        return Err("校园账号已切换，请重新查询".into());
    }
    let client = match school::lms::Client::connect(&account) {
        Ok(client) => client,
        Err(error) if should_renew_read(service, false, &error) => {
            renew_lms_for_read(app, state, seen).await?;
            let (next, _) = school_account(app, state).await?;
            if expected_account.is_some_and(|expected| next.id != expected) {
                return Err("校园账号已切换，请重新查询".into());
            }
            school::lms::Client::connect(&next)?
        }
        Err(error) => return Err(error),
    };
    match task(client).await {
        Err(error) if should_renew_read(service, false, &error) => {
            renew_lms_for_read(app, state, seen).await?;
            let (next, _) = school_account(app, state).await?;
            if expected_account.is_some_and(|expected| next.id != expected) {
                return Err("校园账号已切换，请重新查询".into());
            }
            let client = school::lms::Client::connect(&next)?;
            // This is the one retry; a login failure here is final.
            task(client).await.map_err(lms_retry_failed)
        }
        other => other,
    }
}

pub(crate) async fn lms_homework_once(
    client: &school::lms::Client,
    request: &school::lms::Homework,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    if confirm {
        client.homework_submit(request).await
    } else {
        client.homework_preview(request).await
    }
}

/// `expected_account` guards file uploads resolved under one campus account:
/// if the active account changed in the meantime, the request is refused
/// instead of sending the previous account's files through the new session.
pub(crate) async fn run_lms_homework_checked(
    app: &tauri::AppHandle,
    request: school::lms::Homework,
    confirm: bool,
    expected_account: Option<&str>,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "lms")?;
    request.validate()?;
    let state = app.state::<AppState>();
    let _service_guard = state.school_lock.lock().await;
    let (mut account, _) = school_account(app, &state).await?;
    if expected_account.is_some_and(|expected| account.id != expected) {
        return Err("校园账号已切换，请重新选择文件".into());
    }
    let client = match school::lms::Client::connect(&account) {
        Ok(client) => client,
        Err(error) if is_lms_login_error(&error) => {
            session::renew_lms_session(app, &state, None).await?;
            let (next, _) = school_account(app, &state).await?;
            if expected_account.is_some_and(|expected| next.id != expected) {
                return Err("校园账号已切换，请重新选择文件".into());
            }
            account = next;
            school::lms::Client::connect(&account)?
        }
        Err(error) => return Err(error),
    };
    let mut data = match lms_homework_once(&client, &request, confirm).await {
        Err(error) if is_lms_login_error(&error) => {
            // Expiry is detected before any file is uploaded, so renewing and
            // running the preview/submit again cannot duplicate a submission.
            session::renew_lms_session(app, &state, None).await?;
            let (next, _) = school_account(app, &state).await?;
            if expected_account.is_some_and(|expected| next.id != expected) {
                return Err("校园账号已切换，请重新选择文件".into());
            }
            let client = school::lms::Client::connect(&next)?;
            account = next;
            lms_homework_once(&client, &request, confirm).await?
        }
        other => other?,
    };
    // The school call is over; release the shared school lock before local
    // copying so the rest of the app is not blocked behind a large file.
    drop(_service_guard);
    // Only a final submission archives. Drafts, previews and failures keep the
    // workbench untouched, and a local archive problem never changes the
    // submission result or makes the caller retry.
    if confirm && !request.draft {
        let archive = archive_homework(app, &account, &request, &data).await;
        if let Some(map) = data.as_object_mut() {
            map.insert("archive".into(), archive);
        }
    }
    Ok(data)
}

/// 场馆预约验证码。只在场馆要求验证码时由页面按需拉取。
#[tauri::command]
pub(crate) async fn venue_captcha(
    window: WebviewWindow,
    app: tauri::AppHandle,
) -> Result<String, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "venues")?;
    let state = app.state::<AppState>();
    let (account, _) = school_account(&app, &state).await?;
    school::venue::Client::connect(&account)?.captcha().await
}

async fn save_gste_session(
    _app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    account_id: &str,
    generation: u64,
    cookies: String,
) -> Result<(), String> {
    state
        .login()
        .set_site(
            account_id,
            generation,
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

#[tauri::command]
pub(crate) async fn school_gste_list(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<school::gste::Assessment>, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service = state.school_lock.lock().await;
    let service = session::Service::Gste;
    let seen = Some(state.login().revision(service.key()));
    let (account, _) = school_account(&app, &state).await?;
    let mut outcome = school::gste::list(account.clone()).await;
    if outcome
        .as_ref()
        .err()
        .is_some_and(|error| should_renew_read(service, false, error))
    {
        // Reads may renew once; a second failure is reported as-is.
        session::renew(&app, &state, service, seen).await?;
        let next = state.login().snapshot().await?;
        if next.account.id != account.id {
            return Err("校园账号已切换，请重新查询".into());
        }
        outcome = school::gste::list(next.account).await;
    }
    outcome.map_err(|error| {
        if session::is_login_error(service, &error) {
            "研究生评教会话已失效且自动续期失败，请稍后重试或在账号设置重新登录校园账号".to_string()
        } else {
            error
        }
    })
}

#[tauri::command]
pub(crate) async fn school_gste_preview(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    params: school::gste::Params,
) -> Result<school::gste::Preview, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service = state.school_lock.lock().await;
    let (account, generation) = school_account(&app, &state).await?;
    let account_id = account.id.clone();
    let (preview, cookies) = state.gste.preview(account, generation, params).await?;
    save_gste_session(&app, &state, &account_id, generation, cookies).await?;
    Ok(preview)
}

#[tauri::command]
pub(crate) async fn school_gste_submit(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    preview: school::gste::Submission,
    confirm: bool,
) -> Result<school::gste::Outcome, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service = state.school_lock.lock().await;
    let (account, generation) = school_account(&app, &state).await?;
    let account_id = account.id.clone();
    let (outcome, cookies) = state
        .gste
        .submit(account, generation, preview, confirm)
        .await?;
    if let Some(cookies) = cookies {
        save_gste_session(&app, &state, &account_id, generation, cookies).await?;
    }
    Ok(outcome)
}

#[tauri::command]
pub(crate) fn school_gste_cancel(
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    preview_id: String,
) -> Result<(), String> {
    crate::main_only(&window)?;
    state.gste.cancel(&preview_id)
}

#[tauri::command]
pub(crate) async fn school_gste_login(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service = state.school_lock.lock().await;
    let (account, generation) = school_account(&app, &state).await?;
    let account_id = account.id.clone();
    let visitor = device_visitor(&app)?;
    let cookies = school::gste::login(&account, &visitor).await?;
    save_gste_session(&app, &state, &account_id, generation, cookies).await?;
    Ok(true)
}

/// 场馆取消预约。`confirm=false` 只回显订单，确认后才提交。
pub(crate) async fn venue_cancel_inner(
    app: &tauri::AppHandle,
    order_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "venues")?;
    if order_id.trim().is_empty() {
        return Err("缺少订单编号".into());
    }
    if !confirm {
        return Ok(serde_json::json!({
            "preview": true,
            "orderId": order_id,
            "message": "确认后才会取消场馆预订，取消不可撤回"
        }));
    }
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, generation) = school_account(app, &state).await?;
    let result = school::venue::Client::connect(&account)?
        .cancel(&order_id)
        .await?;
    if generation != state.login().generation() {
        return Err("账号已切换，请重新查询".into());
    }
    Ok(result)
}

#[tauri::command]
pub(crate) async fn venue_cancel(
    window: WebviewWindow,
    app: tauri::AppHandle,
    order_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    venue_cancel_inner(&app, order_id, confirm).await
}

/// 图书馆预约/换座/签到等写操作。`confirm=false` 只回显参数。
pub(crate) async fn library_write(
    app: &tauri::AppHandle,
    kind: &str,
    seat: String,
    area: String,
    reserve_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "library")?;
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    match kind {
        "book" => school::library_booking::book(&account, &seat, &area, confirm).await,
        "change" => school::library_booking::change(&account, &seat, &area, confirm).await,
        "action" => school::library_booking::action(&account, &seat, &reserve_id, confirm).await,
        _ => Err("图书馆操作类型无效".into()),
    }
}

#[tauri::command]
pub(crate) async fn library_book(
    window: WebviewWindow,
    app: tauri::AppHandle,
    seat: String,
    area: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    library_write(&app, "book", seat, area, String::new(), confirm).await
}

#[tauri::command]
pub(crate) async fn library_change(
    window: WebviewWindow,
    app: tauri::AppHandle,
    seat: String,
    area: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    library_write(&app, "change", seat, area, String::new(), confirm).await
}

#[tauri::command]
pub(crate) async fn library_action(
    window: WebviewWindow,
    app: tauri::AppHandle,
    kind: String,
    reserve_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    library_write(&app, "action", kind, String::new(), reserve_id, confirm).await
}

/// 请假申请。`confirm=false` 只做参数校验和流程预览，不提交。
pub(crate) async fn leave_apply_inner(
    app: &tauri::AppHandle,
    request: school::leave::Apply,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "leave")?;
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    school::leave::Client::connect(&account)?
        .apply(&request, confirm)
        .await
}

#[tauri::command]
pub(crate) async fn school_leave_apply(
    window: WebviewWindow,
    app: tauri::AppHandle,
    request: school::leave::Apply,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    leave_apply_inner(&app, request, confirm).await
}

pub(crate) async fn leave_withdraw_inner(
    app: &tauri::AppHandle,
    id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "leave")?;
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    school::leave::Client::connect(&account)?
        .withdraw(&id, confirm)
        .await
}

#[tauri::command]
pub(crate) async fn school_leave_withdraw(
    window: WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    leave_withdraw_inner(&app, id, confirm).await
}

pub(crate) async fn leave_cancel_inner(
    app: &tauri::AppHandle,
    id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "leave")?;
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    school::leave::Client::connect(&account)?
        .cancel(&id, confirm)
        .await
}

#[tauri::command]
pub(crate) async fn school_leave_cancel(
    window: WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    leave_cancel_inner(&app, id, confirm).await
}

/// 上传请假附件。只接受用户明确选择的本地普通文件，上限 20 MB。
#[tauri::command]
pub(crate) async fn school_leave_upload(
    window: WebviewWindow,
    app: tauri::AppHandle,
    path: String,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "leave")?;
    let source = std::path::Path::new(&path);
    let name = source
        .file_name()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .ok_or("请假附件路径无效")?
        .to_string();
    let meta = tokio::fs::metadata(source)
        .await
        .map_err(|_| "无法读取请假附件")?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > 20 * 1024 * 1024 {
        return Err("请假附件必须是 20 MB 以内的普通文件".into());
    }
    let mime = match source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    };
    let bytes = tokio::fs::read(source)
        .await
        .map_err(|_| "无法读取请假附件")?;
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(&app, &state).await?;
    school::leave::Client::connect(&account)?
        .upload_evidence(&name, bytes, mime)
        .await
}

/// 场馆预约写操作。`confirm=false` 只回显选择；确认后才向场馆提交。
pub(crate) async fn venue_book_inner(
    app: &tauri::AppHandle,
    venue: u64,
    stocks: Vec<u64>,
    captcha: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "venues")?;
    if venue == 0 || stocks.is_empty() || stocks.len() > 8 {
        return Err("请选择有效的场馆和时段".into());
    }
    if !confirm {
        return Ok(serde_json::json!({
            "preview": true,
            "venue": venue,
            "stocks": stocks,
            "message": "确认后才会向场馆提交预约"
        }));
    }
    let state = app.state::<AppState>();
    let (account, _) = school_account(app, &state).await?;
    school::venue::Client::connect(&account)?
        .book(venue, &stocks, &captcha)
        .await
}

#[tauri::command]
pub(crate) async fn venue_book(
    window: WebviewWindow,
    app: tauri::AppHandle,
    venue: u64,
    stocks: Vec<u64>,
    captcha: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    venue_book_inner(&app, venue, stocks, captcha, confirm).await
}

/// 体测预约写操作。`confirm=false` 只回显参数，不请求学校；确认后才提交。
pub(crate) async fn fitness_appoint_inner(
    app: &tauri::AppHandle,
    class_id: String,
    class_time: String,
    location_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "fitness")?;
    for value in [&class_id, &class_time, &location_id] {
        if value.trim().is_empty() || value.len() > 64 {
            return Err("体测预约参数无效".into());
        }
    }
    if !confirm {
        return Ok(serde_json::json!({
            "preview": true,
            "classId": class_id,
            "classTime": class_time,
            "locationId": location_id,
            "message": "确认后才会向学校提交体测预约"
        }));
    }
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    school::sports::Session::connect(&account)
        .await?
        .fitness()
        .appoint(&class_id, &class_time, &location_id)
        .await
}

#[tauri::command]
pub(crate) async fn fitness_appoint(
    window: WebviewWindow,
    app: tauri::AppHandle,
    class_id: String,
    class_time: String,
    location_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    fitness_appoint_inner(&app, class_id, class_time, location_id, confirm).await
}

/// 取消体测预约。结果不明时不自动重试，由页面提示刷新学校状态。
pub(crate) async fn fitness_cancel_inner(
    app: &tauri::AppHandle,
    class_id: String,
    class_time: String,
    location_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "fitness")?;
    if !confirm {
        return Ok(serde_json::json!({
            "preview": true,
            "classId": class_id,
            "classTime": class_time,
            "locationId": location_id,
            "message": "确认后才会取消体测预约，取消不可撤回"
        }));
    }
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    school::sports::Session::connect(&account)
        .await?
        .fitness()
        .cancel_appointment(&class_id, &class_time, &location_id)
        .await
}

#[tauri::command]
pub(crate) async fn fitness_cancel(
    window: WebviewWindow,
    app: tauri::AppHandle,
    class_id: String,
    class_time: String,
    location_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    fitness_cancel_inner(&app, class_id, class_time, location_id, confirm).await
}

/// 未评教时教务可能缺行；移动教务里有分数就补进同一张表。失败、未保存密码或
/// 需要验证码时保持原成绩不变，界面不显示额外提示。
async fn supplement_grades(
    app: &tauri::AppHandle,
    account: &accounts::Account,
    data: &mut serde_json::Value,
) {
    let Ok(visitor) = crate::state::device_visitor(app) else {
        return;
    };
    let Ok(extra) = school::jwapp::extra_grades(account, &visitor).await else {
        return;
    };
    let Some(rows) = data
        .get_mut("rows")
        .and_then(serde_json::Value::as_array_mut)
    else {
        return;
    };
    let mut seen: std::collections::HashSet<(String, String)> = rows
        .iter()
        .filter_map(|row| {
            let term = row["term"].as_str()?.trim();
            let name = row["name"].as_str()?.trim();
            (!term.is_empty() && !name.is_empty()).then(|| (term.to_string(), name.to_string()))
        })
        .collect();
    for row in extra {
        let term = row["term"].as_str().unwrap_or_default().trim().to_string();
        let name = row["name"].as_str().unwrap_or_default().trim().to_string();
        if term.is_empty() || name.is_empty() {
            continue;
        }
        if seen.insert((term, name)) {
            rows.push(row);
        }
    }
}

/// Copy the submitted files into the synced course folder and bind them to the
/// assignment. This runs after the school accepted the submission, so every
/// failure is a warning in the returned value, never an error.
pub(crate) async fn archive_homework(
    app: &tauri::AppHandle,
    account: &accounts::Account,
    request: &school::lms::Homework,
    result: &serde_json::Value,
) -> serde_json::Value {
    if request.files.is_empty() {
        return serde_json::json!({ "skipped": "没有附件需要归档" });
    }
    let enabled = config::load(&config_path(app).unwrap_or_default())
        .map(|config| config.workbench_auto_archive)
        .unwrap_or(true);
    if !enabled {
        return serde_json::json!({ "skipped": "自动归档已关闭" });
    }
    let workspace = match storage::file_path(app, "workspace") {
        Ok(workspace) => workspace,
        Err(error) => return serde_json::json!({ "warnings": [error] }),
    };
    let root = workbench::root(&workspace, &account.id);
    let course_id = result.get("courseId").and_then(serde_json::Value::as_u64);
    let folder = match archive_folder(app, account, root.clone(), course_id).await {
        Ok(Some(folder)) => folder,
        Ok(None) => {
            return serde_json::json!({
                "warnings": ["没有在思源学堂找到这门课程，文件没有归档；先在工作台同步本学期的课程后再试"],
            })
        }
        Err(error) => return serde_json::json!({ "warnings": [error] }),
    };
    let title = result
        .get("title")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    let activity = request.activity;
    let files = request.files.clone();
    let lock = app.state::<AppState>().library_lock.clone();
    let target = folder.clone();
    let assignment = title.clone();
    let report = run_workbench(move || {
        Ok(workbench::archive_files(
            &root,
            &target,
            &files,
            activity,
            &assignment,
            &lock,
        ))
    })
    .await;
    match report {
        Ok(report) => serde_json::json!({
            "folder": folder,
            "assignment": title,
            "files": report.files,
            "warnings": report.warnings,
        }),
        Err(error) => serde_json::json!({ "warnings": [error] }),
    }
}

/// The current course folder for an LMS course. The sync state answers this
/// without a network call; a course that was never synced is looked up in the
/// LMS and its folder is created once.
pub(crate) async fn archive_folder(
    app: &tauri::AppHandle,
    account: &accounts::Account,
    root: PathBuf,
    course_id: Option<u64>,
) -> Result<Option<String>, String> {
    let Some(course_id) = course_id else {
        return Ok(None);
    };
    let path = sync_state_path(app, &account.id)?;
    if let Ok(state) = load_sync(&path) {
        if let Some(course) = state.courses.iter().find(|course| course.id == course_id) {
            let meta = workbench::CourseMeta {
                id: course.id,
                code: course.code.clone(),
                subject_code: course.subject_code.clone(),
                name: course.name.clone(),
                term: state.term.clone(),
            };
            let root = root.clone();
            return run_workbench(move || {
                workbench::ensure_course_folder(&root, &state.term, &meta)
            })
            .await
            .map(Some);
        }
    }
    // Not synced yet: ask the LMS for the course list (one request). The
    // active account must still be the one the submission ran under.
    let state = app.state::<AppState>();
    let value = run_lms_read_with_renew(app, &state, Some(&account.id), |client| async move {
        client.courses().await
    })
    .await?;
    let course = value["courses"]
        .as_array()
        .and_then(|courses| {
            courses
                .iter()
                .find(|course| course["id"].as_u64() == Some(course_id))
        })
        .cloned();
    let Some(course) = course else {
        return Ok(None);
    };
    let term = course["termLabel"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    if term.is_empty() {
        return Ok(None);
    }
    let meta = workbench::CourseMeta {
        id: course_id,
        code: course["code"].as_str().unwrap_or_default().to_string(),
        subject_code: course["subjectCode"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        name: course["name"].as_str().unwrap_or_default().to_string(),
        term: term.clone(),
    };
    let root = root.clone();
    run_workbench(move || workbench::ensure_course_folder(&root, &term, &meta))
        .await
        .map(Some)
}

/// Agent-facing 课程资料 download. The file lands in the visible download
/// folder under a sanitized, unique name; the model cannot choose a path. The
/// body comes from the public media host, so the school lock is not held while
/// streaming.
pub(crate) async fn download_lms_file(
    app: &tauri::AppHandle,
    upload_id: u64,
    name: String,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "lms")?;
    let name = name.trim();
    if name.is_empty() {
        return Err("请提供附件的文件名".into());
    }
    let state = app.state::<AppState>();
    let (account, _) = school_account(app, &state).await?;
    let path = storage::unique_download_target(app, name)?;
    let size = school::lms::Client::connect(&account)?
        .save_file(upload_id, &path)
        .await?;
    let display = path
        .to_str()
        .map(|value| storage::display_for(app, value))
        .unwrap_or_default();
    Ok(serde_json::json!({
        "path": display,
        "name": path.file_name().and_then(|value| value.to_str()).unwrap_or_default(),
        "size": size,
    }))
}

/// Build an evaluation preview for the Agent. It queries the school but never
/// submits anything; the returned `id` can be submitted later.
pub(crate) async fn prepare_evaluations(
    app: &tauri::AppHandle,
    request: school::evaluation::Prepare,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "evaluations")?;
    let state = app.state::<AppState>();
    let _service_guard = state.school_lock.lock().await;
    let (account, generation) = school_account(app, &state).await?;
    let account_id = account.id.clone();
    let (preview, cookies) = state
        .evaluations
        .prepare(account, generation, request)
        .await?;
    save_school_session(app, &state, &account_id, generation, cookies).await?;
    serde_json::to_value(preview).map_err(|_| "无法序列化评教预览".into())
}

/// Submit a preview that the Agent already showed to the user. The caller must
/// only reach this after an explicit confirmation.
pub(crate) async fn submit_evaluations(
    app: &tauri::AppHandle,
    preview_id: String,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "evaluations")?;
    let state = app.state::<AppState>();
    let _service_guard = state.school_lock.lock().await;
    let (account, generation) = school_account(app, &state).await?;
    let account_id = account.id.clone();
    let (outcomes, cookies) = state
        .evaluations
        .submit(&preview_id, account, generation, |_| {})
        .await?;
    // A local save failure must not turn an accepted submission into a retry.
    if let Some(cookies) = cookies {
        let _ = state
            .login()
            .patch_account(&account_id, Some(generation), |account| {
                account.cookies = cookies;
                Ok(())
            })
            .await;
    }
    serde_json::to_value(serde_json::json!({"outcomes": outcomes}))
        .map_err(|_| "无法序列化评教结果".into())
}

#[tauri::command]
pub(crate) async fn school_query(
    app: tauri::AppHandle,
    window: WebviewWindow,
    query: school::Query,
    cache_key: Option<String>,
    force: bool,
) -> Result<serde_json::Value, String> {
    main_only(&window)?;
    run_school_query(&app, query, cache_key.as_deref(), force).await
}

#[tauri::command]
pub(crate) async fn school_prepare_evaluations(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    input: school::evaluation::Prepare,
) -> Result<school::evaluation::Preview, String> {
    main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service_guard = state.school_lock.lock().await;
    let (account, generation) = school_account(&app, &state).await?;
    let account_id = account.id.clone();
    let (preview, cookies) = state
        .evaluations
        .prepare(account, generation, input)
        .await?;
    save_school_session(&app, &state, &account_id, generation, cookies).await?;
    Ok(preview)
}

#[tauri::command]
pub(crate) async fn school_submit_evaluations(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    preview_id: String,
) -> Result<Vec<school::evaluation::Outcome>, String> {
    main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service_guard = state.school_lock.lock().await;
    let (account, generation) = school_account(&app, &state).await?;
    let account_id = account.id.clone();
    let (results, cookies) = state
        .evaluations
        .submit(&preview_id, account, generation, |progress| {
            let _ = window.emit("school-evaluation-progress", progress);
        })
        .await?;
    // A local save failure must not turn already accepted submissions into retryable failures.
    let saved = if let Some(cookies) = cookies {
        state
            .login()
            .patch_account(&account_id, Some(generation), |account| {
                account.cookies = cookies;
                Ok(())
            })
            .await
            .is_ok()
    } else {
        false
    };
    if !saved {
        let _ = window.emit(
            "school-session-save-failed",
            "评教结果已返回，但本地会话保存失败",
        );
    }
    Ok(results)
}

#[tauri::command]
pub(crate) fn school_cancel_evaluations(
    window: WebviewWindow,
    state: tauri::State<AppState>,
    preview_id: String,
) -> Result<(), String> {
    main_only(&window)?;
    state.evaluations.cancel(&preview_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_failures_renew_only_once() {
        // First failure: renew and retry.
        assert!(should_renew_read(
            session::Service::Lms,
            false,
            school::lms::LOGIN_EXPIRED
        ));
        assert!(should_renew_read(
            session::Service::Gste,
            false,
            school::gste::LOGIN_EXPIRED
        ));
        // Second identical failure: report it, never renew again.
        assert!(!should_renew_read(
            session::Service::Lms,
            true,
            school::lms::LOGIN_EXPIRED
        ));
        assert!(!should_renew_read(
            session::Service::Gste,
            true,
            school::gste::LOGIN_EXPIRED
        ));
        // Non-login errors (network, format change) never renew.
        assert!(!should_renew_read(
            session::Service::Lms,
            false,
            "思源学堂课程列表格式已变化"
        ));
        assert!(!should_renew_read(
            session::Service::Gste,
            false,
            "研究生评教问卷暂不可用（HTTP 500）"
        ));
    }

    #[test]
    fn lms_retry_failure_names_the_expired_session() {
        let message = lms_retry_failed(school::lms::LOGIN_EXPIRED.into());
        assert!(message.contains("思源学堂会话已失效且自动续期失败"));
        assert_eq!(
            lms_retry_failed("思源学堂服务暂不可用（HTTP 500）".into()),
            "思源学堂服务暂不可用（HTTP 500）"
        );
    }

    #[test]
    fn reads_map_to_their_own_service() {
        assert!(matches!(
            service_for_query(&school::Query::Card),
            Some(session::Service::Direct)
        ));
        assert!(matches!(
            service_for_query(&school::Query::LmsTodos),
            Some(session::Service::Lms)
        ));
        assert!(matches!(
            service_for_query(&school::Query::VenueList),
            Some(session::Service::Venue)
        ));
        assert!(matches!(
            service_for_query(&school::Query::Coupons),
            Some(session::Service::Coupon)
        ));
        assert!(matches!(
            service_for_query(&school::Query::Grades { term: None }),
            Some(session::Service::Main)
        ));
        assert!(service_for_query(&school::Query::Calendar).is_none());
        assert!(service_for_query(&school::Query::Notices {
            channel: "jw".into(),
            limit: 1
        })
        .is_none());
    }
}
