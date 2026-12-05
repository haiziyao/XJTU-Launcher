//! 思源网盘：用当前校园账号的思源学堂会话管理个人资源库。
//!
//! 数据层由 `xjtu-login-core` 的 `api.lms.*` 承担。Launcher 只负责三件事：
//! 1. 从 `LoginContext` 取出 `sites["lms"]` 的 cookie 快照，导入内核上下文并预热；
//! 2. 会话缺失或失效时调用现有的 `renew_lms_session` 自动续期一次；
//! 3. 把内核返回的原始 JSON 整理成页面稳定的字段，避免界面跟着接口字段漂移。

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State, WebviewWindow};
use tokio::io::AsyncWriteExt;
use xjtu_login_core::{large, AccessMode as CoreAccessMode, ContextLogin};

/// 400 MB 以内整体读入后上传；更大则走分片，避免一次性占用过多内存。
pub(crate) const SMALL_UPLOAD_LIMIT: u64 = 400 * 1024 * 1024;
/// 分片大小与内核 `large::DEFAULT_CHUNK_SIZE` 一致。
pub(crate) const CHUNK_SIZE: usize = 256 * 1024 * 1024;
/// 思源对压缩包/音视频的上限是 2 GB；这里先挡住明显越界的文件。
const MAX_UPLOAD: u64 = 2 * 1024 * 1024 * 1024;
const MB: u64 = 1024 * 1024;
const IMAGE_UPLOAD_LIMIT: u64 = 50 * MB;
const DOCUMENT_UPLOAD_LIMIT: u64 = 500 * MB;
pub(crate) const PAGE_LIMIT: u32 = 100;
const NAME_LIMIT: usize = 120;
const KEYWORD_LIMIT: usize = 100;

/// 最近一次「验证过」的访问入口。WebDAV 每个请求都重建上下文，没时间再验证；
/// 刷新索引时用完整验证确定哪条路由真的可用，后续请求优先走它。
static PREFERRED_MODE: std::sync::Mutex<Option<CoreAccessMode>> = std::sync::Mutex::new(None);

pub(crate) fn set_preferred_mode(mode: CoreAccessMode) {
    if let Ok(mut slot) = PREFERRED_MODE.lock() {
        *slot = Some(mode);
    }
}

fn preferred_mode() -> Option<CoreAccessMode> {
    PREFERRED_MODE.lock().ok().and_then(|slot| *slot)
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DriveItem {
    pub id: u64,
    pub name: String,
    pub is_folder: bool,
    pub size: u64,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub parent_id: Option<u64>,
    /// `null` means the list response carried no reference count.
    pub references: Option<u64>,
    /// Folder, or a coarse file kind used for the row glyph.
    pub kind: String,
    pub extension: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DrivePage {
    pub items: Vec<DriveItem>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DriveReference {
    pub id: String,
    /// Server-provided type (`homework`, `bulletin`, ...), lower-cased.
    pub kind: String,
    pub title: String,
    pub course_name: Option<String>,
    pub course_id: Option<u64>,
    pub activity_id: Option<u64>,
    /// Only set when the server itself returned a link.
    pub url: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DriveUpload {
    pub name: String,
    pub size: u64,
    pub chunked: bool,
    pub chunks: u64,
    pub id: Option<u64>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DriveFileInfo {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub extension: String,
    pub kind: String,
    pub chunked: bool,
    pub chunks: u64,
}

/// A context-preparation or request failure with whether an LMS renewal can
/// plausibly fix it.
pub(crate) struct DriveFailure {
    message: String,
    login: bool,
}

impl DriveFailure {
    fn login(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            login: true,
        }
    }

    fn missing(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            login: false,
        }
    }

    fn from_core(error: xjtu_login_core::Error) -> Self {
        Self {
            message: core_error_text(&error),
            login: is_login_error(&error),
        }
    }

    pub(crate) fn message(&self) -> &str {
        &self.message
    }
}

pub(crate) fn ensure_enabled(app: &AppHandle) -> Result<(), String> {
    let config = crate::config::load(&crate::config_path(app)?)?;
    if config
        .disabled_plugins
        .iter()
        .any(|id| id == crate::plugins::LMS_DRIVE_ID)
    {
        return Err("请先启用思源网盘插件".into());
    }
    Ok(())
}

/// Build a core context from the active account and prove the imported cookie
/// snapshot works. `import_cookies` only restores the jar; without `login()`
/// the core's route still reports `NotLoggedIn` and every request is rejected
/// before it is sent.
async fn build_context(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
) -> Result<ContextLogin, DriveFailure> {
    use crate::core::applog;

    let (username, attempts) = cookie_attempts(state).await?;
    if attempts.is_empty() {
        applog::write(app, "lms-drive", "没有可用的 lms 会话 cookie");
        return Err(DriveFailure::login("请先在校园服务里登录思源学堂"));
    }

    let mut last: Option<DriveFailure> = None;
    for (mode, cookies) in attempts {
        applog::write(
            app,
            "lms-drive",
            &format!("尝试 {:?} 模式，cookie jar {} 字节", mode, cookies.len()),
        );
        let mut ctx = ContextLogin::new(username.clone(), None);
        ctx.set_mode(mode);
        if ctx.import_cookies(mode, &cookies).is_err() {
            applog::write(app, "lms-drive", "cookie 快照解析失败");
            last = Some(DriveFailure::login(
                "保存的思源学堂会话损坏，请重新登录校园账号",
            ));
            continue;
        }
        match ctx.login().await {
            Ok(()) => {
                applog::write(
                    app,
                    "lms-drive",
                    &format!("{:?} 模式全部站点预热成功", mode),
                );
                return Ok(ctx);
            }
            Err(error) => {
                applog::write(
                    app,
                    "lms-drive",
                    &format!("{:?} 模式预热失败：{error}", mode),
                );
                last = Some(DriveFailure::from_core(error));
            }
        }
    }
    Err(last.unwrap_or_else(|| DriveFailure::login("请先在校园服务里登录思源学堂")))
}

/// The account's current cookie snapshots, merged per access route. Direct is
/// tried first because the LMS itself is reachable from the public internet;
/// the WebVPN route also needs the portal session or it gets bounced to login.
async fn cookie_attempts(
    state: &State<'_, crate::AppState>,
) -> Result<(String, Vec<(CoreAccessMode, String)>), DriveFailure> {
    let snapshot = state
        .login()
        .snapshot()
        .await
        .map_err(|_| DriveFailure::missing("请先在校园服务里登录思源学堂"))?;
    let account = snapshot.account;
    let site_cookies = account
        .sites
        .get("lms")
        .and_then(|site| site.cookies.as_deref())
        .map(str::trim)
        .filter(|cookies| !cookies.is_empty())
        .map(str::to_string);
    let username = account
        .student_id
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| account.username.clone());

    let direct = merge_cookie_jars(&[
        account.direct_cookies.as_deref().unwrap_or(""),
        account.cookies.as_str(),
        site_cookies.as_deref().unwrap_or(""),
    ])
    .map(|jar| (CoreAccessMode::Direct, jar));
    let webvpn = merge_cookie_jars(&[
        account.webvpn_cookies.as_deref().unwrap_or(""),
        site_cookies.as_deref().unwrap_or(""),
    ])
    .map(|jar| (CoreAccessMode::Webvpn, jar));

    // 先走账号当前正在用的入口，再试另一条。直连 Cookie 可能早已过期，
    // 而账号实际靠 WebVPN 维持会话；顺序反了会把每个请求都拖进一次失败续期。
    let first = preferred_mode().unwrap_or(match account.mode {
        crate::network::AccessMode::Webvpn => CoreAccessMode::Webvpn,
        crate::network::AccessMode::Direct => CoreAccessMode::Direct,
    });
    let attempts = if first == CoreAccessMode::Webvpn {
        [webvpn, direct]
    } else {
        [direct, webvpn]
    }
    .into_iter()
    .flatten()
    .collect();
    Ok((username, attempts))
}

/// Build a context from cookies the launcher already validated at login time,
/// skipping the per-site profile probe. The local WebDAV server calls this on
/// every request; probing there would multiply Finder's latency severalfold.
/// An expired snapshot still fails with `NotLoggedIn` on the first real
/// request and goes through the normal renewal path.
pub(crate) async fn build_context_fast(
    state: &State<'_, crate::AppState>,
) -> Result<ContextLogin, DriveFailure> {
    let (username, attempts) = cookie_attempts(state).await?;
    let mut last: Option<DriveFailure> = None;
    for (mode, cookies) in attempts {
        let mut ctx = ContextLogin::new(username.clone(), None);
        ctx.set_mode(mode);
        match ctx.adopt_cookies(mode, &cookies) {
            Ok(()) => return Ok(ctx),
            Err(error) => last = Some(DriveFailure::from_core(error)),
        }
    }
    Err(last.unwrap_or_else(|| DriveFailure::login("请先在校园服务里登录思源学堂")))
}

/// 合并多个 cookie_store JSON 快照；全部解析失败时返回 None。
fn merge_cookie_jars(parts: &[&str]) -> Option<String> {
    let mut merged: Vec<serde_json::Value> = Vec::new();
    for part in parts.iter().filter(|part| !part.trim().is_empty()) {
        let list: Vec<serde_json::Value> = serde_json::from_str(part).ok()?;
        merged.extend(list);
    }
    if merged.is_empty() {
        return None;
    }
    serde_json::to_string(&merged).ok()
}

fn is_login_error(error: &xjtu_login_core::Error) -> bool {
    use xjtu_login_core::Error;
    match error {
        Error::NotLoggedIn | Error::WebvpnExpired | Error::MissingCredentials => true,
        Error::Unexpected(message) => message.contains("HTTP 401") || message.contains("HTTP 302"),
        _ => false,
    }
}

fn core_error_text(error: &xjtu_login_core::Error) -> String {
    use xjtu_login_core::Error;
    match error {
        Error::NotLoggedIn | Error::WebvpnExpired => "思源学堂会话已失效".into(),
        Error::MissingCredentials => "思源学堂会话已失效，且没有可用于自动续期的保存密码".into(),
        Error::PermissionDenied => "思源学堂拒绝了这次请求，当前账号可能没有权限".into(),
        Error::ServiceUnavailable(code) => format!("思源学堂服务暂不可用（HTTP {code}）"),
        Error::Network(message) => format!("无法连接思源学堂：{message}"),
        Error::Unexpected(message) if message.contains("HTTP 401") => "思源学堂会话已失效".into(),
        Error::Unexpected(message) if message.contains("HTTP 403") => {
            "思源学堂拒绝了这次请求，当前账号可能没有权限".into()
        }
        Error::Unexpected(message) => format!("思源学堂返回了非预期数据：{message}"),
        other => other.to_string(),
    }
}

/// Keep the original reason visible and name the exact step an unattended
/// renewal needs from the user.
fn renew_failure(original: &str, error: String) -> String {
    if error.contains("未保存密码") || error.contains("无法自动登录思源学堂") {
        format!("{original}；此账号未保存密码，无法自动续期，请在账号设置保存密码后重试")
    } else if error.contains("验证码") || error.contains("二次验证") || error.contains("学籍")
    {
        format!("{original}；自动续期需要人工验证：{error}")
    } else {
        format!("{original}；自动续期失败：{error}")
    }
}

async fn renew_session(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    original: &str,
) -> Result<(), String> {
    crate::commands::session::renew_lms_session(app, state, None)
        .await
        .map_err(|error| renew_failure(original, error))
}

/// Prepare a context, run one operation, and on a login failure renew the LMS
/// session exactly once and retry. Only the core's login errors trigger the
/// retry; network failures and server errors are returned as-is.
pub(crate) async fn run_with_context<T, F, Fut>(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    task: F,
) -> Result<T, String>
where
    F: Fn(ContextLogin) -> Fut,
    Fut: std::future::Future<Output = xjtu_login_core::Result<T>>,
{
    run_with_context_mode(app, state, false, task).await
}

/// Same renewal behaviour, but adopts the saved cookies without probing each
/// site first. Callers that issue many small requests (the WebDAV gateway) use
/// this to keep per-request latency low.
pub(crate) async fn run_with_context_fast<T, F, Fut>(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    task: F,
) -> Result<T, String>
where
    F: Fn(ContextLogin) -> Fut,
    Fut: std::future::Future<Output = xjtu_login_core::Result<T>>,
{
    run_with_context_mode(app, state, true, task).await
}

async fn run_with_context_mode<T, F, Fut>(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    fast: bool,
    task: F,
) -> Result<T, String>
where
    F: Fn(ContextLogin) -> Fut,
    Fut: std::future::Future<Output = xjtu_login_core::Result<T>>,
{
    let mut renewed = false;
    loop {
        let built = if fast {
            build_context_fast(state).await
        } else {
            build_context(app, state).await
        };
        let ctx = match built {
            Ok(ctx) => ctx,
            Err(failure) if failure.login && !renewed => {
                renew_session(app, state, &failure.message).await?;
                renewed = true;
                continue;
            }
            Err(failure) => {
                crate::core::applog::write(app, "lms-drive", &format!("失败：{}", failure.message));
                return Err(failure.message);
            }
        };
        match task(ctx).await {
            Ok(value) => return Ok(value),
            Err(error) if is_login_error(&error) && !renewed => {
                let original = core_error_text(&error);
                crate::core::applog::write(app, "lms-drive", &format!("操作需要续期：{error}"));
                renew_session(app, state, &original).await?;
                renewed = true;
            }
            Err(error) => {
                crate::core::applog::write(app, "lms-drive", &format!("操作失败：{error}"));
                return Err(core_error_text(&error));
            }
        }
    }
}

pub(crate) fn json_u64(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| {
            value
                .as_i64()
                .filter(|number| *number >= 0)
                .map(|n| n as u64)
        })
        .or_else(|| {
            value
                .as_f64()
                .filter(|number| *number >= 0.0 && number.fract() == 0.0)
                .map(|n| n as u64)
        })
        .or_else(|| {
            value
                .as_str()
                .and_then(|text| text.trim().parse::<u64>().ok())
        })
}

fn json_bool(value: &Value) -> Option<bool> {
    value.as_bool().or_else(|| {
        value
            .as_str()
            .map(|text| matches!(text.trim(), "true" | "1" | "yes"))
    })
}

fn json_text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn first_u64(value: &Value, keys: &[&str]) -> Option<u64> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(json_u64))
}

fn first_bool(value: &Value, keys: &[&str]) -> Option<bool> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(json_bool))
}

fn first_text(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(json_text))
}

/// Reference ids may be strings or numbers; normalise both so duplicate
/// entries from nested course/activity objects still deduplicate.
fn first_id_text(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        let candidate = value.get(*key)?;
        json_text(candidate).or_else(|| json_u64(candidate).map(|id| id.to_string()))
    })
}

fn file_extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

fn drive_kind(extension: &str, is_folder: bool) -> &'static str {
    if is_folder {
        return "folder";
    }
    match extension {
        "pdf" => "pdf",
        "doc" | "docx" | "odt" | "rtf" => "word",
        "xls" | "xlsx" | "csv" | "ods" => "sheet",
        "ppt" | "pptx" | "odp" => "slides",
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" => "image",
        "mp4" | "mov" | "avi" | "mkv" | "webm" | "flv" => "video",
        "mp3" | "wav" | "m4a" | "flac" | "aac" | "ogg" => "audio",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "tgz" => "archive",
        "txt" | "md" | "json" | "xml" | "yaml" | "yml" | "html" | "css" | "js" | "ts" | "rs"
        | "py" | "c" | "cc" | "cpp" | "h" | "hpp" | "java" | "go" | "sql" | "tex" => "text",
        _ => "other",
    }
}

fn reference_count(value: &Value) -> Option<u64> {
    if let Some(count) = first_u64(
        value,
        &[
            "upload_references_count",
            "references_count",
            "reference_count",
            "referenceCount",
            "referencesCount",
        ],
    ) {
        return Some(count);
    }
    for key in ["upload_references", "references", "uploadReferences"] {
        let Some(candidate) = value.get(key) else {
            continue;
        };
        if let Some(items) = candidate.as_array() {
            return Some(items.len() as u64);
        }
        if let Some(object) = candidate.as_object() {
            if let Some(total) = object.get("total").and_then(json_u64) {
                return Some(total);
            }
            for key in ["items", "references", "list", "data"] {
                if let Some(items) = object.get(key).and_then(Value::as_array) {
                    return Some(items.len() as u64);
                }
            }
        }
    }
    None
}

fn drive_item(value: &Value) -> Option<DriveItem> {
    let id = first_u64(value, &["id", "upload_id", "uploadId", "file_id", "fileId"])?;
    if id == 0 {
        return None;
    }
    let name = first_text(
        value,
        &["name", "file_name", "fileName", "filename", "title"],
    )
    .unwrap_or_else(|| format!("文件 {id}"));
    let typed_folder = first_text(value, &["type", "file_type", "fileType", "kind"])
        .is_some_and(|kind| kind.eq_ignore_ascii_case("folder"));
    let is_folder = first_bool(
        value,
        &["is_folder", "isFolder", "is_directory", "isDirectory"],
    )
    .unwrap_or(typed_folder);
    let extension = file_extension(&name);
    Some(DriveItem {
        id,
        name: name.clone(),
        is_folder,
        size: first_u64(value, &["size", "file_size", "fileSize"]).unwrap_or(0),
        created_at: first_text(
            value,
            &[
                "created_at",
                "createdAt",
                "uploaded_at",
                "uploadedAt",
                "create_time",
            ],
        ),
        updated_at: first_text(
            value,
            &["updated_at", "updatedAt", "modified_at", "modifiedAt"],
        ),
        parent_id: first_u64(value, &["parent_id", "parentId"]),
        references: reference_count(value),
        kind: drive_kind(&extension, is_folder).to_string(),
        extension,
    })
}

fn list_values(value: &Value) -> Vec<&Value> {
    if let Some(items) = value.as_array() {
        return items.iter().collect();
    }
    for key in [
        "resources",
        "items",
        "uploads",
        "list",
        "results",
        "records",
    ] {
        let Some(candidate) = value.get(key) else {
            continue;
        };
        if let Some(items) = candidate.as_array() {
            return items.iter().collect();
        }
        if let Some(object) = candidate.as_object() {
            for key in ["items", "resources", "uploads", "list", "data"] {
                if let Some(items) = object.get(key).and_then(Value::as_array) {
                    return items.iter().collect();
                }
            }
        }
    }
    value.get("data").map(list_values).unwrap_or_default()
}

fn total_of(value: &Value) -> Option<u64> {
    if let Some(total) = first_u64(value, &["total", "total_count", "totalCount", "count"]) {
        return Some(total);
    }
    for key in ["meta", "pagination", "page_info", "pageInfo"] {
        if let Some(total) = value
            .get(key)
            .and_then(|meta| first_u64(meta, &["total", "total_count", "totalCount", "count"]))
        {
            return Some(total);
        }
    }
    value.get("data").and_then(total_of)
}

/// One folder's complete child list, paging until the server's total.
/// Used by the virtual filesystem refresh and by WebDAV id lookups.
pub(crate) async fn remote_children(
    api: &xjtu_login_core::api::lms::LmsApi<'_>,
    parent: u64,
) -> xjtu_login_core::Result<Vec<DriveItem>> {
    let mut items = Vec::new();
    let mut page = 1u32;
    loop {
        let conditions = json!({
            "fileType": "all",
            "keyword": "",
            "parentId": parent,
            "sortPredicate": "created_at",
            "reverse": true,
        });
        let value = api.resources(page, PAGE_LIMIT, &conditions).await?;
        let parsed = parse_list_page(&value, page, PAGE_LIMIT);
        let count = parsed.items.len();
        items.extend(parsed.items);
        if count < PAGE_LIMIT as usize || items.len() as u64 >= parsed.total || page >= 50 {
            break;
        }
        page += 1;
    }
    Ok(items)
}

pub(crate) fn parse_list_page(value: &Value, page: u32, page_size: u32) -> DrivePage {
    let items: Vec<DriveItem> = list_values(value)
        .into_iter()
        .filter_map(drive_item)
        .collect();
    let total = total_of(value).unwrap_or(items.len() as u64);
    DrivePage {
        items,
        total,
        page,
        page_size,
    }
}

fn reference_values(value: &Value) -> Vec<&Value> {
    if let Some(items) = value.as_array() {
        return items.iter().collect();
    }
    for key in [
        "references",
        "upload_references",
        "uploadReferences",
        "items",
        "list",
        "results",
    ] {
        if let Some(items) = value.get(key).and_then(Value::as_array) {
            return items.iter().collect();
        }
        if let Some(object) = value.get(key).and_then(Value::as_object) {
            for nested_key in ["items", "references", "list", "data"] {
                if let Some(items) = object.get(nested_key).and_then(Value::as_array) {
                    return items.iter().collect();
                }
            }
        }
    }
    value.get("data").map(reference_values).unwrap_or_default()
}

fn nested<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key).filter(|candidate| candidate.is_object())
}

fn references_from(value: &Value) -> Vec<DriveReference> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for (index, item) in reference_values(value).into_iter().enumerate() {
        let course = nested(item, "course");
        let activity = nested(item, "activity");
        let course_id = first_u64(item, &["course_id", "courseId"]).or_else(|| {
            course.and_then(|course| first_u64(course, &["id", "course_id", "courseId"]))
        });
        let activity_id =
            first_u64(item, &["activity_id", "activityId", "uploadable_id"]).or_else(|| {
                activity
                    .and_then(|activity| first_u64(activity, &["id", "activity_id", "activityId"]))
            });
        let course_name = first_text(item, &["course_name", "courseName"]).or_else(|| {
            course.and_then(|course| first_text(course, &["name", "title", "course_name"]))
        });
        let title = first_text(
            item,
            &[
                "title",
                "name",
                "activity_title",
                "activityTitle",
                "activity_name",
                "homework_title",
                "homework_name",
                "bulletin_title",
                "bulletin_name",
            ],
        )
        .or_else(|| {
            activity.and_then(|activity| first_text(activity, &["title", "name", "activity_title"]))
        })
        .or_else(|| course_name.clone())
        .unwrap_or_else(|| format!("引用 {}", index + 1));
        let kind = first_text(
            item,
            &[
                "type",
                "kind",
                "resource_type",
                "activity_type",
                "activityType",
            ],
        )
        .map(|value| value.to_ascii_lowercase())
        .unwrap_or_else(|| "reference".into());
        let url = first_text(
            item,
            &["url", "link", "href", "target_url", "deep_link", "deepLink"],
        )
        .or_else(|| {
            activity
                .and_then(|activity| first_text(activity, &["url", "link", "href", "target_url"]))
        })
        .or_else(|| course.and_then(|course| first_text(course, &["url", "link", "href"])));
        let id = first_id_text(item, &["id", "reference_id", "referenceId"])
            .or_else(|| {
                first_id_text(item, &["upload_id", "uploadId"])
                    .map(|value| format!("upload:{value}"))
            })
            .unwrap_or_else(|| {
                format!(
                    "{}:{}:{}",
                    course_id.unwrap_or(0),
                    activity_id.unwrap_or(0),
                    index
                )
            });
        let key = format!("{id}|{title}");
        if !seen.insert(key) {
            continue;
        }
        result.push(DriveReference {
            id,
            kind,
            title,
            course_name,
            course_id,
            activity_id,
            url,
        });
    }
    result
}

fn clean_name(raw: &str, label: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err(format!("请填写{label}"));
    }
    if value.chars().count() > NAME_LIMIT {
        return Err(format!("{label}过长"));
    }
    if value
        .chars()
        .any(|ch| ch.is_control() || ch == '/' || ch == '\\')
    {
        return Err(format!("{label}包含不可用字符"));
    }
    Ok(value.to_string())
}

fn normalize_kind(kind: Option<&str>) -> &'static str {
    match kind.unwrap_or("all").trim() {
        "document" => "document",
        "image" => "image",
        "video" => "video",
        "audio" => "audio",
        "other" => "other",
        _ => "all",
    }
}

fn normalize_sort(sort: Option<&str>) -> &'static str {
    match sort.unwrap_or("created_at").trim() {
        "name" => "name",
        "size" => "size",
        "updated_at" => "updated_at",
        _ => "created_at",
    }
}

pub(crate) fn content_type(name: &str) -> &'static str {
    match file_extension(name).as_str() {
        "pdf" => "application/pdf",
        "txt" | "log" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "json" => "application/json",
        "html" | "htm" => "text/html",
        "xml" => "application/xml",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "zip" => "application/zip",
        "rar" => "application/vnd.rar",
        "7z" => "application/x-7z-compressed",
        "tar" => "application/x-tar",
        "gz" | "tgz" => "application/gzip",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "ogg" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

/// Same per-type ceilings the page pre-checks against. Unknown extensions fall
/// back to the absolute 2 GB ceiling and are ultimately judged by 思源.
fn type_upload_limit(name: &str) -> u64 {
    match file_extension(name).as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" => IMAGE_UPLOAD_LIMIT,
        "mp4" | "mov" | "avi" | "mkv" | "webm" | "flv" | "mp3" | "wav" | "m4a" | "flac" | "aac"
        | "ogg" | "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "tgz" => MAX_UPLOAD,
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "csv" | "ods" | "ppt"
        | "pptx" | "odp" | "txt" | "md" | "json" | "xml" | "yaml" | "yml" | "html" | "css"
        | "js" | "ts" | "rs" | "py" | "c" | "cc" | "cpp" | "h" | "hpp" | "java" | "go" | "sql"
        | "tex" => DOCUMENT_UPLOAD_LIMIT,
        _ => MAX_UPLOAD,
    }
}

fn limit_text(bytes: u64) -> String {
    if bytes >= 1024 * MB {
        format!("{} GB", bytes / (1024 * MB))
    } else {
        format!("{} MB", bytes / MB)
    }
}

fn check_upload_size(name: &str, size: u64) -> Result<(), String> {
    let limit = type_upload_limit(name).min(MAX_UPLOAD);
    if size > limit {
        return Err(format!(
            "「{name}」超过该类型的上传上限（{}）",
            limit_text(limit)
        ));
    }
    Ok(())
}

fn upload_path(raw: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(raw);
    if !path.is_absolute() {
        return Err("请选择有效的文件".into());
    }
    let metadata = std::fs::metadata(&path).map_err(|_| "无法读取所选文件".to_string())?;
    if !metadata.is_file() {
        return Err("只能上传文件".into());
    }
    Ok(path)
}

fn file_name(path: &Path) -> Result<String, String> {
    path.file_name()
        .and_then(|value| value.to_str())
        .map(str::to_string)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "无法读取文件名".to_string())
}

pub(crate) fn chunk_count(size: u64) -> u64 {
    if size == 0 {
        return 0;
    }
    size.div_ceil(CHUNK_SIZE as u64)
}

// ---------------------------------------------------------------------------
// Chunked uploads
//
// 大文件被拆成若干 `<原名>.partNNN.tar` 和一个 `<原名>.manifest.txt`。每个 tar
// 只装一个 256 MB 分片；合并时先读清单，再按清单顺序下载分片并校验 SHA-256。
// 这里不依赖 `tar` crate 解包：分片是自己生成的单条目 tar，直接取 512 字节
// 头部之后的数据即可，避免把 256 MB 分片再复制一份。
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChunkPart {
    pub name: String,
    pub size: u64,
    pub sha256: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChunkManifest {
    pub original: String,
    pub size: u64,
    pub parts: Vec<ChunkPart>,
    pub sha256: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawChunkManifest {
    original: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    parts: Vec<RawChunkPart>,
    sha256: Option<String>,
}

#[derive(Deserialize)]
struct RawChunkPart {
    name: String,
    #[serde(default)]
    size: u64,
    sha256: Option<String>,
}

/// `foo.part001.tar` → `Some("foo")`; only the three-digit part names this app
/// generates are treated as chunks, so ordinary files stay ordinary.
pub(crate) fn chunk_part_base(name: &str) -> Option<&str> {
    let stem = name.strip_suffix(".tar")?;
    let (base, part) = stem.rsplit_once(".part")?;
    if base.is_empty() || part.len() != 3 || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(base)
}

/// The manifest name implied by a file name: a manifest keeps its own name,
/// a part points at its sibling manifest.
pub(crate) fn chunk_manifest_name(name: &str) -> Option<String> {
    if name.ends_with(".manifest.txt") {
        return Some(name.to_string());
    }
    chunk_part_base(name).map(|base| format!("{base}.manifest.txt"))
}

pub(crate) fn parse_chunk_manifest(bytes: &[u8]) -> Result<ChunkManifest, String> {
    let raw: RawChunkManifest =
        serde_json::from_slice(bytes).map_err(|_| "分片清单格式不正确".to_string())?;
    if raw.original.trim().is_empty() {
        return Err("分片清单缺少原始文件名".into());
    }
    if raw.parts.is_empty() {
        return Err("分片清单没有分片".into());
    }
    let parts = raw
        .parts
        .into_iter()
        .map(|part| {
            if part.name.trim().is_empty() {
                return Err("分片清单包含空文件名".to_string());
            }
            Ok(ChunkPart {
                name: part.name,
                size: part.size,
                sha256: part.sha256,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(ChunkManifest {
        original: raw.original,
        size: raw.size,
        parts,
        sha256: raw.sha256,
    })
}

/// Byte range of the payload inside the single-entry tar this app writes for a
/// part. The range lets callers slice a `Vec<u8>` without copying the payload.
pub(crate) fn tar_payload_range(bytes: &[u8]) -> Result<std::ops::Range<usize>, String> {
    const HEADER: usize = 512;
    if bytes.len() < HEADER {
        return Err("分片不是有效的 tar 文件".into());
    }
    let size_field = std::str::from_utf8(&bytes[124..136])
        .map_err(|_| "分片 tar 头部不可读".to_string())?
        .trim_matches(|ch| ch == '\0' || ch == ' ');
    let size = u64::from_str_radix(size_field, 8).map_err(|_| "分片 tar 长度不可读".to_string())?;
    let end = HEADER
        .checked_add(usize::try_from(size).map_err(|_| "分片长度超出范围".to_string())?)
        .ok_or_else(|| "分片长度超出范围".to_string())?;
    if end > bytes.len() {
        return Err("分片内容不完整".into());
    }
    Ok(HEADER..end)
}

/// Read the raw bytes out of the single-entry tar this app writes for a part.
#[cfg(test)]
pub(crate) fn tar_payload(bytes: &[u8]) -> Result<&[u8], String> {
    let range = tar_payload_range(bytes)?;
    Ok(&bytes[range])
}

/// Validate one downloaded part against its manifest entry, then return the
/// payload range. Both the merge path and the WebDAV stream use this so the
/// same checks apply everywhere.
pub(crate) fn chunk_payload_range(
    archive: &[u8],
    part: &ChunkPart,
) -> Result<std::ops::Range<usize>, String> {
    let range = tar_payload_range(archive)?;
    let payload = &archive[range.clone()];
    if payload.len() as u64 != part.size {
        return Err(format!(
            "分片 {} 长度不符：清单 {} 字节，实际 {} 字节",
            part.name,
            part.size,
            payload.len()
        ));
    }
    if let Some(expected) = part.sha256.as_deref() {
        if hex_digest(&Sha256::digest(payload)) != expected {
            return Err(format!("分片 {} 校验失败", part.name));
        }
    }
    Ok(range)
}

fn io_error(error: std::io::Error) -> xjtu_login_core::Error {
    xjtu_login_core::Error::Network(format!("无法写入下载文件：{error}"))
}

fn hex_digest(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) async fn chunk_manifest_by_id(
    api: &xjtu_login_core::api::lms::LmsApi<'_>,
    manifest_id: u64,
) -> xjtu_login_core::Result<ChunkManifest> {
    let bytes = api.download(manifest_id).await?;
    parse_chunk_manifest(&bytes).map_err(xjtu_login_core::Error::Unexpected)
}

/// Find the manifest with `manifest_name` in `parent` and parse it. Returns
/// `None` when the folder has no such manifest, so a normal file whose name
/// merely looks like a chunk can still be downloaded unchanged.
pub(crate) async fn chunk_manifest_in_folder(
    api: &xjtu_login_core::api::lms::LmsApi<'_>,
    parent: u64,
    manifest_name: &str,
) -> xjtu_login_core::Result<Option<(u64, ChunkManifest)>> {
    let Some(base) = manifest_name.strip_suffix(".manifest.txt") else {
        return Ok(None);
    };
    if base.is_empty() {
        return Ok(None);
    }
    let items = remote_children(api, parent).await?;
    let Some(item) = items
        .iter()
        .find(|item| !item.is_folder && item.name == manifest_name)
    else {
        return Ok(None);
    };
    // A normal file that merely ends with `.manifest.txt` has no sibling
    // parts; only treat it as chunk metadata when at least one part exists.
    let has_parts = items
        .iter()
        .any(|child| !child.is_folder && chunk_part_base(&child.name) == Some(base));
    if !has_parts {
        return Ok(None);
    }
    let manifest = chunk_manifest_by_id(api, item.id).await?;
    Ok(Some((item.id, manifest)))
}

async fn chunk_part_ids(
    api: &xjtu_login_core::api::lms::LmsApi<'_>,
    parent: u64,
    manifest: &ChunkManifest,
) -> xjtu_login_core::Result<Vec<u64>> {
    let items = remote_children(api, parent).await?;
    let mut ids = Vec::with_capacity(manifest.parts.len());
    for part in &manifest.parts {
        let item = items
            .iter()
            .find(|item| !item.is_folder && item.name == part.name)
            .ok_or_else(|| {
                xjtu_login_core::Error::Unexpected(format!("分片 {} 不在原文件夹里", part.name))
            })?;
        ids.push(item.id);
    }
    Ok(ids)
}

/// Read the manifest once and resolve every part upload id. Callers that
/// stream (WebDAV) use this before sending response headers.
pub(crate) async fn chunk_plan(
    api: &xjtu_login_core::api::lms::LmsApi<'_>,
    parent: u64,
    manifest_id: u64,
) -> xjtu_login_core::Result<(ChunkManifest, Vec<u64>)> {
    let manifest = chunk_manifest_by_id(api, manifest_id).await?;
    let ids = chunk_part_ids(api, parent, &manifest).await?;
    Ok((manifest, ids))
}

/// Download every part of a chunked upload, verify it, and append the payload
/// to `path`. The file is created (or truncated) by this call.
pub(crate) async fn merge_chunked_to_path(
    api: &xjtu_login_core::api::lms::LmsApi<'_>,
    parent: u64,
    manifest_id: u64,
    path: &Path,
) -> xjtu_login_core::Result<u64> {
    let (manifest, ids) = chunk_plan(api, parent, manifest_id).await?;
    let mut file = tokio::fs::File::create(path).await.map_err(io_error)?;
    let mut whole = Sha256::new();
    let mut total = 0u64;
    for (part, id) in manifest.parts.iter().zip(ids) {
        let archive = api.download(id).await?;
        let range =
            chunk_payload_range(&archive, part).map_err(xjtu_login_core::Error::Unexpected)?;
        let payload = &archive[range];
        file.write_all(payload).await.map_err(io_error)?;
        whole.update(payload);
        total += payload.len() as u64;
    }
    file.flush().await.map_err(io_error)?;
    if manifest.size > 0 && total != manifest.size {
        return Err(xjtu_login_core::Error::Unexpected(format!(
            "合并后的文件大小不符：清单 {} 字节，实际 {total} 字节",
            manifest.size
        )));
    }
    if let Some(expected) = manifest.sha256.as_deref() {
        if hex_digest(&whole.finalize()) != expected {
            return Err(xjtu_login_core::Error::Unexpected(
                "合并后的文件校验失败".into(),
            ));
        }
    }
    Ok(total)
}

/// Collapse the raw manifest/part rows of one page into a single row so the
/// 思源网盘 page shows the original file. Parts on another page stay raw; the
/// download command can still resolve them by name.
fn group_chunked(items: Vec<DriveItem>) -> Vec<DriveItem> {
    let manifests: Vec<(usize, String)> = items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            if item.is_folder {
                return None;
            }
            item.name
                .strip_suffix(".manifest.txt")
                .filter(|base| !base.is_empty())
                .map(|base| (index, base.to_string()))
        })
        .collect();
    let mut consumed: HashSet<usize> = HashSet::new();
    let mut grouped: HashMap<usize, DriveItem> = HashMap::new();
    for (manifest_index, base) in manifests {
        let prefix = format!("{base}.part");
        let mut part_indices = Vec::new();
        let mut size = 0u64;
        for (index, item) in items.iter().enumerate() {
            if index == manifest_index || item.is_folder {
                continue;
            }
            let is_part = item
                .name
                .strip_prefix(&prefix)
                .and_then(|rest| rest.strip_suffix(".tar"))
                .is_some_and(|part| {
                    part.len() == 3 && part.bytes().all(|byte| byte.is_ascii_digit())
                });
            if is_part {
                part_indices.push(index);
                size += item.size;
            }
        }
        if part_indices.is_empty() {
            continue;
        }
        let first = part_indices
            .iter()
            .copied()
            .min()
            .unwrap_or(manifest_index)
            .min(manifest_index);
        let mut row = items[manifest_index].clone();
        row.name = base.clone();
        row.kind = "chunked".into();
        row.extension = file_extension(&base);
        row.size = size;
        row.references = None;
        consumed.insert(manifest_index);
        consumed.extend(part_indices);
        grouped.insert(first, row);
    }
    if grouped.is_empty() {
        return items;
    }
    let mut result = Vec::with_capacity(items.len());
    for (index, item) in items.into_iter().enumerate() {
        if let Some(row) = grouped.remove(&index) {
            result.push(row);
        }
        if consumed.contains(&index) {
            continue;
        }
        result.push(item);
    }
    result
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DriveListQuery {
    pub parent_id: Option<u64>,
    pub keyword: Option<String>,
    pub kind: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort: Option<String>,
    pub reverse: Option<bool>,
}

#[tauri::command]
pub(crate) async fn lms_drive_list(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    query: DriveListQuery,
) -> Result<DrivePage, String> {
    crate::main_only(&window)?;
    list_inner(&app, &state, query).await
}

pub(crate) async fn list_inner(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    query: DriveListQuery,
) -> Result<DrivePage, String> {
    ensure_enabled(app)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(50).clamp(1, PAGE_LIMIT);
    let parent = query.parent_id.unwrap_or(0);
    let keyword: String = query
        .keyword
        .unwrap_or_default()
        .trim()
        .chars()
        .take(KEYWORD_LIMIT)
        .collect();
    let kind = normalize_kind(query.kind.as_deref());
    let sort = normalize_sort(query.sort.as_deref());
    let reverse = query.reverse.unwrap_or(sort == "created_at");
    let conditions = json!({
        "fileType": kind,
        "keyword": keyword,
        "parentId": parent,
        "sortPredicate": sort,
        "reverse": reverse,
    });
    let result = run_with_context(app, state, |ctx| {
        let conditions = conditions.clone();
        async move {
            ctx.api()
                .lms()
                .resources(page, page_size, &conditions)
                .await
        }
    })
    .await?;
    let mut result = parse_list_page(&result, page, page_size);
    result.items = group_chunked(result.items);
    Ok(result)
}

#[tauri::command]
pub(crate) async fn lms_drive_storage(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    storage_inner(&app, &state).await
}

pub(crate) async fn storage_inner(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
) -> Result<Value, String> {
    ensure_enabled(app)?;
    run_with_context(
        app,
        state,
        |ctx| async move { ctx.api().lms().storage().await },
    )
    .await
}

#[tauri::command]
pub(crate) async fn lms_drive_limits(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    limits_inner(&app, &state).await
}

pub(crate) async fn limits_inner(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
) -> Result<Value, String> {
    ensure_enabled(app)?;
    run_with_context(app, state, |ctx| async move {
        ctx.api().lms().upload_limits().await
    })
    .await
}

#[tauri::command]
pub(crate) async fn lms_drive_create_folder(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    parent_id: Option<u64>,
    name: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    create_folder_inner(&app, &state, parent_id, &name).await
}

pub(crate) async fn create_folder_inner(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    parent_id: Option<u64>,
    name: &str,
) -> Result<Value, String> {
    ensure_enabled(app)?;
    let name = clean_name(name, "文件夹名称")?;
    let parent = parent_id.unwrap_or(0);
    run_with_context(app, state, |ctx| {
        let name = name.clone();
        async move { ctx.api().lms().create_folder(parent, &name).await }
    })
    .await
}

#[tauri::command]
pub(crate) async fn lms_drive_probe(
    window: WebviewWindow,
    app: AppHandle,
    path: String,
) -> Result<DriveFileInfo, String> {
    crate::main_only(&window)?;
    probe_inner(&app, &path)
}

pub(crate) fn probe_inner(app: &AppHandle, path: &str) -> Result<DriveFileInfo, String> {
    ensure_enabled(app)?;
    let path = upload_path(path)?;
    let name = file_name(&path)?;
    let size = std::fs::metadata(&path)
        .map_err(|_| "无法读取所选文件".to_string())?
        .len();
    check_upload_size(&name, size)?;
    if size == 0 {
        return Err("不能上传空文件".into());
    }
    let extension = file_extension(&name);
    Ok(DriveFileInfo {
        path: path.to_string_lossy().into_owned(),
        kind: drive_kind(&extension, false).to_string(),
        chunked: size > SMALL_UPLOAD_LIMIT,
        chunks: chunk_count(size),
        extension,
        name,
        size,
    })
}

/// 拖拽上传：WebView 里的 File 没有磁盘路径，只能把内容传进来。
/// 限制在 100 MB 以内，更大的文件请用「上传」按钮选择（走路径与分片）。
#[tauri::command]
pub(crate) async fn lms_drive_upload_data(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    parent_id: Option<u64>,
    name: String,
    data_base64: String,
) -> Result<DriveUpload, String> {
    crate::main_only(&window)?;
    ensure_enabled(&app)?;
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("文件名不能为空".into());
    }
    let bytes = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        data_base64.trim(),
    )
    .map_err(|_| "无法读取拖入的文件内容".to_string())?;
    let size = bytes.len() as u64;
    if size == 0 {
        return Err("不能上传空文件".into());
    }
    if size > 100 * MB {
        return Err("拖拽上传最大 100 MB，更大的文件请点击「上传」选择".into());
    }
    check_upload_size(&name, size)?;
    crate::core::applog::write(
        &app,
        "lms-drive",
        &format!("拖拽上传 {name}（{size} 字节）"),
    );
    let parent = parent_id.unwrap_or(0);
    let uploaded_name = name.clone();
    let id = run_with_context(&app, &state, |ctx| {
        let name = name.clone();
        let bytes = bytes.clone();
        async move {
            ctx.api()
                .lms()
                .upload(parent, &name, bytes, "application/octet-stream")
                .await
        }
    })
    .await?;
    Ok(DriveUpload {
        name: uploaded_name,
        size,
        chunked: false,
        chunks: 1,
        id: json_u64(id.get("id").unwrap_or(&Value::Null)),
    })
}

#[tauri::command]
pub(crate) async fn lms_drive_upload(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    parent_id: Option<u64>,
    path: String,
) -> Result<DriveUpload, String> {
    crate::main_only(&window)?;
    upload_inner(&app, &state, parent_id, &path).await
}

pub(crate) async fn upload_inner(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    parent_id: Option<u64>,
    path: &str,
) -> Result<DriveUpload, String> {
    ensure_enabled(app)?;
    let path = upload_path(path)?;
    let name = file_name(&path)?;
    let size = std::fs::metadata(&path)
        .map_err(|_| "无法读取所选文件".to_string())?
        .len();
    check_upload_size(&name, size)?;
    if size == 0 {
        return Err("不能上传空文件".into());
    }
    let parent = parent_id.unwrap_or(0);
    let chunked = size > SMALL_UPLOAD_LIMIT;
    let expected_chunks = chunk_count(size);
    run_with_context(app, state, move |ctx| {
        let path = path.clone();
        let name = name.clone();
        async move {
            let api = ctx.api().lms();
            if !chunked {
                let bytes = tokio::fs::read(&path).await.map_err(|error| {
                    xjtu_login_core::Error::Network(format!("无法读取待上传文件：{error}"))
                })?;
                let info = api
                    .upload(parent, &name, bytes, content_type(&name))
                    .await?;
                return Ok(DriveUpload {
                    name,
                    size,
                    chunked: false,
                    chunks: 1,
                    id: info.get("id").and_then(json_u64),
                });
            }
            let manifest =
                large::upload_large_file(&api, parent, &name, Path::new(&path), CHUNK_SIZE).await?;
            let chunks = manifest
                .get("parts")
                .and_then(Value::as_array)
                .map(|parts| parts.len() as u64)
                .unwrap_or(expected_chunks);
            Ok(DriveUpload {
                name,
                size,
                chunked: true,
                chunks,
                id: None,
            })
        }
    })
    .await
}

fn temp_download_path(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("download");
    target.with_file_name(format!(".{name}.{}.part", uuid::Uuid::new_v4().simple()))
}

#[tauri::command]
pub(crate) async fn lms_drive_download(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    upload_id: u64,
    name: String,
    chunked: Option<bool>,
    parent_id: Option<u64>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    download_inner(
        &app,
        &state,
        upload_id,
        &name,
        chunked.unwrap_or(false),
        parent_id,
    )
    .await
}

pub(crate) async fn download_inner(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    upload_id: u64,
    name: &str,
    chunked: bool,
    parent_id: Option<u64>,
) -> Result<Value, String> {
    ensure_enabled(app)?;
    if upload_id == 0 {
        return Err("文件标识无效".into());
    }
    let parent = parent_id.unwrap_or(0);
    if chunked || chunk_manifest_name(name).is_some() {
        let target = crate::storage::unique_download_target(app, name)?;
        let temp = temp_download_path(&target);
        let result = run_with_context(app, state, |ctx| {
            let temp = temp.clone();
            let name = name.to_string();
            async move {
                let api = ctx.api().lms();
                let manifest_id = if chunked {
                    upload_id
                } else {
                    let manifest_name = chunk_manifest_name(&name)
                        .expect("the outer condition requires a chunk name");
                    match chunk_manifest_in_folder(&api, parent, &manifest_name).await? {
                        Some((id, _)) => id,
                        None => {
                            // A real file that merely looks like a chunk: keep
                            // the ordinary download path instead of failing.
                            let bytes = api.download(upload_id).await?;
                            tokio::fs::write(&temp, &bytes).await.map_err(io_error)?;
                            return Ok(bytes.len() as u64);
                        }
                    }
                };
                merge_chunked_to_path(&api, parent, manifest_id, &temp).await
            }
        })
        .await;
        let bytes = match result {
            Ok(bytes) => bytes,
            Err(message) => {
                let _ = std::fs::remove_file(&temp);
                return Err(message);
            }
        };
        std::fs::rename(&temp, &target).map_err(|error| {
            let _ = std::fs::remove_file(&temp);
            format!("无法保存下载文件：{error}")
        })?;
        return Ok(json!({
            "path": target.to_string_lossy(),
            "bytes": bytes,
        }));
    }
    let bytes = run_with_context(app, state, move |ctx| async move {
        ctx.api().lms().download(upload_id).await
    })
    .await?;
    let target = crate::storage::unique_download_target(app, name)?;
    crate::config::write_atomic(&target, &bytes)?;
    Ok(json!({
        "path": target.to_string_lossy(),
        "bytes": bytes.len() as u64,
    }))
}

#[tauri::command]
pub(crate) async fn lms_drive_rename(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    upload_id: u64,
    name: String,
    chunked: Option<bool>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    rename_inner(&app, &state, upload_id, &name, chunked.unwrap_or(false)).await
}

pub(crate) async fn rename_inner(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    upload_id: u64,
    name: &str,
    chunked: bool,
) -> Result<Value, String> {
    ensure_enabled(app)?;
    if upload_id == 0 {
        return Err("文件标识无效".into());
    }
    if chunked {
        return Err("分片文件暂不支持重命名，请下载后重新上传".into());
    }
    let name = clean_name(name, "名称")?;
    run_with_context(app, state, move |ctx| {
        let name = name.clone();
        async move { ctx.api().lms().rename(upload_id, &name).await }
    })
    .await
}

#[tauri::command]
pub(crate) async fn lms_drive_delete(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    upload_id: u64,
    chunked: Option<bool>,
    parent_id: Option<u64>,
    name: Option<String>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    delete_inner(
        &app,
        &state,
        upload_id,
        chunked.unwrap_or(false),
        parent_id,
        name.as_deref(),
    )
    .await
}

pub(crate) async fn delete_inner(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    upload_id: u64,
    chunked: bool,
    parent_id: Option<u64>,
    name: Option<&str>,
) -> Result<Value, String> {
    ensure_enabled(app)?;
    if upload_id == 0 {
        return Err("文件标识无效".into());
    }
    let looks_chunked = chunked || name.and_then(chunk_manifest_name).is_some();
    if looks_chunked {
        let parent = parent_id.unwrap_or(0);
        let display = name.unwrap_or_default().to_string();
        return run_with_context(app, state, move |ctx| {
            let display = display.clone();
            async move {
                let api = ctx.api().lms();
                let manifest_id = if chunked {
                    Some(upload_id)
                } else {
                    let manifest_name = chunk_manifest_name(&display)
                        .expect("the caller only omits the flag for chunk-like names");
                    chunk_manifest_in_folder(&api, parent, &manifest_name)
                        .await?
                        .map(|(id, _)| id)
                };
                let Some(manifest_id) = manifest_id else {
                    api.delete_upload(upload_id).await?;
                    return Ok(json!({ "deleted": 1 }));
                };
                let manifest = chunk_manifest_by_id(&api, manifest_id).await?;
                let ids = chunk_part_ids(&api, parent, &manifest).await?;
                let mut deleted = 0usize;
                let mut failed = 0usize;
                for id in std::iter::once(manifest_id).chain(ids) {
                    match api.delete_upload(id).await {
                        Ok(()) => deleted += 1,
                        Err(_) => failed += 1,
                    }
                }
                if failed > 0 {
                    return Err(xjtu_login_core::Error::Unexpected(format!(
                        "已删除 {deleted} 个分片，仍有 {failed} 个删除失败"
                    )));
                }
                Ok(json!({ "deleted": deleted }))
            }
        })
        .await;
    }
    run_with_context(app, state, move |ctx| async move {
        ctx.api().lms().delete_upload(upload_id).await?;
        Ok(json!({ "deleted": upload_id }))
    })
    .await
}

#[tauri::command]
pub(crate) async fn lms_drive_references(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    upload_id: u64,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    references_inner(&app, &state, upload_id).await
}

pub(crate) async fn references_inner(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    upload_id: u64,
) -> Result<Value, String> {
    ensure_enabled(app)?;
    if upload_id == 0 {
        return Err("文件标识无效".into());
    }
    let result = run_with_context(app, state, move |ctx| async move {
        ctx.api().lms().upload_references(upload_id).await
    })
    .await?;
    Ok(json!({ "items": references_from(&result) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_resource_list_with_total() {
        let value = json!({
            "resources": [
                {
                    "id": 12,
                    "name": "实验资料",
                    "is_folder": true,
                    "created_at": "2026-12-01T10:00:00Z"
                },
                {
                    "id": 13,
                    "name": "实验报告.docx",
                    "size": "560128",
                    "created_at": "2026-11-30T09:00:00Z",
                    "upload_references_count": 2
                }
            ],
            "total": 81
        });
        let page = parse_list_page(&value, 2, 50);
        assert_eq!(page.total, 81);
        assert_eq!(page.page, 2);
        assert_eq!(page.items.len(), 2);
        assert!(page.items[0].is_folder);
        assert_eq!(page.items[0].kind, "folder");
        assert_eq!(page.items[1].size, 560128);
        assert_eq!(page.items[1].kind, "word");
        assert_eq!(page.items[1].extension, "docx");
        assert_eq!(page.items[1].references, Some(2));
    }

    #[test]
    fn parses_wrapped_and_bare_responses() {
        let wrapped = json!({
            "data": {
                "items": [{ "id": 1, "name": "a.pdf" }],
                "total_count": 3
            }
        });
        let page = parse_list_page(&wrapped, 1, 20);
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.total, 3);

        let bare = json!([{ "id": 2, "name": "b.png" }]);
        let page = parse_list_page(&bare, 1, 20);
        assert_eq!(page.total, 1);
        assert_eq!(page.items[0].kind, "image");
    }

    #[test]
    fn derives_reference_count_from_arrays_and_maps() {
        let list = json!({ "id": 1, "references": [{}, {}] });
        assert_eq!(reference_count(&list), Some(2));
        let map = json!({ "id": 1, "references": { "total": 4 } });
        assert_eq!(reference_count(&map), Some(4));
    }

    #[test]
    fn normalizes_references_and_keeps_server_links() {
        let value = json!({
            "references": [
                {
                    "id": 7,
                    "type": "Homework",
                    "title": "第三章作业",
                    "course_id": 100,
                    "course_name": "数据结构",
                    "url": "https://lms.xjtu.edu.cn/course/100"
                },
                {
                    "course": { "id": 100, "name": "数据结构" },
                    "activity": { "id": 55, "title": "课件讨论" }
                },
                {
                    "id": 7,
                    "type": "Homework",
                    "title": "第三章作业"
                }
            ]
        });
        let references = references_from(&value);
        assert_eq!(references.len(), 2);
        assert_eq!(references[0].kind, "homework");
        assert_eq!(references[0].course_id, Some(100));
        assert_eq!(references[0].activity_id, None);
        assert_eq!(references[1].course_name.as_deref(), Some("数据结构"));
        assert_eq!(references[1].activity_id, Some(55));
    }

    #[test]
    fn validates_names_and_parent_ids() {
        assert_eq!(clean_name(" 实验资料 ", "文件夹名称").unwrap(), "实验资料");
        assert!(clean_name("   ", "文件夹名称").is_err());
        assert!(clean_name("a/b", "文件夹名称").is_err());
        assert!(clean_name("a\nb", "文件夹名称").is_err());
        assert_eq!(normalize_kind(Some("document")), "document");
        assert_eq!(normalize_kind(Some("unknown")), "all");
        assert_eq!(normalize_sort(Some("size")), "size");
        assert_eq!(normalize_sort(Some("nope")), "created_at");
    }

    #[test]
    fn maps_content_types_and_chunk_counts() {
        assert_eq!(
            content_type("报告.DOCX"),
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        );
        assert_eq!(content_type("unknown.xyz"), "application/octet-stream");
        assert_eq!(chunk_count(0), 0);
        assert_eq!(chunk_count(1), 1);
        assert_eq!(chunk_count(SMALL_UPLOAD_LIMIT + 1), 2);
        assert_eq!(chunk_count(CHUNK_SIZE as u64 * 3), 3);
    }

    #[test]
    fn enforces_the_same_per_type_upload_ceilings_as_the_page() {
        assert_eq!(type_upload_limit("照片.PNG"), IMAGE_UPLOAD_LIMIT);
        assert_eq!(type_upload_limit("报告.docx"), DOCUMENT_UPLOAD_LIMIT);
        assert_eq!(type_upload_limit("录像.mp4"), MAX_UPLOAD);
        assert_eq!(type_upload_limit("资料.zip"), MAX_UPLOAD);
        assert!(check_upload_size("照片.png", IMAGE_UPLOAD_LIMIT).is_ok());
        assert!(check_upload_size("照片.png", IMAGE_UPLOAD_LIMIT + 1).is_err());
        assert!(check_upload_size("报告.docx", DOCUMENT_UPLOAD_LIMIT + 1).is_err());
    }

    #[test]
    fn explains_what_the_renewal_is_missing() {
        let text = renew_failure(
            "思源学堂会话已失效",
            "此账号未保存密码，无法自动登录思源学堂".into(),
        );
        assert!(text.contains("未保存密码"));
        let text = renew_failure("思源学堂会话已失效", "校园登录需要验证码".into());
        assert!(text.contains("人工验证"));
    }

    fn chunk_file(id: u64, name: &str, size: u64) -> DriveItem {
        DriveItem {
            id,
            name: name.into(),
            is_folder: false,
            size,
            created_at: None,
            updated_at: None,
            parent_id: Some(0),
            references: None,
            kind: drive_kind(&file_extension(name), false).into(),
            extension: file_extension(name),
        }
    }

    #[test]
    fn recognises_the_manifest_and_part_names_it_generates() {
        assert_eq!(chunk_part_base("报告.zip.part001.tar"), Some("报告.zip"));
        assert_eq!(chunk_part_base("报告.zip.part01.tar"), None);
        assert_eq!(chunk_part_base("报告.zip.partabc.tar"), None);
        assert_eq!(chunk_part_base("报告.zip.tar"), None);
        assert_eq!(
            chunk_manifest_name("报告.zip.part002.tar").as_deref(),
            Some("报告.zip.manifest.txt")
        );
        assert_eq!(
            chunk_manifest_name("报告.zip.manifest.txt").as_deref(),
            Some("报告.zip.manifest.txt")
        );
        assert_eq!(chunk_manifest_name("报告.zip"), None);
    }

    #[test]
    fn reads_manifest_and_extracts_the_tar_payload() {
        let payload = b"hello chunk";
        let digest = hex_digest(&Sha256::digest(payload));
        let mut archive = vec![0u8; 512 + payload.len() + 1024];
        let size = format!("{:011o}\0", payload.len());
        archive[124..136].copy_from_slice(size.as_bytes());
        archive[512..512 + payload.len()].copy_from_slice(payload);
        assert_eq!(tar_payload(&archive).unwrap(), payload);

        let manifest = json!({
            "original": "报告.zip",
            "size": payload.len(),
            "parts": [{ "name": "报告.zip.part001.tar", "size": payload.len(), "sha256": digest }],
            "sha256": digest,
        });
        let parsed = parse_chunk_manifest(manifest.to_string().as_bytes()).unwrap();
        assert_eq!(parsed.original, "报告.zip");
        assert_eq!(parsed.parts.len(), 1);
        assert_eq!(parsed.parts[0].size, payload.len() as u64);
        assert!(parse_chunk_manifest(b"{}").is_err());
    }

    #[test]
    fn groups_manifest_and_parts_into_one_row_on_the_same_page() {
        let items = vec![
            chunk_file(1, "报告.zip.manifest.txt", 120),
            chunk_file(2, "报告.zip.part001.tar", 3),
            chunk_file(3, "报告.zip.part002.tar", 2),
            chunk_file(4, "说明.txt", 9),
        ];
        let grouped = group_chunked(items);
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].name, "报告.zip");
        assert_eq!(grouped[0].kind, "chunked");
        assert_eq!(grouped[0].size, 5);
        assert_eq!(grouped[0].id, 1);
        assert_eq!(grouped[1].name, "说明.txt");
    }

    #[test]
    fn a_manifest_without_its_parts_stays_raw() {
        let items = vec![
            chunk_file(1, "报告.zip.manifest.txt", 120),
            chunk_file(2, "说明.txt", 9),
        ];
        let grouped = group_chunked(items);
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].name, "报告.zip.manifest.txt");
        assert_eq!(grouped[0].kind, "text");
    }
}
