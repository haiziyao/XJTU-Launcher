//! LMS homework, read-with-renew, archiving, and attachment downloads.

use super::{require_school_feature, school_account};
use crate::commands::session;
use crate::commands::workbench::{load_sync, run_workbench, sync_state_path};
use crate::*;
use std::path::PathBuf;
use tauri::Manager;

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

pub(super) fn lms_retry_failed(error: String) -> String {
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
