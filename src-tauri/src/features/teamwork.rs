//! Team Work：用当前社区 accessToken 调用 ApiHub 的课题组织接口。
//!
//! 请求走和社区中心相同的三级选路（校内直连 → WebVPN → 云端），连接失败
//! 会继续尝试下一级；超时只对 GET 继续尝试，写操作不自动重试。令牌只从
//! vault 的 `sites["community"]` 读取，既不返回页面也不写日志。服务端按组织
//! 成员身份鉴权：401 是登录失效，403 是只读成员调写接口，404 覆盖「无此组织」
//! 和「不是成员」两种情况。
use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::{AppHandle, State, WebviewWindow};
use xjtu_login_core::{AccessMode, ContextLogin};

const TIMEOUT: Duration = Duration::from_secs(20);
/// A 25 MB file can take longer than the 20-second API budget; uploads and
/// downloads get their own ceiling.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_QUERY_CHARS: usize = 128;
const MAX_ID_CHARS: usize = 64;
const MAX_FILE_NAME_CHARS: usize = 200;
/// Team Work keeps files in the leader's 思源网盘 through ApiHub, so the
/// client only moves one file at a time and can bound it tightly.
const MAX_TEAM_UPLOAD: u64 = 25 * 1024 * 1024;
const MAX_TEAM_DOWNLOAD: u64 = 100 * 1024 * 1024;
/// JSON answers from ApiHub are small; error bodies are read with this cap.
const MAX_JSON_BODY: usize = 128 * 1024;
/// Team names go into ApiHub records and the local state file; bound them so a
/// pasted paragraph cannot become a team name.
const MAX_ORG_NAME: usize = 60;
const MAX_PROJECT_NAME: usize = 80;
const MAX_STUDENT_NO: usize = 32;
/// Remembers the team the user last opened so the plugin resumes there. It sits
/// beside the other small app-state files, never inside `auth.json`.
const STATE_FILE: &str = "state/teamwork.json";

/// Same allow-list as 思源学堂 homework attachments. Kept here instead of
/// reaching into `school::lms` because Team Work uploads through ApiHub and
/// must not depend on a local LMS session.
const UPLOAD_EXTENSIONS: &[&str] = &[
    "pdf", "doc", "docx", "ppt", "pptx", "xls", "xlsx", "txt", "md", "csv", "rtf", "odt", "ods",
    "odp", "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "png", "jpg", "jpeg", "gif", "bmp",
    "webp", "svg", "mp4", "mov", "avi", "mkv", "mp3", "wav", "m4a", "flac", "c", "cc", "cpp", "h",
    "hpp", "py", "java", "js", "ts", "m", "mm", "rs", "go", "sql", "tex", "bib", "ipynb", "html",
    "css", "xml", "yaml", "yml",
];

/// One local file resolved and checked before the multipart request.
#[derive(Debug)]
struct UploadTarget {
    path: PathBuf,
    name: String,
}

/// 写实验记录时提交的字段，与 ApiHub 的 `ExperimentInput` 一致。
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamExperimentInput {
    pub org_id: String,
    pub title: String,
    /// `YYYY-MM-DD`。
    pub date: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_markdown: Option<String>,
}

/// 新建待办时提交的字段，与 ApiHub 的 `TodoInput` 一致。
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamTodoInput {
    pub org_id: String,
    pub title: String,
    /// `critical` / `high` / `medium` / `low`。
    pub level: String,
    /// `YYYY-MM-DD`。
    pub due_date: String,
    #[serde(default)]
    pub detail: String,
}

/// 待办的局部更新；只发送调用方明确给出的字段。
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamTodoPatch {
    pub org_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    /// `true` 删除，`false` 恢复。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted: Option<bool>,
}

/// What the plugin remembers between launches. Only the team id is kept; the
/// server stays the source of truth for membership and the name.
#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct TeamState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_org_id: Option<String>,
}

fn load_state(app: &AppHandle) -> TeamState {
    crate::storage::path(app, STATE_FILE)
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_state(app: &AppHandle, state: &TeamState) -> Result<(), String> {
    let path = crate::storage::path(app, STATE_FILE)?;
    let bytes = serde_json::to_vec_pretty(state).map_err(|_| "无法序列化团队状态")?;
    crate::config::write_atomic(&path, &bytes)
}

/// Trim a display name and reject blank, oversized or control-character input.
fn clean_name(raw: &str, label: &str, limit: usize) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err(format!("请填写{label}"));
    }
    if value.chars().count() > limit {
        return Err(format!("{label}过长"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{label}包含不可用字符"));
    }
    Ok(value.to_string())
}

/// 学号 is numeric; the server treats it as the member key, so reject anything
/// that could not be one before the request.
fn validate_student_no(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if !(4..=MAX_STUDENT_NO).contains(&value.len()) || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err("学号格式无效".into());
    }
    Ok(value.to_string())
}

async fn access_token(state: &crate::AppState) -> Result<String, String> {
    let snapshot = state
        .login()
        .snapshot()
        .await
        .map_err(|_| "请先在社区中心登录".to_string())?;
    snapshot
        .account
        .sites
        .get("community")
        .and_then(|site| site.token.as_deref())
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .ok_or_else(|| "请先在社区中心登录".to_string())
}

/// ApiHub 的成功响应统一包在 `{"code":200,"data":...}` 里；只在 `data`
/// 确实存在且非空时解包，空响应保持原样。
fn payload(value: Value) -> Value {
    match value {
        Value::Object(mut map) => {
            if map.get("data").is_some_and(|data| !data.is_null()) {
                map.remove("data").unwrap_or(Value::Null)
            } else {
                Value::Object(map)
            }
        }
        other => other,
    }
}

/// 组织与记录标识会进入 URL 路径，先限制字符集，避免拼出别的路径。
fn path_part(raw: &str, label: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty()
        || value.len() > MAX_ID_CHARS
        || value == "."
        || value.contains("..")
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(format!("{label}无效"));
    }
    Ok(value.to_string())
}

fn push_query(
    query: &mut Vec<(&'static str, String)>,
    key: &'static str,
    raw: &str,
) -> Result<(), String> {
    let value = raw.trim();
    if value.chars().count() > MAX_QUERY_CHARS {
        return Err("搜索词过长".into());
    }
    if !value.is_empty() {
        query.push((key, value.to_string()));
    }
    Ok(())
}

/// 查询参数是 camelCase：`orgId` + 可选的 `q`。
fn org_query(org_id: &str, keyword: Option<String>) -> Result<Vec<(&'static str, String)>, String> {
    let mut query = vec![("orgId", org_id.to_string())];
    if let Some(keyword) = keyword {
        push_query(&mut query, "q", &keyword)?;
    }
    Ok(query)
}

/// 文件接口用 `q` 与 `type`；类型只接受页面上已有的四种。
fn files_query(
    keyword: Option<String>,
    kind: Option<String>,
) -> Result<Vec<(&'static str, String)>, String> {
    let mut query = Vec::with_capacity(2);
    if let Some(keyword) = keyword {
        push_query(&mut query, "q", &keyword)?;
    }
    if let Some(kind) = kind {
        let kind = kind.trim();
        if !kind.is_empty() {
            if !matches!(kind, "image" | "pdf" | "word" | "sheet") {
                return Err("文件类型无效".into());
            }
            query.push(("type", kind.to_string()));
        }
    }
    Ok(query)
}

/// Pull a short reason out of ApiHub's error body. The server owns the text
/// for storage 409s ("组长需要重新授权思源网盘" and similar), so it is shown
/// verbatim instead of being replaced by a generic status message.
fn server_reason(value: &Value) -> String {
    for key in ["message", "error", "detail"] {
        if let Some(text) = value.get(key).and_then(Value::as_str) {
            let text = text.trim();
            if !text.is_empty() {
                return text.chars().take(200).collect();
            }
        }
    }
    String::new()
}

fn response_error(status: StatusCode, value: &Value) -> String {
    match status {
        StatusCode::UNAUTHORIZED => "登录已失效，请重新登录社区".into(),
        StatusCode::FORBIDDEN => "当前账号没有该操作权限".into(),
        StatusCode::NOT_FOUND => "没有找到该项目或无权访问".into(),
        StatusCode::BAD_REQUEST => "提交内容不符合要求，请检查后重试".into(),
        StatusCode::CONFLICT => {
            let reason = server_reason(value);
            if reason.is_empty() {
                "操作冲突，请刷新后重试".into()
            } else {
                reason
            }
        }
        other => {
            let reason = server_reason(value);
            if reason.is_empty() {
                format!("社区服务请求失败（HTTP {}）", other.as_u16())
            } else {
                reason
            }
        }
    }
}

async fn request(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    method: Method,
    path: &str,
    query: &[(&str, String)],
    body: Option<Value>,
    retry_timeouts: bool,
) -> Result<Value, String> {
    let token = access_token(state).await?;
    let endpoints = crate::features::community_auth::endpoint_chain(app, state).await;
    let (status, value) = crate::features::community_auth::send_on_chain(
        &endpoints,
        retry_timeouts,
        retry_timeouts,
        |endpoint| {
            let mut builder = crate::features::community_auth::client_with(TIMEOUT, endpoint)?
                .request(method.clone(), endpoint.url(path))
                .bearer_auth(&token)
                .header(reqwest::header::ACCEPT, "application/json");
            if !query.is_empty() {
                builder = builder.query(query);
            }
            if let Some(body) = &body {
                builder = builder.json(body);
            }
            Ok(builder)
        },
    )
    .await?;
    if status.is_success() {
        return Ok(payload(value));
    }
    Err(response_error(status, &value))
}

fn body_of<T: Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|_| "请求内容无法序列化".to_string())
}

/// Validate a user-picked file before any request: absolute path, a real
/// regular file (not a symlink), an allowed extension and the 25 MB ceiling.
/// ApiHub receives the bytes; no 思源学堂 session is needed on this machine.
fn prepare_upload(raw: &str) -> Result<UploadTarget, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("请选择要上传的文件".into());
    }
    let path = Path::new(raw);
    if !path.is_absolute() {
        return Err("请选择本地文件".into());
    }
    let link = std::fs::symlink_metadata(path).map_err(|_| format!("找不到文件：{raw}"))?;
    if link.file_type().is_symlink() {
        return Err("出于安全考虑，不能上传符号链接".into());
    }
    if !link.is_file() {
        return Err("只能上传普通文件".into());
    }
    let canonical = std::fs::canonicalize(path).map_err(|_| format!("无法读取文件：{raw}"))?;
    let name = canonical
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or("文件名无效")?
        .to_string();
    if name.is_empty()
        || name.chars().count() > MAX_FILE_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err("文件名无效".into());
    }
    let extension = canonical
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !UPLOAD_EXTENSIONS.contains(&extension.as_str()) {
        return Err(format!("不支持上传此类型的文件：{name}"));
    }
    let size = std::fs::metadata(&canonical)
        .map_err(|_| format!("无法读取文件：{raw}"))?
        .len();
    if size == 0 {
        return Err("文件为空，无法上传".into());
    }
    if size > MAX_TEAM_UPLOAD {
        return Err("单个文件不能超过 25 MB".into());
    }
    Ok(UploadTarget {
        path: canonical,
        name,
    })
}

/// POST one multipart file to ApiHub. Retries only when a connection never
/// opened; a timeout may already have uploaded bytes, so it is reported as an
/// interrupted write instead of being replayed.
async fn upload_multipart(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    org_id: &str,
    file: &UploadTarget,
) -> Result<Value, String> {
    let token = access_token(state).await?;
    let endpoints = crate::features::community_auth::endpoint_chain(app, state).await;
    let route = format!("/api/team/organizations/{org_id}/files");
    let mut last = "无法连接社区服务，请稍后重试".to_string();
    for endpoint in &endpoints {
        let client = match crate::features::community_auth::client_with(TRANSFER_TIMEOUT, endpoint)
        {
            Ok(client) => client,
            Err(message) => {
                last = message;
                continue;
            }
        };
        let part = match reqwest::multipart::Part::file(&file.path).await {
            Ok(part) => part.file_name(file.name.clone()),
            Err(_) => return Err("无法读取要上传的文件".into()),
        };
        let form = reqwest::multipart::Form::new().part("file", part);
        let response = client
            .post(endpoint.url(&route))
            .bearer_auth(&token)
            .header(reqwest::header::ACCEPT, "application/json")
            .multipart(form)
            .send()
            .await;
        let response = match response {
            Ok(response) => response,
            Err(error) if error.is_connect() => continue,
            Err(_) => return Err("上传中断，已取消本次上传".into()),
        };
        let status = response.status();
        let bytes = crate::network::limited_bytes(response, MAX_JSON_BODY).await?;
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        if status.is_success() {
            return Ok(payload(value));
        }
        return Err(response_error(status, &value));
    }
    Err(last)
}

/// GET one file's bytes through ApiHub and stream them into the visible
/// download folder. Bytes go to a sibling `.part` file and are renamed only
/// after the last chunk, so a broken download leaves no truncated file.
async fn download_to(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    org_id: &str,
    file_id: &str,
    name: &str,
) -> Result<(PathBuf, u64), String> {
    let token = access_token(state).await?;
    let endpoints = crate::features::community_auth::endpoint_chain(app, state).await;
    let route = format!("/api/team/organizations/{org_id}/files/{file_id}/content");
    let mut last = "无法连接社区服务，请稍后重试".to_string();
    for endpoint in &endpoints {
        let client = match crate::features::community_auth::client_with(TRANSFER_TIMEOUT, endpoint)
        {
            Ok(client) => client,
            Err(message) => {
                last = message;
                continue;
            }
        };
        let response = client
            .get(endpoint.url(&route))
            .bearer_auth(&token)
            .send()
            .await;
        let mut response = match response {
            Ok(response) => response,
            Err(error) if error.is_connect() || error.is_timeout() => continue,
            Err(_) => return Err("无法连接社区服务，请稍后重试".into()),
        };
        let status = response.status();
        if !status.is_success() {
            let bytes = crate::network::limited_bytes(response, MAX_JSON_BODY)
                .await
                .unwrap_or_default();
            let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            return Err(response_error(status, &value));
        }
        if response
            .content_length()
            .is_some_and(|len| len > MAX_TEAM_DOWNLOAD)
        {
            return Err("文件超过 100 MB，未下载".into());
        }
        let target = crate::storage::unique_download_target(app, name)?;
        let file_name = target
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("附件");
        let temp = target.with_file_name(format!(".{file_name}.part"));
        let written = async {
            let mut file = tokio::fs::File::create(&temp)
                .await
                .map_err(|_| "无法写入下载目录")?;
            use tokio::io::AsyncWriteExt;
            let mut written = 0u64;
            while let Some(chunk) = response.chunk().await.map_err(|_| "文件下载中断")? {
                written += chunk.len() as u64;
                if written > MAX_TEAM_DOWNLOAD {
                    return Err("文件超过 100 MB，已停止下载".to_string());
                }
                file.write_all(&chunk).await.map_err(|_| "写入文件失败")?;
            }
            file.flush().await.map_err(|_| "写入文件失败")?;
            Ok::<u64, String>(written)
        }
        .await;
        match written {
            Ok(written) => {
                if tokio::fs::rename(&temp, &target).await.is_err() {
                    if tokio::fs::remove_file(&target).await.is_err() {
                        let _ = tokio::fs::remove_file(&temp).await;
                        return Err("无法保存文件".into());
                    }
                    tokio::fs::rename(&temp, &target)
                        .await
                        .map_err(|_| "无法保存文件".to_string())?;
                }
                return Ok((target, written));
            }
            Err(error) => {
                let _ = tokio::fs::remove_file(&temp).await;
                return Err(error);
            }
        }
    }
    Err(last)
}

/// 当前账号加入的组织列表；空数组表示还没有加入任何课题组。
#[tauri::command]
pub(crate) async fn teamwork_organizations(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    request(
        &app,
        &state,
        Method::GET,
        "/api/team/organizations",
        &[],
        None,
        true,
    )
    .await
}

/// Leader-only: create a team and its default project. The response carries
/// the new organization, which doubles as the selection to remember.
#[tauri::command]
pub(crate) async fn teamwork_create_org(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    name: String,
    project_name: Option<String>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let name = clean_name(&name, "团队名", MAX_ORG_NAME)?;
    let project_name = match project_name
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(value) => Some(clean_name(value, "项目名", MAX_PROJECT_NAME)?),
        None => None,
    };
    let mut body = json!({ "name": name });
    if let Some(project_name) = project_name {
        body["projectName"] = Value::String(project_name);
    }
    let value = request(
        &app,
        &state,
        Method::POST,
        "/api/team/organizations",
        &[],
        Some(body),
        false,
    )
    .await?;
    if let Some(id) = value
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| path_part(id, "组织标识").is_ok())
    {
        let mut saved = load_state(&app);
        saved.last_org_id = Some(id.to_string());
        let _ = save_state(&app, &saved);
    }
    Ok(value)
}

/// Leader-only: dissolve a team. The server removes its records; the local
/// "last team" pointer is cleared only after the request succeeds.
#[tauri::command]
pub(crate) async fn teamwork_delete_org(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<(), String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    request(
        &app,
        &state,
        Method::DELETE,
        &format!("/api/team/organizations/{org_id}"),
        &[],
        None,
        false,
    )
    .await?;
    let mut saved = load_state(&app);
    if saved.last_org_id.as_deref() == Some(org_id.as_str()) {
        saved.last_org_id = None;
        let _ = save_state(&app, &saved);
    }
    Ok(())
}

/// Any member can read the roster; the leader manages it.
#[tauri::command]
pub(crate) async fn teamwork_members(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    request(
        &app,
        &state,
        Method::GET,
        &format!("/api/team/organizations/{org_id}/members"),
        &[],
        None,
        true,
    )
    .await
}

/// Leader-only: add one student by number. 409 means already joined.
#[tauri::command]
pub(crate) async fn teamwork_add_member(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    student_no: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    let student_no = validate_student_no(&student_no)?;
    request(
        &app,
        &state,
        Method::POST,
        &format!("/api/team/organizations/{org_id}/members"),
        &[],
        Some(json!({ "studentNo": student_no })),
        false,
    )
    .await
}

/// Leader-only: remove one member. The server refuses removing the leader.
#[tauri::command]
pub(crate) async fn teamwork_remove_member(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    stu_id: String,
) -> Result<(), String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    let stu_id = path_part(&stu_id, "学号")?;
    request(
        &app,
        &state,
        Method::DELETE,
        &format!("/api/team/organizations/{org_id}/members/{stu_id}"),
        &[],
        None,
        false,
    )
    .await?;
    Ok(())
}

/// The team the user opened last; invalid or stale ids are ignored so the page
/// can fall back to the team list.
#[tauri::command]
pub(crate) async fn teamwork_last_org(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<Option<String>, String> {
    crate::main_only(&window)?;
    Ok(load_state(&app)
        .last_org_id
        .filter(|id| path_part(id, "组织标识").is_ok()))
}

#[tauri::command]
pub(crate) async fn teamwork_set_last_org(
    window: WebviewWindow,
    app: AppHandle,
    org_id: String,
) -> Result<(), String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    let mut saved = load_state(&app);
    saved.last_org_id = Some(org_id);
    save_state(&app, &saved)
}

#[tauri::command]
pub(crate) async fn teamwork_project(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    request(
        &app,
        &state,
        Method::GET,
        "/api/team/projects/current",
        &org_query(&org_id, None)?,
        None,
        true,
    )
    .await
}

#[tauri::command]
pub(crate) async fn teamwork_experiments(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    q: Option<String>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    request(
        &app,
        &state,
        Method::GET,
        "/api/team/projects/current/experiments",
        &org_query(&org_id, q)?,
        None,
        true,
    )
    .await
}

#[tauri::command]
pub(crate) async fn teamwork_experiment(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    id: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    let id = path_part(&id, "实验记录标识")?;
    request(
        &app,
        &state,
        Method::GET,
        &format!("/api/team/projects/current/experiments/{id}"),
        &org_query(&org_id, None)?,
        None,
        true,
    )
    .await
}

#[tauri::command]
pub(crate) async fn teamwork_create_experiment(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    mut input: TeamExperimentInput,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    input.org_id = path_part(&input.org_id, "组织标识")?;
    request(
        &app,
        &state,
        Method::POST,
        "/api/team/projects/current/experiments",
        &[],
        Some(body_of(&input)?),
        false,
    )
    .await
}

#[tauri::command]
pub(crate) async fn teamwork_update_experiment(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    id: String,
    mut input: TeamExperimentInput,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let id = path_part(&id, "实验记录标识")?;
    input.org_id = path_part(&input.org_id, "组织标识")?;
    request(
        &app,
        &state,
        Method::PUT,
        &format!("/api/team/projects/current/experiments/{id}"),
        &[],
        Some(body_of(&input)?),
        false,
    )
    .await
}

#[tauri::command]
pub(crate) async fn teamwork_delete_experiment(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    id: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    let id = path_part(&id, "实验记录标识")?;
    request(
        &app,
        &state,
        Method::DELETE,
        &format!("/api/team/projects/current/experiments/{id}"),
        &org_query(&org_id, None)?,
        None,
        false,
    )
    .await
}

#[tauri::command]
pub(crate) async fn teamwork_todos(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    request(
        &app,
        &state,
        Method::GET,
        "/api/team/projects/current/todos",
        &org_query(&org_id, None)?,
        None,
        true,
    )
    .await
}

#[tauri::command]
pub(crate) async fn teamwork_create_todo(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    mut input: TeamTodoInput,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    input.org_id = path_part(&input.org_id, "组织标识")?;
    request(
        &app,
        &state,
        Method::POST,
        "/api/team/projects/current/todos",
        &[],
        Some(body_of(&input)?),
        false,
    )
    .await
}

#[tauri::command]
pub(crate) async fn teamwork_patch_todo(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    id: String,
    mut patch: TeamTodoPatch,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let id = path_part(&id, "待办标识")?;
    patch.org_id = path_part(&patch.org_id, "组织标识")?;
    request(
        &app,
        &state,
        Method::PATCH,
        &format!("/api/team/projects/current/todos/{id}"),
        &[],
        Some(body_of(&patch)?),
        false,
    )
    .await
}

#[tauri::command]
pub(crate) async fn teamwork_files(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    q: Option<String>,
    kind: Option<String>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    request(
        &app,
        &state,
        Method::GET,
        &format!("/api/team/organizations/{org_id}/files"),
        &files_query(q, kind)?,
        None,
        true,
    )
    .await
}

#[tauri::command]
pub(crate) async fn teamwork_storage(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    request(
        &app,
        &state,
        Method::GET,
        &format!("/api/team/organizations/{org_id}/storage"),
        &[],
        None,
        true,
    )
    .await
}

/// Upload one file through ApiHub's multipart endpoint. The server stores the
/// bytes in the leader's 思源网盘, so a member without an LMS session can still
/// upload. Returns the new file index item.
#[tauri::command]
pub(crate) async fn teamwork_upload_file(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    path: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    let file = prepare_upload(&path)?;
    upload_multipart(&app, &state, &org_id, &file).await
}

/// Download one file's bytes through ApiHub into `xjtu-launcher-file/download/`
/// and return the `~/...` path the page shows.
#[tauri::command]
pub(crate) async fn teamwork_download_file(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    file_id: String,
    name: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    let file_id = path_part(&file_id, "文件标识")?;
    let name = name.trim();
    let name = if name.is_empty() {
        file_id.clone()
    } else {
        name.to_string()
    };
    let (path, size) = download_to(&app, &state, &org_id, &file_id, &name).await?;
    let display = path
        .to_str()
        .map(|value| crate::storage::display_for(&app, value))
        .unwrap_or_default();
    Ok(json!({
        "path": display,
        "name": path.file_name().and_then(|value| value.to_str()).unwrap_or_default(),
        "size": size,
    }))
}

#[tauri::command]
pub(crate) async fn teamwork_delete_file(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    file_id: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    let file_id = path_part(&file_id, "文件标识")?;
    request(
        &app,
        &state,
        Method::DELETE,
        &format!("/api/team/organizations/{org_id}/files/{file_id}"),
        &[],
        None,
        false,
    )
    .await
}

/// Read the saved 思源学堂 cookie session from the active account. The cookie
/// stays inside this call; it is never returned to the page or written to logs.
async fn lms_cookies(state: &State<'_, crate::AppState>) -> Result<Option<String>, String> {
    let snapshot = match state.login().snapshot().await {
        Ok(snapshot) => snapshot,
        // No active account yet: the unattended renewal reports the real reason.
        Err(_) => return Ok(None),
    };
    Ok(snapshot
        .account
        .sites
        .get("lms")
        .and_then(|site| site.cookies.as_deref())
        .map(str::trim)
        .filter(|cookies| !cookies.is_empty())
        .map(str::to_string))
}

/// Run the app's existing unattended LMS login with the account's saved
/// password. Only a missing password needs the user to act; every other
/// failure keeps its original wording so the page can show it as-is.
async fn renew_lms_for_storage(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
) -> Result<(), String> {
    crate::commands::session::renew_lms_session(app, state, None)
        .await
        .map_err(|error| {
            if error.contains("未保存密码") || error.contains("无法自动登录思源学堂")
            {
                "无法自动登录思源学堂，请在账号设置中保存密码".into()
            } else {
                error
            }
        })
}

/// Send one cookie session to ApiHub. The server verifies it immediately and
/// returns `{status}`; the cookie never leaves the request.
async fn save_storage_session(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    org_id: &str,
    cookies: &str,
) -> Result<Value, String> {
    request(
        app,
        state,
        Method::PUT,
        &format!("/api/team/organizations/{org_id}/storage/session"),
        &[],
        Some(json!({ "cookies": cookies, "expiresAt": Value::Null })),
        false,
    )
    .await
}

/// Ask ApiHub to check the stored leader session against 思源 immediately.
async fn check_storage_request(
    app: &AppHandle,
    state: &State<'_, crate::AppState>,
    org_id: &str,
) -> Result<Value, String> {
    request(
        app,
        state,
        Method::POST,
        &format!("/api/team/organizations/{org_id}/storage/check"),
        &[],
        None,
        false,
    )
    .await
}

/// `status` is the new field; `leaderToken` keeps older responses readable.
fn saved_status(value: &Value) -> Option<&str> {
    value
        .get("status")
        .and_then(Value::as_str)
        .or_else(|| value.get("leaderToken").and_then(Value::as_str))
}

/// Best effort: log in to the LMS over the direct route and return only its
/// cookies. Used when the saved site snapshot is WebVPN-scoped; any failure
/// (off campus, captcha, timeout) returns `None` and the caller keeps the old
/// snapshot so the server can report its own reason.
async fn direct_lms_cookies(app: &AppHandle, state: &State<'_, crate::AppState>) -> Option<String> {
    let snapshot = state.login().snapshot().await.ok()?;
    let account = &snapshot.account;
    let password = account.password.as_ref()?.0.clone();
    let username = account
        .student_id
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| account.username.clone());
    let visitor = crate::state::device_visitor(app).ok()?;
    let mut ctx = ContextLogin::new(username, Some(password));
    ctx.set_device_id(&visitor).ok()?;
    ctx.set_mode(AccessMode::Direct);
    tokio::time::timeout(Duration::from_secs(15), ctx.login())
        .await
        .ok()?
        .ok()?;
    let jar = ctx.export_cookies(AccessMode::Direct).ok()?;
    let entries: Vec<Value> = serde_json::from_str(&jar).ok()?;
    let lms: Vec<Value> = entries
        .into_iter()
        .filter(|entry| {
            let domain = entry.get("domain").cloned().unwrap_or_default().to_string();
            domain.contains("lms.xjtu.edu.cn") || domain.contains("media.xjtu.edu.cn")
        })
        .collect();
    if lms.is_empty() {
        return None;
    }
    serde_json::to_string(&lms).ok()
}

/// Leader-only: hand the saved 思源学堂 cookie session to ApiHub so the server
/// can upload and download on the group's behalf. If the saved session is
/// missing or the server reports it expired, the existing unattended LMS login
/// renews it and binding is retried once. The cookie stays inside this call.
#[tauri::command]
pub(crate) async fn teamwork_bind_storage(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    // Binding writes through the community token; check that first so a
    // missing community login is reported before an LMS login is attempted.
    access_token(&state).await?;

    let mut cookies = match lms_cookies(&state).await? {
        Some(cookies) => cookies,
        None => {
            renew_lms_for_storage(&app, &state).await?;
            lms_cookies(&state)
                .await?
                .ok_or_else(|| "无法获取思源学堂会话，请稍后重试".to_string())?
        }
    };
    let mut saved = save_storage_session(&app, &state, &org_id, &cookies).await?;
    // The server just verified the new session. If it says expired, the local
    // cookie is stale: renew once and bind again, but never loop.
    if saved_status(&saved) != Some("active") {
        if let Some(direct) = direct_lms_cookies(&app, &state).await {
            cookies = direct;
            saved = save_storage_session(&app, &state, &org_id, &cookies).await?;
        }
    }
    if saved_status(&saved) != Some("active") {
        renew_lms_for_storage(&app, &state).await?;
        cookies = lms_cookies(&state)
            .await?
            .ok_or_else(|| "无法获取思源学堂会话，请稍后重试".to_string())?;
        saved = save_storage_session(&app, &state, &org_id, &cookies).await?;
    }

    // Explicitly call the check command's request once more so the page gets a
    // fresh, directly actionable status even if the PUT response is missing.
    let status = match check_storage_request(&app, &state, &org_id).await {
        Ok(value) => value
            .get("status")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| saved_status(&saved).map(str::to_string)),
        Err(_) => saved_status(&saved).map(str::to_string),
    };
    let status = match status.as_deref() {
        Some("active") => "active",
        _ => "expired",
    };
    Ok(json!({ "status": status }))
}

/// Any member can ask ApiHub to test the leader's stored 思源 session right now.
#[tauri::command]
pub(crate) async fn teamwork_check_storage(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let org_id = path_part(&org_id, "组织标识")?;
    check_storage_request(&app, &state, &org_id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn storage_status_prefers_status_then_leader_token() {
        assert_eq!(
            saved_status(&json!({"status": "active", "leaderToken": "expired"})),
            Some("active")
        );
        assert_eq!(
            saved_status(&json!({"leaderToken": "expired"})),
            Some("expired")
        );
        assert_eq!(saved_status(&json!({})), None);
    }

    #[test]
    fn unwraps_data_envelopes_only_when_present() {
        assert_eq!(
            payload(json!({"code": 200, "data": [{"id": "org_1"}]})),
            json!([{"id": "org_1"}])
        );
        assert_eq!(
            payload(json!({"code": 200, "data": {"id": "e1"}})),
            json!({"id": "e1"})
        );
        assert_eq!(payload(json!({"data": null})), json!({"data": null}));
        assert_eq!(payload(Value::Null), Value::Null);
    }

    #[test]
    fn maps_status_codes_to_the_page_text() {
        let empty = Value::Null;
        assert_eq!(
            response_error(StatusCode::UNAUTHORIZED, &empty),
            "登录已失效，请重新登录社区"
        );
        assert_eq!(
            response_error(StatusCode::FORBIDDEN, &empty),
            "当前账号没有该操作权限"
        );
        assert_eq!(
            response_error(StatusCode::NOT_FOUND, &empty),
            "没有找到该项目或无权访问"
        );
        assert_eq!(
            response_error(StatusCode::BAD_REQUEST, &empty),
            "提交内容不符合要求，请检查后重试"
        );
        assert_eq!(
            response_error(StatusCode::INTERNAL_SERVER_ERROR, &empty),
            "社区服务请求失败（HTTP 500）"
        );
        // 409 carries the server's storage text; the page shows it verbatim.
        assert_eq!(
            response_error(
                StatusCode::CONFLICT,
                &json!({"code": 409, "message": "组长需要重新授权思源网盘"})
            ),
            "组长需要重新授权思源网盘"
        );
        assert_eq!(
            response_error(
                StatusCode::CONFLICT,
                &json!({"message": "该文件未托管在思源网盘"})
            ),
            "该文件未托管在思源网盘"
        );
        assert_eq!(
            response_error(StatusCode::CONFLICT, &empty),
            "操作冲突，请刷新后重试"
        );
    }

    #[test]
    fn rejects_ids_that_could_change_the_path() {
        assert_eq!(path_part(" org_1 ", "组织标识").unwrap(), "org_1");
        assert_eq!(path_part("e12", "实验记录标识").unwrap(), "e12");
        for bad in [
            "",
            ".",
            "..",
            "org/1",
            "org 1",
            "org?x=1",
            "org..1",
            &"a".repeat(MAX_ID_CHARS + 1),
        ] {
            assert!(path_part(bad, "组织标识").is_err(), "{bad}");
        }
    }

    #[test]
    fn builds_org_queries_without_blank_search_terms() {
        assert_eq!(
            org_query("org_1", None).unwrap(),
            vec![("orgId", "org_1".to_string())]
        );
        assert_eq!(
            org_query("org_1", Some("  ".into())).unwrap(),
            vec![("orgId", "org_1".to_string())]
        );
        assert_eq!(
            org_query("org_1", Some(" 老化 ".into())).unwrap(),
            vec![("orgId", "org_1".to_string()), ("q", "老化".to_string())]
        );
        assert!(org_query("org_1", Some("x".repeat(MAX_QUERY_CHARS + 1))).is_err());
    }

    #[test]
    fn accepts_only_the_file_kinds_the_page_filters() {
        assert_eq!(files_query(None, None).unwrap(), vec![]);
        assert_eq!(
            files_query(Some("报告".into()), Some("pdf".into())).unwrap(),
            vec![("q", "报告".to_string()), ("type", "pdf".to_string())]
        );
        assert_eq!(
            files_query(None, Some(" ".into())).unwrap(),
            Vec::<(&'static str, String)>::new()
        );
        assert!(files_query(None, Some("video".into())).is_err());
    }

    #[test]
    fn team_and_project_names_are_trimmed_and_bounded() {
        assert_eq!(
            clean_name("  燃料电池课题组  ", "团队名", MAX_ORG_NAME).unwrap(),
            "燃料电池课题组"
        );
        assert_eq!(
            clean_name(&"组".repeat(MAX_ORG_NAME), "团队名", MAX_ORG_NAME).unwrap(),
            "组".repeat(MAX_ORG_NAME)
        );
        assert_eq!(
            clean_name("  ", "团队名", MAX_ORG_NAME).unwrap_err(),
            "请填写团队名"
        );
        assert_eq!(
            clean_name(&"组".repeat(MAX_ORG_NAME + 1), "团队名", MAX_ORG_NAME).unwrap_err(),
            "团队名过长"
        );
        assert_eq!(
            clean_name("团\n队", "团队名", MAX_ORG_NAME).unwrap_err(),
            "团队名包含不可用字符"
        );
    }

    #[test]
    fn student_numbers_are_digits_only() {
        assert_eq!(validate_student_no(" 2244113205 ").unwrap(), "2244113205");
        for bad in ["", "123", "abcd", "2244 1132", "１２３４"] {
            assert_eq!(
                validate_student_no(bad).unwrap_err(),
                "学号格式无效",
                "{bad}"
            );
        }
        assert!(validate_student_no(&"9".repeat(MAX_STUDENT_NO + 1)).is_err());
    }

    #[test]
    fn team_state_round_trips_the_last_org() {
        let saved = TeamState {
            last_org_id: Some("org_1".into()),
        };
        let text = serde_json::to_string(&saved).unwrap();
        let loaded: TeamState = serde_json::from_str(&text).unwrap();
        assert_eq!(loaded.last_org_id.as_deref(), Some("org_1"));
        assert_eq!(serde_json::to_string(&TeamState::default()).unwrap(), "{}");
    }

    #[test]
    fn uploads_check_extension_size_and_existence_before_the_request() {
        let dir =
            std::env::temp_dir().join(format!("xjtu-launcher-teamwork-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        let allowed = dir.join("报告.pdf");
        std::fs::write(&allowed, b"pdf").unwrap();
        let target = prepare_upload(allowed.to_str().unwrap()).unwrap();
        assert_eq!(target.name, "报告.pdf");
        // The user-picked path is canonicalised before it reaches the request.
        assert_eq!(target.path, std::fs::canonicalize(&allowed).unwrap());

        let unknown = dir.join("payload.exe");
        std::fs::write(&unknown, b"exe").unwrap();
        assert!(prepare_upload(unknown.to_str().unwrap())
            .unwrap_err()
            .contains("不支持上传此类型的文件"));

        let missing = dir.join("missing.pdf");
        assert!(prepare_upload(missing.to_str().unwrap())
            .unwrap_err()
            .contains("找不到文件"));

        let big = dir.join("big.pdf");
        std::fs::File::create(&big)
            .unwrap()
            .set_len(MAX_TEAM_UPLOAD + 1)
            .unwrap();
        assert_eq!(
            prepare_upload(big.to_str().unwrap()).unwrap_err(),
            "单个文件不能超过 25 MB"
        );

        assert!(prepare_upload("relative.pdf")
            .unwrap_err()
            .contains("请选择本地文件"));
        assert!(prepare_upload("  ")
            .unwrap_err()
            .contains("请选择要上传的文件"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
