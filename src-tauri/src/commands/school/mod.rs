//! Tauri commands for the school domain.

pub(crate) mod actions;
pub(crate) mod evaluations;
pub(crate) mod lms;
pub(crate) mod seats;

pub(crate) use actions::{
    fitness_appoint_inner, fitness_cancel_inner, leave_apply_inner, leave_cancel_inner,
    leave_withdraw_inner, library_write, venue_book_inner,
};
pub(crate) use evaluations::{prepare_evaluations, submit_evaluations};
pub(crate) use lms::{
    download_lms_file, run_lms_homework, run_lms_homework_checked, run_lms_read_with_renew,
    should_renew_read,
};

use super::session;
use crate::*;
use sha2::Digest;
use std::path::PathBuf;
use tauri::WebviewWindow;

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

// Only reads with a Core adapter are eligible. In particular, graduate
// grades and exams must remain on GMIS, and write paths never enter here.
fn core_read(query: &school::Query, degree: &str) -> bool {
    use school::Query as Q;
    match query {
        Q::Grades { .. } | Q::Exams { .. } => degree == "undergraduate",
        _ => matches!(service_for_query(query), Some(session::Service::Lms)),
    }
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
    let mut snapshot = state.login().snapshot().await?;
    let account_id = snapshot.account.id.clone();
    let attendance = matches!(query, school::Query::AttendanceRecords { .. });
    let grades = matches!(query, school::Query::Grades { .. });
    if !force {
        if let (Some(key), Some(ttl)) = (cache_key, query.cache_ttl()) {
            if let Some(data) =
                cache::read_fresh(app, &account_id, key, std::time::Duration::from_secs(ttl))
            {
                state.login().ensure_current(&snapshot).await?;
                return Ok(if attendance {
                    with_attendance_courses(app, &account_id, data)
                } else {
                    data
                });
            }
        }
    }
    let core = if core_read(&query, &snapshot.account.degree) {
        state.login().core_session(&snapshot).await?
    } else {
        None
    };
    let (data, cookies) = if let Some(session) = core {
        // Core owns authentication and recovery. Its errors must not trigger a
        // second password submission through the saved-cookie renewal path.
        let result =
            school::query_with_core(Some(snapshot.account.clone()), query, Some(session)).await;
        state.login().ensure_current(&snapshot).await?;
        result?
    } else {
        let service = service_for_query(&query);
        let seen = service.map(|service| state.login().revision(service.key()));
        let mut outcome = school::query(Some(snapshot.account.clone()), query.clone()).await;
        if let Some(service) = service {
            if outcome
                .as_ref()
                .err()
                .is_some_and(|error| session::is_login_error(service, error))
            {
                state.login().ensure_current(&snapshot).await?;
                session::renew(app, &state, service, seen).await?;
                if service == session::Service::Library {
                    state.login().ensure_current(&snapshot).await?;
                }
                snapshot = state.login().snapshot().await?;
                if snapshot.account.id != account_id {
                    return Err("校园账号已切换，请重新查询".into());
                }
                outcome = school::query(Some(snapshot.account.clone()), query).await;
            }
        }
        state.login().ensure_current(&snapshot).await?;
        outcome.map_err(|error| {
            if service == Some(session::Service::Library) {
                school::library_booking::readable(error)
            } else {
                error
            }
        })?
    };
    let mut data = if attendance {
        with_attendance_courses(app, &account_id, data)
    } else {
        data
    };
    if grades {
        // 未评教时教务可能缺行；移动教务里有分数就补进同一张表。失败保持原样。
        supplement_grades(app, &snapshot.account, &mut data).await;
        state.login().ensure_current(&snapshot).await?;
    }
    if let Some(cookies) = cookies {
        save_school_session(app, &state, &account_id, snapshot.generation, cookies).await?;
        state.login().ensure_current(&snapshot).await?;
    }
    if let Some(key) = cache_key {
        // Under the account this query ran for, even if the active one changed.
        cache::write_for(app, &account_id, key, &data);
    }
    state.login().ensure_current(&snapshot).await?;
    Ok(data)
}

/// 未评教时教务可能缺行；移动教务里有分数就补进同一张表。失败、未保存密码或
/// 需要验证码时保持原成绩不变，界面不显示额外提示。
async fn supplement_grades(
    app: &tauri::AppHandle,
    account: &accounts::Account,
    data: &mut serde_json::Value,
) {
    let Ok(visitor) = crate::state::device_visitor(app, &account.username).await else {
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

#[cfg(test)]
mod tests {
    use super::lms::lms_retry_failed;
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
    fn core_queries_preserve_graduate_and_specialized_adapters() {
        use school::Query as Q;
        for query in [Q::Grades { term: None }, Q::Exams { term: None }] {
            assert!(core_read(&query, "undergraduate"));
            assert!(!core_read(&query, "postgraduate"));
        }
        for query in [
            Q::LmsCourses,
            Q::LmsActivities { course: 1 },
            Q::LmsActivity { activity: 1 },
            Q::LmsSubmissions { activity: 1 },
            Q::LmsTodos,
            Q::LmsOverview,
        ] {
            assert!(core_read(&query, "undergraduate"));
            assert!(core_read(&query, "postgraduate"));
        }
        assert!(!core_read(&Q::Card, "undergraduate"));
        assert!(!core_read(&Q::Terms, "undergraduate"));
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
